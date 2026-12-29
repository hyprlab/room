"""What the template guarantees.

These cover what is easy to break while reshaping the app and expensive to
notice later: the setup gate, CSRF, meeting ownership, the admin guard, and the
error shapes the client depends on. Add to them rather than replacing them.
"""


def test_fresh_install_steers_to_setup(client):
    resp = client.get("/")
    assert resp.status_code == 302
    assert resp.headers["Location"].endswith("/setup")


def test_health_answers_before_setup(client):
    resp = client.get("/healthz")
    assert resp.status_code == 200
    assert resp.get_json()["ok"] is True


def test_setup_runs_once(client, csrf, admin):
    assert client.get("/").status_code == 200
    again = client.post(
        "/setup", json={"username": "x@example.com", "password": "password1"}, headers={"X-CSRF": csrf}
    )
    assert again.status_code == 409


def test_post_without_csrf_is_refused(client, csrf, admin):
    resp = client.post("/meetings", json={"instant": True})
    assert resp.status_code == 400
    assert "error" in resp.get_json()


def test_meetings_belong_to_their_host(client, csrf, admin, second_user):
    mine = client.post("/meetings", json={"instant": True}, headers={"X-CSRF": csrf}).get_json()["meeting"]
    other, token = second_user
    assert other.get(f"/meetings/{mine['id']}.json", headers={"X-CSRF": token}).status_code == 404
    stolen = other.post(f"/meetings/{mine['id']}", json={"topic": "Stolen"}, headers={"X-CSRF": token})
    assert stolen.status_code == 404
    assert "Instant" not in other.get("/meetings").data.decode()


def test_admin_routes_refuse_a_plain_account(second_user):
    other, token = second_user
    assert (
        other.post("/admin/registration", json={"open": False}, headers={"X-CSRF": token}).status_code == 403
    )


def test_admin_cannot_delete_or_demote_itself(client, csrf, admin):
    h = {"X-CSRF": csrf}
    assert (
        client.post(
            "/admin/users", json={"username": "b@example.com", "password": "password1"}, headers=h
        ).status_code
        == 200
    )
    assert client.post("/admin/users/1/delete", headers=h).status_code == 400
    assert client.post("/admin/users/1/toggle-admin", headers=h).status_code == 400


def test_deleting_a_user_deletes_their_meetings(client, csrf, admin, second_user):
    other, token = second_user
    other.post("/meetings", json={"instant": True}, headers={"X-CSRF": token})
    assert client.post("/admin/users/2/delete", headers={"X-CSRF": csrf}).status_code == 200
    from room.meeting_models import Meeting

    with client.application.app_context():
        assert Meeting.query.count() == 0


def test_instance_settings_are_range_checked(client, csrf, admin):
    h = {"X-CSRF": csrf}
    assert client.post("/admin/instance", json={"worker_minutes": 99999}, headers=h).status_code == 400
    assert client.post("/admin/instance", json={"worker_minutes": "x"}, headers=h).status_code == 400
    assert client.post("/admin/instance", json={"worker_minutes": 30}, headers=h).status_code == 200


def test_registration_can_be_closed(client, csrf, admin, app):
    client.post("/admin/registration", json={"open": False}, headers={"X-CSRF": csrf})
    stranger = app.test_client()
    resp = stranger.get("/register")
    assert resp.status_code == 302 and resp.headers["Location"].endswith("/login")


def test_login_next_cannot_leave_the_site(client, csrf, admin):
    client.post("/logout", headers={"X-CSRF": csrf})
    for bad in ("https://example.net/", "//example.net/", "/\\example.net"):
        resp = client.post(
            f"/login?next={bad}",
            data={
                "_csrf": csrf,
                "username": admin["username"],
                "password": admin["password"],
            },
        )
        assert resp.headers["Location"] in ("/", "http://localhost/"), bad
        client.post("/logout", headers={"X-CSRF": csrf})


def test_failed_sign_ins_are_throttled(client, csrf, admin):
    client.post("/logout", headers={"X-CSRF": csrf})
    data = {"_csrf": csrf, "username": admin["username"], "password": "wrong-password"}
    codes = [client.post("/login", data=data).status_code for _ in range(9)]
    assert codes[:8] == [401] * 8 and codes[8] == 429


def test_errors_are_json_for_the_api_and_a_page_for_people(client, csrf, admin):
    api = client.get("/meetings/999.json", headers={"X-CSRF": csrf})
    assert api.status_code == 404 and "error" in api.get_json()
    page = client.get("/no-such-page")
    assert page.status_code == 404 and b"error-code" in page.data


def test_signed_out_api_calls_get_json_401(app, admin):
    stranger = app.test_client()
    resp = stranger.get("/meetings/1.json", headers={"Accept": "application/json"})
    assert resp.status_code == 401 and "error" in resp.get_json()


def test_security_headers(client):
    resp = client.get("/login", follow_redirects=True)
    assert resp.headers["X-Frame-Options"] == "DENY"
    assert resp.headers["X-Content-Type-Options"] == "nosniff"
    assert resp.headers["Cache-Control"] == "no-store"


def test_the_about_tab_shows_the_version_and_no_changelog(client, csrf, admin):
    from room import __version__

    body = client.get("/").data.decode()
    assert f"Version {__version__}" in body and "Changelog" not in body


def test_admin_tab_shows_meeting_counts(client, csrf, admin):
    """A dict key named like a dict method renders as the method in Jinja;
    the counts must come out as numbers."""
    client.post("/meetings", json={"instant": True}, headers={"X-CSRF": csrf})
    body = client.get("/").data.decode()
    assert "· 1 meeting</span>" in body
    assert "built-in method" not in body


def test_a_client_that_accepts_anything_is_sent_to_sign_in(app, admin):
    resp = app.test_client().get("/", headers={"Accept": "*/*"})
    assert resp.status_code == 302 and "/login" in resp.headers["Location"]


def test_sign_out_asks_first(client, admin):
    html = client.get("/").get_data(as_text=True)
    assert 'popovertarget="sign-out-ask"' in html and "Sign out of Room?" in html
    assert "ui/js/popover.js" in html  # what places the question over the account card
