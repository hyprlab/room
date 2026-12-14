"""What guards every request: the session CSRF token, the admin check, and
the response headers."""

import secrets
from functools import wraps

from flask import Flask, abort, redirect, request, session, url_for
from flask_login import current_user, login_required

from .errors import json_error, wants_json
from .validation import same_secret


def csrf_token() -> str:
    """The session's token. Forms post it as a hidden _csrf field; the JSON
    API sends it as X-CSRF."""
    if "_csrf" not in session:
        session["_csrf"] = secrets.token_hex(16)
    return session["_csrf"]


# Calls that come from LiveKit, signed with its own key, not from a page.
CSRF_EXEMPT = ("webhook.receive",)


def check_csrf():
    if request.method not in ("POST", "PUT", "PATCH", "DELETE") or request.endpoint in CSRF_EXEMPT:
        return None
    sent = request.headers.get("X-CSRF") or request.form.get("_csrf") or ""
    expected = session.get("_csrf", "")
    if not same_secret(sent, expected):
        return json_error("Your session expired. Reload the page and try again.", 400)
    return None


# What an account with a temporary password may do before it chooses its
# own: that page, or the app's call that does the same, and signing out.
WHILE_TEMPORARY = {
    "static",
    "auth.choose_password",
    "auth.logout",
    "account.change_password",
    "api.hello",
    "api.sign_in",
    "api.sign_out",
}


def temporary_password():
    """Holds an account an admin gave a temporary password at the page that
    asks for its own (auth.choose_password)."""
    if request.endpoint in WHILE_TEMPORARY or not current_user.is_authenticated:
        return None
    if not current_user.temporary_password:
        return None
    if wants_json():
        return json_error("Choose your own password first: this one is temporary.", 403)
    return redirect(url_for("auth.choose_password", next=request.full_path.rstrip("?")))


def headers(resp):
    # Dynamic pages must never be replayed from the browser cache: a stale
    # page briefly shows records the user has since changed or deleted.
    if resp.mimetype == "text/html":
        resp.headers["Cache-Control"] = "no-store"
    resp.headers.setdefault("X-Content-Type-Options", "nosniff")
    resp.headers.setdefault("X-Frame-Options", "DENY")
    resp.headers.setdefault("Referrer-Policy", "same-origin")
    # The meeting page needs the camera, the microphone and the screen; no
    # other site framing it gets them.
    resp.headers.setdefault(
        "Permissions-Policy",
        "camera=(self), microphone=(self), display-capture=(self), fullscreen=(self), "
        "picture-in-picture=(self), geolocation=()",
    )
    return resp


def admin_required(view):
    """Signed in (a JSON 401 otherwise) and an admin (403), checked before
    the view looks anything up."""

    @wraps(view)
    @login_required
    def guarded(*args, **kwargs):
        if not current_user.is_admin:
            abort(403)
        return view(*args, **kwargs)

    return guarded


def init_app(app: Flask) -> None:
    app.before_request(check_csrf)
    app.before_request(temporary_password)
    app.after_request(headers)
