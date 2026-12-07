"""Passwords an admin makes for a new account: the suggested strong one, and
a temporary one that its user swaps for their own at their first sign-in."""

import re

import pytest

from room.models import PASSWORD_LETTERS, User, new_password

from .conftest import token_for

SHAPE = re.compile(rf"^[{PASSWORD_LETTERS}]{{4}}(-[{PASSWORD_LETTERS}]{{4}}){{3}}$")


def add(post, temporary=True, password="Temp-pass-1234"):
    return post("/admin/users", {"username": "new@example.com", "password": password, "temporary": temporary})


@pytest.fixture()
def newcomer(app, post, admin):
    """A browser signed in as an account an admin just gave a temporary password."""
    add(post)
    other = app.test_client()
    token = token_for(other)
    resp = other.post(
        "/login", data={"_csrf": token, "username": "new@example.com", "password": "Temp-pass-1234"}
    )
    assert resp.status_code == 302
    return other, token


def choose(client, token, password, confirm=None, query=""):
    return client.post(
        "/password" + query,
        data={"_csrf": token, "password": password, "confirm": password if confirm is None else confirm},
    )


def stored(app) -> User:
    with app.app_context():
        return User.find("new@example.com")


# ———— the suggested password ————


def test_a_new_password_is_strong_and_readable():
    made = {new_password() for _ in range(200)}
    assert len(made) == 200
    assert all(SHAPE.match(p) for p in made)
    assert not set("0O1lIi") & set(PASSWORD_LETTERS)


def test_the_add_user_form_suggests_one(client, admin):
    html = client.get("/").data.decode()
    value = re.search(r'id="au-password" value="([^"]+)"', html).group(1)
    assert SHAPE.match(value)


def test_admins_can_ask_for_another(client, csrf, admin):
    resp = client.get("/admin/password", headers={"X-CSRF": csrf})
    assert resp.status_code == 200 and SHAPE.match(resp.get_json()["password"])


def test_only_admins_get_one(app, second_user):
    other, token = second_user
    assert other.get("/admin/password", headers={"X-CSRF": token}).status_code == 403


def test_the_app_gets_one_with_the_settings(client, csrf, admin):
    admin_part = client.get("/api/v1/settings", headers={"X-CSRF": csrf}).get_json()["admin"]
    assert SHAPE.match(admin_part["newPassword"])


# ———— temporary or permanent ————


def test_a_permanent_password(app, post, admin):
    add(post, temporary=False)
    assert stored(app).temporary_password is False


def test_without_the_choice_a_password_is_permanent(app, post, admin):
    """What an app from before the choice sends."""
    post("/admin/users", {"username": "new@example.com", "password": "Temp-pass-1234"})
    assert stored(app).temporary_password is False


def test_a_temporary_password_shows_in_the_user_list(client, post, admin):
    add(post)
    assert "temporary password</span>" in client.get("/").data.decode()
    users = client.get("/api/v1/settings", headers={"X-CSRF": token_for(client)}).get_json()["admin"]["users"]
    assert [u["temporaryPassword"] for u in users] == [False, True]


def test_a_temporary_account_is_sent_to_choose_its_own(newcomer):
    other, _ = newcomer
    resp = other.get("/meetings")
    assert resp.status_code == 302 and resp.headers["Location"] == "/password?next=/meetings"
    page = other.get("/password").data.decode()
    assert "new@example.com has a temporary password from an admin" in page
    assert 'action="/logout"' in page


def test_its_calls_are_refused_until_then(newcomer):
    other, token = newcomer
    resp = other.post("/meetings", json={"instant": True}, headers={"X-CSRF": token})
    assert resp.status_code == 403
    assert resp.get_json() == {"error": "Choose your own password first: this one is temporary."}
    assert other.get("/api/v1/hello", headers={"X-CSRF": token}).get_json()["me"]["temporaryPassword"] is True


@pytest.mark.parametrize(
    "password, confirm, error",
    [
        ("short", None, "Passwords need at least 8 characters."),
        ("Mine-own-pass", "Mine-own-typo", "Passwords don&#39;t match."),
        ("Temp-pass-1234", None, "Choose a new password, not the one you have now."),
    ],
)
def test_choosing_refusals(app, newcomer, password, confirm, error):
    other, token = newcomer
    resp = choose(other, token, password, confirm)
    assert resp.status_code == 400 and error in resp.data.decode()
    assert stored(app).temporary_password is True


def test_choosing_its_own(app, newcomer):
    other, token = newcomer
    resp = choose(other, token, "Mine-own-pass", query="?next=/meetings")
    assert resp.status_code == 302 and resp.headers["Location"] == "/meetings"
    assert stored(app).temporary_password is False
    # Still signed in, under the new password; the old one no longer works.
    assert other.get("/meetings").status_code == 200
    assert other.get("/password").headers["Location"] == "/"
    fresh = app.test_client()
    token = token_for(fresh)
    login = {"_csrf": token, "username": "new@example.com"}
    assert fresh.post("/login", data={**login, "password": "Temp-pass-1234"}).status_code == 401
    assert fresh.post("/login", data={**login, "password": "Mine-own-pass"}).status_code == 302


def test_the_app_chooses_through_the_settings_route(app, newcomer):
    other, token = newcomer
    send = {"current": "Temp-pass-1234", "new": "Temp-pass-1234"}
    resp = other.post("/account/password", json=send, headers={"X-CSRF": token})
    assert resp.get_json() == {"error": "Choose a new password, not the one you have now."}
    resp = other.post("/account/password", json={**send, "new": "Mine-own-pass"}, headers={"X-CSRF": token})
    assert resp.status_code == 200 and stored(app).temporary_password is False
    assert other.get("/meetings").status_code == 200


def test_signing_out_is_allowed(newcomer):
    other, token = newcomer
    resp = other.post("/logout", data={"_csrf": token})
    assert resp.status_code == 302 and resp.headers["Location"] == "/login"


def test_an_admin_reset_is_permanent(app, post, admin, newcomer):
    with app.app_context():
        user_id = User.find("new@example.com").id
    post(f"/admin/users/{user_id}/password", {"new": "Reset-by-admin"})
    assert stored(app).temporary_password is False
