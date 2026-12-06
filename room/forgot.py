"""A forgotten password, set again by an emailed link (mail.py). The sign-in
page (and the apps, through /api/v1/forgot) asks for a link; the link opens a
page here that asks for the new password.

A link works once, within an hour: it carries a stamp of the password, so
setting one ends it, and every session of the account with it. The answer
to "send me a link" is the same whether or not the address has an account,
so nobody learns from it who has one.
"""

from flask import Blueprint, current_app, flash, jsonify, redirect, render_template, request, url_for
from flask_login import current_user
from itsdangerous import BadSignature, URLSafeTimedSerializer

from . import mail, turnstile
from .api import bp as api_bp
from .auth import THROTTLED
from .models import User, db
from .validation import clean_email, json_body, password_problem, refuse

bp = Blueprint("forgot", __name__)

LINK_SECONDS = 3600
NO_MAIL = "This server doesn't send email. Ask its admin to set a new password for you."
ON_ITS_WAY = (
    "If {email} has an account here, a link to set a new password is on its way. It works for an hour."
)
GONE = "This link was used already, or is more than an hour old. Ask for a new one on the sign-in page."


def _links() -> URLSafeTimedSerializer:
    return URLSafeTimedSerializer(current_app.config["SECRET_KEY"], salt="room/reset")


def _message(user: User, link: str) -> tuple[str, str]:
    name = current_app.config["APP_NAME"]
    body = (
        f"Someone, probably you, asked to set a new password for {user.username} on {name}.\n\n"
        f"Set it here: {link}\n\n"
        "The link works once, within an hour. Setting a new password signs the account out everywhere. "
        "If it was not you, ignore this message: your password stays as it is."
    )
    return f"Set a new password for {name}", body


def ask(email: str) -> None:
    """Emails a link that sets a new password, if `email` has an account; a
    refusal when this server sends no email or the asker is throttled."""
    server = mail.smtp()
    if server is None or not mail.offers_resets():
        refuse(NO_MAIL, 409)
    throttle = current_app.extensions["sign_in_throttle"]
    key = (request.remote_addr or "?", "forgot")
    if throttle.too_many(key):
        refuse(THROTTLED, 429)
    throttle.record(key)
    user = User.find(email) if email else None
    if user is not None:
        token = _links().dumps({"u": user.id, "s": user.password_stamp})
        link = mail.link_base() + url_for("forgot.reset", token=token)
        mail.later(server, user.username, *_message(user, link))


@bp.route("/forgot", methods=["GET", "POST"])
def forgot():
    if current_user.is_authenticated:
        return redirect(url_for("main.index"))
    if not mail.offers_resets():
        flash(NO_MAIL, "error")
        return redirect(url_for("auth.login"))
    if request.method != "POST":
        return render_template("auth/forgot.html")
    if not turnstile.verify_form():
        flash("Verification failed. Please try again.", "error")
        return render_template("auth/forgot.html"), 400
    email = clean_email(request.form.get("username"))
    ask(email)
    flash(ON_ITS_WAY.format(email=email or "that address"), "info")
    return redirect(url_for("auth.login"))


@api_bp.post("/forgot")
def forgot_link():
    """{email}: the same as the sign-in page's Forgot your password?"""
    email = clean_email(json_body().get("email"))
    ask(email)
    return jsonify(ok=True, message=ON_ITS_WAY.format(email=email or "that address"))


def _holder(token: str) -> User | None:
    """The account the link is for, while it still works."""
    try:
        claim = _links().loads(token, max_age=LINK_SECONDS)
        user = db.session.get(User, int(claim.get("u", 0)))
    except (BadSignature, TypeError, ValueError, AttributeError):
        return None
    return user if user is not None and user.password_stamp == claim.get("s") else None


def _gone():
    return render_template("error.html", code=410, title="This link has run out", message=GONE), 410


@bp.route("/reset/<token>", methods=["GET", "POST"])
def reset(token):
    """Asks before it changes anything, so a mail scanner that follows the
    link changes nothing."""
    user = _holder(token)
    if user is None:
        return _gone()
    if request.method != "POST":
        return render_template("auth/reset.html", email=user.username)
    password = request.form.get("password", "")
    problem = password_problem(password)
    if not problem and password != request.form.get("confirm", ""):
        problem = "Passwords don't match."
    if problem:
        flash(problem, "error")
        return render_template("auth/reset.html", email=user.username), 400
    user.set_password(password)
    db.session.commit()
    flash("Your new password is set. Sign in with it.", "info")
    return redirect(url_for("auth.login"))
