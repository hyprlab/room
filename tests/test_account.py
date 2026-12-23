"""Per-user settings (POST /settings), the picture, the host key, and
changing one's own password."""

import io

import pytest

from room.models import User


def me(app) -> User:
    with app.app_context():
        return User.query.filter_by(username="admin@example.com").one()


def test_settings_answers_ok_and_an_empty_body_changes_nothing(app, post, admin):
    before = me(app)
    assert post("/settings").get_json() == {"ok": True}
    after = me(app)
    assert (after.name, after.timezone, after.prefs_json, after.defaults_json) == (
        before.name,
        before.timezone,
        before.prefs_json,
        before.defaults_json,
    )


@pytest.mark.parametrize(
    "sent, stored",
    [
        ("  Ada Lovelace  ", "Ada Lovelace"),
        ("x" * 130, "x" * 120),
        ("", None),
        ("   ", None),
        (None, None),
    ],
)
def test_name(app, post, admin, sent, stored):
    post("/settings", {"name": sent})
    assert me(app).name == stored


def test_a_cleared_name_shows_the_email(client, post, admin):
    post("/settings", {"name": ""})
    html = client.get("/").data.decode()
    assert '<span class="user-name" id="user-name">admin@example.com</span>' in html
    assert '<span class="avatar " id="user-avatar" style="background: hsl(330 45% 48%)">A</span>' in html
    assert 'id="user-email" hidden>' in html


def test_there_is_no_theme_to_choose(app, client, post, admin):
    post("/settings", {"theme": "light"})
    assert me(app).theme == "dark"
    page = client.get("/").data.decode()
    # The UI kit's dark theme, fixed: nothing chooses or switches it.
    assert '<html lang="en" data-theme="dark">' in page
    assert "data-theme-pref" not in page and "data-theme-toggle" not in page
    assert 'data-pane="appearance"' not in page


def test_timezone(app, client, post, admin):
    assert post("/settings", {"timezone": "Europe/Paris"}).get_json() == {"ok": True}
    assert me(app).timezone == "Europe/Paris"
    assert '<option value="Europe/Paris" selected>Europe/Paris</option>' in client.get("/").data.decode()


@pytest.mark.parametrize("zone", ["Mars/Olympus", "", None, 7])
def test_an_unknown_timezone_is_refused(app, post, admin, zone):
    resp = post("/settings", {"timezone": zone})
    assert resp.status_code == 400 and resp.get_json() == {"error": "Choose a timezone from the list."}
    assert me(app).timezone == "UTC"


def test_preferences_are_merged_and_checked(app, client, post, admin):
    post("/settings", {"prefs": {"mirror": False, "gallery_size": 49, "nonsense": 1}})
    post("/settings", {"prefs": {"hd": 1}})
    assert me(app).prefs == {"mirror": False, "gallery_size": 49, "hd": True}
    resp = post("/settings", {"prefs": {"gallery_size": 12}})
    assert resp.status_code == 400 and "Gallery size" in resp.get_json()["error"]
    html = client.get("/").data.decode()
    assert '<input type="checkbox" data-pref="mirror" ><span>Mirror my video</span>' in html
    assert '<option value="49" selected>49</option>' in html


def test_meeting_defaults_are_merged_and_live_only_keys_dropped(app, client, post, admin):
    post("/settings", {"defaults": {"waiting_room": True, "locked": True, "chat": "public"}})
    assert me(app).meeting_defaults == {"waiting_room": True, "chat": "public"}
    resp = post("/settings", {"defaults": {"chat": "shouting"}})
    assert resp.status_code == 400
    html = client.get("/").data.decode()
    assert '<input type="checkbox" data-option="waiting_room" checked><span>Waiting room</span>' in html
    # New meetings start from them.
    meeting = post("/meetings", {"instant": True}).get_json()["meeting"]
    assert meeting["options"]["waiting_room"] is True and meeting["options"]["chat"] == "public"


def test_settings_sections_are_listed(client, admin):
    html = client.get("/").data.decode()
    for section in (
        "account",
        "meetings",
        "av",
        "shortcuts",
        "general",
        "users",
        "security",
        "email",
        "about",
    ):
        assert f'data-pane="{section}"' in html


# ———— host key and picture ————


def test_a_new_host_key(app, post, admin):
    old = me(app).host_key
    assert len(old) == 6 and old.isdigit()
    body = post("/account/host-key").get_json()
    assert body["ok"] and body["host_key"] == me(app).host_key


PNG = b"\x89PNG\r\n\x1a\n" + b"0" * 64


def upload(client, csrf, data=PNG, mimetype="image/png", name="me.png"):
    return client.post(
        "/account/avatar",
        data={"avatar": (io.BytesIO(data), name, mimetype)},
        headers={"X-CSRF": csrf},
        content_type="multipart/form-data",
    )


def test_uploading_and_removing_a_picture(app, client, csrf, post, admin):
    resp = upload(client, csrf)
    url = resp.get_json()["url"]
    assert url.startswith("/avatars/1-") and url.endswith(".png")
    assert client.get(url).data == PNG
    assert f'<img src="{url}" alt="">' in client.get("/").data.decode()
    # A second upload replaces the first file.
    second = upload(client, csrf, mimetype="image/webp", name="me.webp").get_json()["url"]
    assert second.endswith(".webp") and client.get(url).status_code == 404
    assert post("/account/avatar/delete").get_json() == {"ok": True}
    assert me(app).avatar is None and client.get(second).status_code == 404


@pytest.mark.parametrize(
    "data, mimetype, error",
    [
        (b"GIF89a", "image/gif", "Choose a PNG, JPEG or WebP picture."),
        (b"x" * (4 * 1024 * 1024 + 1), "image/jpeg", "Pictures are limited to 4 MB."),
    ],
)
def test_a_picture_must_be_an_image_of_a_sensible_size(client, csrf, admin, data, mimetype, error):
    resp = upload(client, csrf, data, mimetype)
    assert resp.status_code == 400 and resp.get_json() == {"error": error}


def test_no_file_is_refused(client, csrf, admin):
    resp = client.post("/account/avatar", headers={"X-CSRF": csrf}, content_type="multipart/form-data")
    assert resp.status_code == 400


@pytest.mark.parametrize("name", [".secret_key", "..", "missing.png"])
def test_pictures_are_only_pictures(client, admin, name):
    assert client.get(f"/avatars/{name}").status_code == 404


# ———— password ————


def sign_in(app, username, password) -> int:
    from .conftest import token_for

    other = app.test_client()
    token = token_for(other)
    return other.post("/login", data={"_csrf": token, "username": username, "password": password}).status_code


@pytest.mark.parametrize("body", [{"current": "wrong", "new": "password2"}, {"new": "password2"}])
def test_the_current_password_must_be_right(post, admin, body):
    resp = post("/account/password", body)
    assert resp.status_code == 403
    assert resp.get_json() == {"error": "Current password is wrong."}


@pytest.mark.parametrize("new", ["", "short", "1234567"])
def test_a_new_password_needs_eight_characters(post, admin, new):
    resp = post("/account/password", {"current": "password1", "new": new})
    assert resp.status_code == 400
    assert resp.get_json() == {"error": "New passwords need at least 8 characters."}


def test_a_missing_new_password_is_too_short(post, admin):
    resp = post("/account/password", {"current": "password1"})
    assert resp.status_code == 400


def test_changing_the_password(app, post, admin):
    assert post("/account/password", {"current": "password1", "new": "password2"}).get_json() == {"ok": True}
    assert sign_in(app, "admin@example.com", "password1") == 401
    assert sign_in(app, "admin@example.com", "password2") == 302


def test_a_remembered_session_stays_remembered(app, csrf):
    from .conftest import token_for

    client = app.test_client()
    token = token_for(client)
    client.post(
        "/setup", json={"username": "admin@example.com", "password": "password1"}, headers={"X-CSRF": token}
    )
    assert client.get_cookie(client.application.config["REMEMBER_COOKIE_NAME"]) is not None
    resp = client.post(
        "/account/password", json={"current": "password1", "new": "password2"}, headers={"X-CSRF": token}
    )
    assert resp.status_code == 200
    client.delete_cookie(client.application.config["SESSION_COOKIE_NAME"])
    # The new remember-me cookie alone signs the browser back in.
    assert client.get("/", headers={"Accept": "text/html"}).status_code == 200


def test_a_session_without_remember_me_gets_no_cookie(app, client, csrf, admin):
    client.post("/logout", headers={"X-CSRF": csrf})
    token = csrf
    client.post("/login", data={"_csrf": token, "username": "admin@example.com", "password": "password1"})
    client.delete_cookie(client.application.config["REMEMBER_COOKIE_NAME"])
    resp = client.post(
        "/account/password", json={"current": "password1", "new": "password2"}, headers={"X-CSRF": token}
    )
    assert resp.status_code == 200
    assert client.get_cookie(client.application.config["REMEMBER_COOKIE_NAME"]) is None


def test_initials_and_colors_match_the_apps():
    from room.templating import hue, initials

    assert initials("Ada Lovelace") == "AL" and initials("ada") == "A" and initials("") == "?"
    # The same color the desktop app (ui.rs hue) and names.js give the name.
    assert hue("Desk Top") == "hsl(185 45% 48%)"
