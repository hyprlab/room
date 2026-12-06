"""A forgotten password, set again by an emailed link (forgot.py), from the
sign-in page and from the apps."""

from .conftest import token_for
from .conftest_mail import FakeSmtp
from .test_admin import signs_in


def ask(client, email="other@example.com"):
    """Forgot your password? on the sign-in page."""
    return client.post("/forgot", data={"_csrf": token_for(client), "username": email})


def link_in(message) -> str:
    body = message.get_content()
    return next(word for word in body.split() if "/reset/" in word).removeprefix("http://localhost")


def test_without_a_mail_server_nobody_is_offered_a_link(app, client, admin):
    stranger = app.test_client()
    assert b"Forgot your password?" not in stranger.get("/login").data
    assert stranger.get("/forgot").headers["Location"].endswith("/login")
    assert stranger.get("/api/v1/hello").get_json()["resets"] is False
    token = token_for(stranger)
    resp = stranger.post("/api/v1/forgot", json={"email": "a@example.com"}, headers={"X-CSRF": token})
    assert resp.status_code == 409 and "doesn't send email" in resp.get_json()["error"]


def test_with_one_sign_in_offers_it(app, mailing):
    stranger = app.test_client()
    assert b"Forgot your password?" in stranger.get("/login").data
    assert stranger.get("/forgot").status_code == 200
    assert stranger.get("/api/v1/hello").get_json()["resets"] is True


def test_a_link_goes_only_to_an_account_here(app, second_user, mailing):
    stranger = app.test_client()
    for email in ("other@example.com", "nobody@example.com"):
        resp = ask(stranger, email)
        assert resp.status_code == 302 and resp.headers["Location"].endswith("/login")
    assert [m["To"] for _c, m in mailing] == ["other@example.com"]
    page = stranger.get("/login").data.decode()
    assert "If nobody@example.com has an account here, a link to set a new password is on its way." in page


def test_the_link_sets_a_new_password_once_and_signs_out_everywhere(app, second_user, mailing):
    signed_in, _ = second_user
    stranger = app.test_client()
    ask(stranger)
    path = link_in(mailing[0][1])
    page = stranger.get(path)
    assert page.status_code == 200 and b"other@example.com" in page.data
    token = token_for(stranger)
    short = stranger.post(path, data={"_csrf": token, "password": "short", "confirm": "short"})
    assert short.status_code == 400 and b"at least 8 characters" in short.data
    differ = stranger.post(path, data={"_csrf": token, "password": "password2", "confirm": "password3"})
    assert differ.status_code == 400 and b"match" in differ.data
    done = stranger.post(path, data={"_csrf": token, "password": "password2", "confirm": "password2"})
    assert done.status_code == 302 and done.headers["Location"].endswith("/login")
    assert signs_in(app, "other@example.com", "password2")
    assert not signs_in(app, "other@example.com", "password1")
    assert "/login" in signed_in.get("/api/v1/home").headers["Location"]
    assert stranger.get(path).status_code == 410
    again = stranger.post(path, data={"_csrf": token, "password": "password4", "confirm": "password4"})
    assert again.status_code == 410


def test_a_made_up_link_has_run_out(client, admin):
    for path in ("/reset/not-a-link", "/reset/eyJ1IjoxfQ.abc.def"):
        assert client.get(path).status_code == 410


def test_the_apps_ask_for_a_link_too(app, second_user, mailing):
    stranger = app.test_client()
    token = token_for(stranger)
    resp = stranger.post("/api/v1/forgot", json={"email": "Other@Example.com "}, headers={"X-CSRF": token})
    assert resp.status_code == 200 and resp.get_json()["message"].startswith(
        "If other@example.com has an account"
    )
    assert [m["To"] for _c, m in mailing] == ["other@example.com"]


def test_asking_for_links_is_throttled(app, admin, mailing):
    stranger = app.test_client()
    token = token_for(stranger)
    url, headers = "/api/v1/forgot", {"X-CSRF": token}
    codes = [
        stranger.post(url, json={"email": f"x{i}@example.com"}, headers=headers).status_code for i in range(9)
    ]
    assert codes[-1] == 429 and set(codes[:-1]) == {200}


def test_a_signed_in_person_is_sent_home(client, mailing):
    assert client.get("/forgot").headers["Location"].endswith("/")


def test_the_mail_holds_the_link_and_the_account(app, second_user, mailing):
    ask(app.test_client())
    message = mailing[0][1]
    assert message["Subject"] == "Set a new password for Room"
    assert "other@example.com" in message.get_content() and FakeSmtp.refuse is None
    assert message["Content-Transfer-Encoding"] == "7bit" and "/reset/" in message.as_string()
    assert message["Message-ID"].endswith("@room.example>")
