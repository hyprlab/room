"""Test fixtures.

Every test gets its own temporary data directory and database, so nothing
touches the developer's var/ and the tests run in any order.
"""

import pytest

from .conftest_mail import mailing, outbox  # noqa: F401  (fixtures for the tests that send mail)
from .conftest_tokens import token_for  # noqa: F401  (tests import it from here)
from .fakes import FakeLiveKit, Person


@pytest.fixture()
def app(tmp_path, monkeypatch):
    monkeypatch.setenv("DATA_DIR", str(tmp_path))
    monkeypatch.setenv("WORKER_MINUTES", "0")
    monkeypatch.setenv("SECRET_KEY", "test-key")

    # Config is read from the environment at import; rebuild it from the
    # variables above, for this test only.
    import room
    import room.config

    monkeypatch.setattr(room.config, "Config", room.config.from_environment())

    class TestConfig(room.config.Config):
        TESTING = True

    app = room.create_app(TestConfig)
    yield app
    with app.app_context():
        from room.models import db

        db.engine.dispose()  # close its SQLite connections now, not at exit


@pytest.fixture()
def client(app):
    return app.test_client()


@pytest.fixture()
def csrf(client):
    return token_for(client)


@pytest.fixture()
def post(client, csrf):
    """POST a JSON body with the session's CSRF header, the way api.js does."""

    def send(url, body=None):
        return client.post(url, json=body if body is not None else {}, headers={"X-CSRF": csrf})

    return send


@pytest.fixture()
def admin(client, csrf):
    """A signed-in admin, created through the setup wizard."""
    resp = client.post(
        "/setup",
        json={
            "username": "admin@example.com",
            "password": "password1",
            "name": "Ada",
            "registration_open": True,
        },
        headers={"X-CSRF": csrf},
    )
    assert resp.status_code == 200
    return {"username": "admin@example.com", "password": "password1"}


@pytest.fixture()
def second_user(app, admin):
    """A second, non-admin account, signed in on its own client."""
    other = app.test_client()
    token = token_for(other)
    resp = other.post(
        "/register",
        data={
            "_csrf": token,
            "username": "other@example.com",
            "password": "password1",
            "confirm": "password1",
        },
    )
    assert resp.status_code == 302
    return other, token


# ———— meetings ————


@pytest.fixture(autouse=True)
def lk(monkeypatch):
    """LiveKit, faked for every test: nothing reaches the network."""
    fake = FakeLiveKit()
    monkeypatch.setattr("room.livekit.call", fake)
    return fake


@pytest.fixture()
def meeting(post, admin) -> dict:
    """An instant meeting the admin hosts, with its passcode."""
    resp = post("/meetings", {"instant": True, "topic": "Standup"})
    return resp.get_json()["meeting"]


@pytest.fixture()
def host(client, meeting) -> Person:
    """The admin, in their meeting as host."""
    person = Person(client, meeting["code"])
    assert person.join("Ada").status_code == 200
    return person


@pytest.fixture()
def guest(app, meeting):
    """guest(name) puts a new browser in the meeting, with no account."""

    def make(name="Guest", join=True, pwd=None):
        person = Person(app.test_client(), meeting["code"])
        if join:
            person.join(name, meeting["passcode"] if pwd is None else pwd)
        return person

    return make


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


@pytest.fixture()
def signed_in(app_client, admin):
    app_client.hello()
    app_client.post("/api/v1/sign-in", {"email": "admin@example.com", "password": "password1"})
    return app_client
