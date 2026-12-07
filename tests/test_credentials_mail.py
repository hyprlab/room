"""A new account's sign-in details, emailed when the admin adding it asks
(admin.py, mail.credentials). No mail leaves (conftest_mail.py)."""

import smtplib

from .conftest_mail import FakeSmtp
from .test_admin import signs_in

USER = {"name": "Grace", "username": "grace@example.com", "password": "Temp-pass-1234"}


def add(post, **extra):
    return post("/admin/users", USER | {"send_details": True} | extra)


def parts(message) -> tuple[str, str]:
    text = message.get_body(("plain",)).get_content()
    html = message.get_body(("html",)).get_content()
    return text, html


def test_the_details_go_to_the_new_account(app, post, mailing):
    resp = add(post, temporary=True)
    assert resp.status_code == 200 and resp.get_json()["emailed"] and "warning" not in resp.get_json()
    message = mailing[-1][1]
    assert message["To"] == "grace@example.com" and message["Subject"] == "Your account on Room"
    text, html = parts(message)
    for body in (text, html):
        assert "Temp-pass-1234" in body and "grace@example.com" in body
        assert "http://localhost/login" in body and "temporary" in body
    assert "Hello Grace" in text and "Sign in</a>" in html
    logo = message.get_body(("related",)).get_payload()[-1]
    assert 'src="cid:logo"' in html and logo["Content-ID"] == "<logo>"
    assert logo.get_content_type() == "image/png" and logo.get_content().startswith(b"\x89PNG")
    assert signs_in(app, "grace@example.com", "Temp-pass-1234")


def test_a_permanent_password_is_not_called_temporary(post, mailing):
    add(post, temporary=False)
    text, html = parts(mailing[-1][1])
    assert "temporary" not in text and "temporary" not in html


def test_the_name_is_escaped_in_the_html(post, mailing):
    add(post, name="<b>Grace</b>")
    _, html = parts(mailing[-1][1])
    assert "<b>Grace</b>" not in html and "&lt;b&gt;Grace&lt;/b&gt;" in html


def test_without_the_box_ticked_nothing_is_sent(post, mailing):
    resp = add(post, send_details=False)
    assert resp.get_json()["emailed"] is False and len(mailing) == 0


def test_without_a_mail_server_the_user_is_not_added(app, post, admin):
    resp = add(post)
    assert resp.status_code == 400
    assert resp.get_json() == {"error": "Set a mail server in Settings, Email, to email the sign-in details."}
    assert not signs_in(app, "grace@example.com", "Temp-pass-1234")


def test_a_refused_message_still_adds_the_user_and_says_why(app, post, mailing):
    FakeSmtp.refuse = smtplib.SMTPRecipientsRefused({"grace@example.com": (550, b"No such user")})
    answer = add(post).get_json()
    assert answer["ok"] and answer["emailed"] is False
    assert answer["warning"].startswith("Grace was added, but the email didn't go out:")
    assert signs_in(app, "grace@example.com", "Temp-pass-1234")
