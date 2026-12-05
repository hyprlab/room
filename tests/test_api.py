"""The apps' API: the session's CSRF token, signing in and out with JSON,
and the portal's lists."""

import pytest

from room.models import set_setting


@pytest.fixture()
def app_client(app):
    """A client that talks only JSON, the way the desktop app does: hello
    first for the CSRF token, then every POST carries it."""
    client = app.test_client()

    class Api:
        csrf = ""

        def get(self, url):
            return client.get(url, headers={"Accept": "application/json"})

        def post(self, url, body=None):
            return client.post(url, json=body or {}, headers={"X-CSRF": self.csrf})

        def hello(self):
            data = self.get("/api/v1/hello").get_json()
            self.csrf = data["csrf"]
            return data

    return Api()


def test_hello_before_setup_says_so(app_client):
    data = app_client.hello()
    assert data["app"] == "room" and data["setup"] is True and data["me"] is None
    assert data["csrf"] and data["version"]


def test_signing_in_and_out(app_client, admin):
    data = app_client.hello()
    assert data["setup"] is False and data["me"] is None
    resp = app_client.post("/api/v1/sign-in", {"email": "admin@example.com", "password": "password1"})
    assert resp.status_code == 200
    me = resp.get_json()["me"]
    assert me["email"] == "admin@example.com" and me["admin"] is True and me["name"] == "Ada"
    assert app_client.hello()["me"]["id"] == me["id"]
    assert app_client.post("/api/v1/sign-out").status_code == 200
    assert app_client.hello()["me"] is None
    assert app_client.get("/api/v1/home").status_code == 401


def test_a_wrong_password_is_refused_and_counted(app_client, admin):
    app_client.hello()
    for _ in range(8):
        resp = app_client.post("/api/v1/sign-in", {"email": "admin@example.com", "password": "nope"})
        assert resp.status_code == 401 and resp.get_json() == {"error": "Wrong email or password."}
    resp = app_client.post("/api/v1/sign-in", {"email": "admin@example.com", "password": "password1"})
    assert resp.status_code == 429


def test_a_post_without_the_token_is_refused(app_client, admin):
    resp = app_client.post("/api/v1/sign-in", {"email": "admin@example.com", "password": "password1"})
    assert resp.status_code == 400


def test_signing_up(app, app_client, admin):
    app_client.hello()
    resp = app_client.post(
        "/api/v1/sign-up", {"name": "Bo", "email": "Bo@Example.com", "password": "password1"}
    )
    assert resp.status_code == 200
    me = resp.get_json()["me"]
    assert me["email"] == "bo@example.com" and me["admin"] is False
    resp = app_client.post("/api/v1/sign-up", {"email": "bad", "password": "password1"})
    assert resp.get_json() == {"error": "Enter a valid email address."}


def test_signing_up_when_closed_or_checked_in_a_browser(app, app_client, admin):
    app_client.hello()
    body = {"email": "bo@example.com", "password": "password1"}
    with app.app_context():
        set_setting("registration_open", "0")
    assert app_client.post("/api/v1/sign-up", body).status_code == 403
    with app.app_context():
        set_setting("registration_open", "1")
        for key, value in (
            ("turnstile_enabled", "1"),
            ("turnstile_site_key", "s"),
            ("turnstile_secret_key", "k"),
        ):
            set_setting(key, value)
    resp = app_client.post("/api/v1/sign-up", body)
    assert resp.status_code == 403 and "website" in resp.get_json()["error"]


@pytest.fixture()
def signed_in(app_client, admin):
    app_client.hello()
    app_client.post("/api/v1/sign-in", {"email": "admin@example.com", "password": "password1"})
    return app_client


def test_home_lists_what_the_web_home_shows(signed_in):
    signed_in.post("/meetings", {"topic": "Office hours", "anytime": True})
    signed_in.post("/meetings", {"topic": "Planning", "start": "2099-01-01T09:00"})
    data = signed_in.get("/api/v1/home").get_json()
    assert data["me"]["email"] == "admin@example.com"
    assert [m["topic"] for m in data["anytime"]] == ["Office hours"]
    assert data["personal"]["kind"] == "personal"
    assert data["upcoming"] == []  # 2099 is not within the next seven days
    upcoming = signed_in.get("/api/v1/meetings").get_json()["meetings"]
    assert [m["topic"] for m in upcoming] == ["Planning"] and upcoming[0]["at"].startswith("2099-01-01")


def test_the_meetings_tabs(signed_in, host, lk):
    assert signed_in.get("/api/v1/meetings?tab=anytime").get_json() == {"meetings": []}
    personal = signed_in.get("/api/v1/meetings?tab=personal").get_json()["meetings"]
    assert personal[0]["kind"] == "personal"
    host.do("end")
    sessions = signed_in.get("/api/v1/meetings?tab=previous").get_json()["sessions"]
    assert sessions[0]["topic"] == "Standup" and sessions[0]["seconds"] >= 0


def test_recordings_are_listed(signed_in, host, app):
    from room.meeting_models import Meeting, Recording
    from room.models import db

    with app.app_context():
        meeting = Meeting.query.filter_by(topic="Standup").one()
        db.session.add(Recording(meeting_id=meeting.id, by_identity="x", by_name="Ada", mime="video/webm"))
        db.session.commit()
    found = signed_in.get("/api/v1/recordings").get_json()["recordings"]
    assert found[0]["topic"] == "Standup" and found[0]["url"].endswith(".webm")


def test_a_meetings_config_needs_no_account(app, meeting):
    data = app.test_client().get(f"/api/v1/m/{meeting['code']}").get_json()
    assert data["topic"] == "Standup" and data["needsPasscode"] is True and data["signedIn"] is False
    assert app.test_client().get("/api/v1/m/123").status_code == 404


def test_settings_hold_what_the_web_sections_show(signed_in):
    data = signed_in.get("/api/v1/settings").get_json()
    assert data["account"]["email"] == "admin@example.com" and data["account"]["hostKey"]
    assert data["defaults"]["join_before_host"] is True and data["prefs"]["mirror"] is True
    assert data["optionLabels"]["waiting_room"] == "Waiting room" and "UTC" in data["timezones"]
    users = data["admin"]["users"]
    assert users[0]["you"] is True and data["admin"]["turnstile"]["on"] is False


def test_settings_leave_out_the_admin_sections_for_others(app, admin, second_user):
    other, token = second_user
    data = other.get("/api/v1/settings", headers={"Accept": "application/json"}).get_json()
    assert data["admin"] is None and data["account"]["admin"] is False
