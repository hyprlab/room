"""Email from this server: the SMTP server an admin sets in Settings, Email.
With one set, people who forget their password can have a link emailed that
sets a new one (forgot.py), and an admin adding a user can email them their
sign-in details (credentials()). Without one, Room sends no email at all.

The settings live in the database and change without a restart. The
password is never shown again: the section says one is saved, and a new one
replaces it. Mail goes out on a thread of its own, so a slow mail server
holds up nobody, and the answer to "send me a link" takes as long whether or
not the address has an account.
"""

import logging
import smtplib
import ssl
import threading
from dataclasses import dataclass
from email.message import EmailMessage
from email.utils import formatdate, make_msgid, parseaddr
from pathlib import Path

from flask import Blueprint, current_app, jsonify, render_template, request, url_for
from flask_login import current_user

from .models import get_setting, set_setting
from .security import admin_required
from .validation import json_body, refuse

bp = Blueprint("mail", __name__, url_prefix="/admin/mail")
log = logging.getLogger(__name__)

SECURITIES = ("starttls", "tls", "none")
FIELDS = ("host", "port", "security", "username", "from")
TIMEOUT = 20


@dataclass
class Smtp:
    host: str
    port: int
    security: str  # "starttls", "tls" or "none"
    username: str
    password: str
    sender: str


class MailFailed(Exception):
    """What the mail server, or the way to it, said."""


def smtp() -> Smtp | None:
    """The mail server, once its address and sender are set."""
    host, sender = get_setting("smtp_host") or "", get_setting("smtp_from") or ""
    if not host or not sender:
        return None
    port = get_setting("smtp_port") or ""
    return Smtp(
        host=host,
        port=int(port) if port.isdigit() else 587,
        security=get_setting("smtp_security") or "starttls",
        username=get_setting("smtp_username") or "",
        password=get_setting("smtp_password") or "",
        sender=sender,
    )


def link_base() -> str:
    """Where emailed links point: the address the admin saved the settings
    from. Never the address a request came in on, which whoever asks for a
    link could choose, and so steal the link."""
    return get_setting("smtp_links") or ""


def offers_resets() -> bool:
    """Whether sign-in offers "Forgot your password?" (forgot.py)."""
    return smtp() is not None and bool(link_base())


def settings_json() -> dict:
    """The section's values; the password only as whether one is saved."""
    found = {key: get_setting(f"smtp_{key}") or "" for key in FIELDS}
    found["security"] = found["security"] or "starttls"
    return found | {
        "hasPassword": bool(get_setting("smtp_password")),
        "links": link_base(),
        "on": offers_resets(),
    }


def _connect(server: Smtp) -> smtplib.SMTP:
    context = ssl.create_default_context()
    if server.security == "tls":
        return smtplib.SMTP_SSL(server.host, server.port, timeout=TIMEOUT, context=context)
    conn = smtplib.SMTP(server.host, server.port, timeout=TIMEOUT)
    if server.security != "none":
        conn.starttls(context=context)
    return conn


def _said(err: Exception) -> str:
    if isinstance(err, smtplib.SMTPResponseException):
        said = err.smtp_error
        text = said.decode(errors="replace") if isinstance(said, bytes) else str(said)
        return f"{err.smtp_code} {text}".strip()
    return str(err) or type(err).__name__


def _domain(sender: str) -> str | None:
    """The sender's domain, for the Message-ID: the container's own host name
    is nothing a mail filter recognizes."""
    return parseaddr(sender)[1].rpartition("@")[2] or None


def send(server: Smtp, to: str, subject: str, body: str, html: str | None = None, images=None) -> None:
    """Sends `body` to `to`, with `html` as the richer copy where given and
    `images` ({content id: PNG}) inside it, which it shows as `cid:<id>`;
    MailFailed with the mail server's own answer."""
    message = EmailMessage()
    message["From"], message["To"], message["Subject"] = server.sender, to, subject
    message["Date"] = formatdate(localtime=False)
    message["Message-ID"] = make_msgid(domain=_domain(server.sender))
    # 7bit where it can be, so a link is never broken across lines.
    message.set_content(body, cte="7bit" if body.isascii() else None)
    if html:
        message.add_alternative(html, subtype="html")
        for cid, png in (images or {}).items():
            message.get_payload()[-1].add_related(png, "image", "png", cid=f"<{cid}>", filename=f"{cid}.png")
    try:
        with _connect(server) as conn:
            if server.username:
                conn.login(server.username, server.password)
            conn.send_message(message)
    except (smtplib.SMTPException, OSError, ValueError) as err:
        raise MailFailed(_said(err)) from err


def _deliver(server: Smtp, to: str, subject: str, body: str) -> None:
    try:
        send(server, to, subject, body)
    except MailFailed as err:
        log.warning("could not send mail: %s", err)


def later(server: Smtp, to: str, subject: str, body: str) -> threading.Thread:
    """Sends in the background: a message that can't go out doesn't stop
    what asked for it, and the log says why."""
    thread = threading.Thread(target=_deliver, args=(server, to, subject, body), daemon=True)
    thread.start()
    return thread


def _email_logo() -> bytes:
    """The logo as mail clients show it: a PNG, since most show no SVG,
    drawn from static/img/logo-dark.svg at three times its size."""
    return (Path(current_app.static_folder) / "img" / "logo-email.png").read_bytes()


def credentials(user, password: str, by: str) -> str | None:
    """Emails a new account its sign-in details, as the admin `by` set them;
    what went wrong, or None. Sent at once, so the admin hears if it fails."""
    server = smtp()
    if server is None or not link_base():
        return "This server doesn't send email."
    name = current_app.config["APP_NAME"]
    facts = {
        "app_name": name,
        "user": user,
        "password": password,
        "by": by,
        "server": link_base(),
        "sign_in": link_base() + url_for("auth.login"),
    }
    text = render_template("email/credentials.txt", **facts)
    html = render_template("email/credentials.html", **facts)
    try:
        send(server, user.username, f"Your account on {name}", text, html, {"logo": _email_logo()})
    except MailFailed as err:
        return str(err)
    return None


def _sender_ok(sender: str) -> bool:
    _, address = parseaddr(sender)
    return "@" in address and " " not in address and bool(address.split("@")[-1])


def _checked(data: dict) -> dict:
    """The form's values, or a refusal naming the one that's wrong."""
    if data.get("port") and not (data["port"].isdigit() and 0 < int(data["port"]) < 65536):
        refuse("The port is a number, such as 587.")
    if data.get("security", "starttls") not in SECURITIES:
        refuse("Choose how to reach the mail server.")
    if data.get("from") and not _sender_ok(data["from"]):
        refuse("The sender is not an email address.")
    if data.get("host") and not data.get("from"):
        refuse("Enter the address mail comes from.")
    if any(len(value) > 300 for value in data.values()):
        refuse("That is too long for a mail setting.")
    return data


@bp.post("")
@admin_required
def save():
    """{host, port, security, username, password, from}; a password left
    empty keeps the one saved. An empty host turns email off."""
    data = _checked({key: str(value or "").strip() for key, value in json_body().items()})
    for key in FIELDS:
        set_setting(f"smtp_{key}", data.get(key, ""))
    if data.get("password"):
        set_setting("smtp_password", data["password"])
    # Saved by an admin, so links point at an address someone chose on purpose.
    set_setting("smtp_links", request.host_url.rstrip("/"))
    return jsonify(ok=True, mail=settings_json())


@bp.post("/test")
@admin_required
def test():
    """A message to the admin asking, through the mail server as saved."""
    server = smtp()
    if server is None:
        refuse("Save a mail server and a sender first.")
    body = "This server can send email. People who forget their password can have a link emailed to set a new one."
    try:
        send(server, current_user.username, f"A test message from {current_app.config['APP_NAME']}", body)
    except MailFailed as err:
        refuse(f"The mail server said: {err}", 502)
    return jsonify(ok=True, to=current_user.username)
