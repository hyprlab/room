"""Mail, faked for the tests that send it: no message leaves. The SMTP
connection keeps what it was given (test_mail.py, test_forgot.py)."""

import smtplib

import pytest

from room import mail

SMTP = {"host": "smtp.example.com", "port": "2525", "security": "none", "username": "me", "password": "pw"}
SENDER = "Room <no-reply@room.example>"


class FakeSmtp:
    sent: list = []
    refuse: Exception | None = None

    def __init__(self, host, port, timeout=None, context=None):
        self.host, self.port, self.tls = host, port, context is not None
        self.login_as = None

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        return False

    def starttls(self, context=None):
        self.tls = True

    def login(self, username, password):
        self.login_as = (username, password)

    def send_message(self, message):
        if FakeSmtp.refuse:
            raise FakeSmtp.refuse
        FakeSmtp.sent.append((self, message))


@pytest.fixture()
def outbox(monkeypatch):
    """What was sent, as (connection, message), with mail sent at once."""
    FakeSmtp.sent, FakeSmtp.refuse = [], None
    monkeypatch.setattr(smtplib, "SMTP", FakeSmtp)
    monkeypatch.setattr(smtplib, "SMTP_SSL", FakeSmtp)
    monkeypatch.setattr(mail, "later", lambda *args: mail._deliver(*args))
    return FakeSmtp.sent


@pytest.fixture()
def mailing(post, admin, outbox):
    """A mail server saved by the admin; what it was given."""
    resp = post("/admin/mail", SMTP | {"from": SENDER})
    assert resp.status_code == 200, resp.get_json()
    return outbox
