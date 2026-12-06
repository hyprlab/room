"""Email from the server (mail.py): the admin's mail settings and the test
message. No mail leaves: the SMTP connection is a fake that keeps what it
was given. Setting a forgotten password by email is test_forgot.py."""

import smtplib

import pytest

from room import mail

from .conftest_mail import SENDER, SMTP, FakeSmtp
from .test_admin import setting

REAL_LATER = mail.later


def test_the_settings_keep_their_password_and_say_where_links_go(app, post, mailing):
    assert setting(app, "smtp_password") == "pw"
    shown = post("/admin/mail", SMTP | {"from": SENDER, "password": ""}).get_json()["mail"]
    assert shown["hasPassword"] and "password" not in shown
    assert shown["links"] == "http://localhost" and shown["on"]
    assert setting(app, "smtp_password") == "pw"


def test_an_empty_server_turns_email_off(post, mailing):
    shown = post("/admin/mail", {"host": ""}).get_json()["mail"]
    assert not shown["on"] and shown["host"] == "" and shown["security"] == "starttls"


@pytest.mark.parametrize(
    "body, error",
    [
        ({"port": "x"}, "The port is a number, such as 587."),
        ({"port": "70000"}, "The port is a number, such as 587."),
        ({"security": "ssl"}, "Choose how to reach the mail server."),
        ({"from": "nobody"}, "The sender is not an email address."),
        ({"from": ""}, "Enter the address mail comes from."),
        ({"username": "x" * 301}, "That is too long for a mail setting."),
    ],
)
def test_the_settings_refuse_what_is_not_one(post, admin, body, error):
    resp = post("/admin/mail", SMTP | {"from": SENDER} | body)
    assert resp.status_code == 400 and resp.get_json() == {"error": error}


def test_only_an_admin_sets_the_mail_server(second_user):
    other, token = second_user
    for url in ("/admin/mail", "/admin/mail/test"):
        assert other.post(url, json=SMTP, headers={"X-CSRF": token}).status_code == 403


def test_a_test_message_goes_to_the_admin_and_says_what_failed(post, mailing):
    resp = post("/admin/mail/test")
    assert resp.status_code == 200 and resp.get_json()["to"] == "admin@example.com"
    conn, message = mailing[-1]
    assert message["To"] == "admin@example.com" and message["From"] == SENDER
    assert conn.login_as == ("me", "pw") and not conn.tls
    FakeSmtp.refuse = smtplib.SMTPRecipientsRefused({"admin@example.com": (550, b"No such user")})
    resp = post("/admin/mail/test")
    assert resp.status_code == 502 and resp.get_json()["error"].startswith("The mail server said:")


def test_the_mail_server_is_reached_the_way_the_admin_chose(post, mailing):
    post("/admin/mail", SMTP | {"from": SENDER, "security": "starttls", "username": ""})
    post("/admin/mail/test")
    conn = mailing[-1][0]
    assert conn.tls and conn.login_as is None and conn.port == 2525


def test_a_refused_reply_reads_as_the_server_said_it(post, mailing):
    FakeSmtp.refuse = smtplib.SMTPAuthenticationError(535, b"Bad credentials")
    assert post("/admin/mail/test").get_json()["error"] == "The mail server said: 535 Bad credentials"


def test_no_test_message_without_a_mail_server(post, admin):
    resp = post("/admin/mail/test")
    assert resp.status_code == 400 and resp.get_json() == {"error": "Save a mail server and a sender first."}


def test_the_email_section_shows_for_admins(client, mailing):
    page = client.get("/").data
    assert b'id="mail-form"' in page and b"smtp.example.com" in page and b"Links in emails point at" in page
    assert b'value="pw"' not in page


def test_the_settings_window_gets_the_mail_settings(client, mailing):
    shown = client.get("/api/v1/settings").get_json()["admin"]["mail"]
    assert shown["host"] == "smtp.example.com" and shown["hasPassword"] and "password" not in shown


def test_mail_that_cannot_go_out_is_logged_not_raised(app, mailing, caplog):
    FakeSmtp.refuse = OSError("connection refused")
    with app.app_context():
        server = mail.smtp()
    REAL_LATER(server, "a@example.com", "s", "b").join()
    assert "could not send mail: connection refused" in caplog.text
