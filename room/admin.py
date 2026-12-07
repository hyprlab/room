"""Instance settings, registration and user management, for admins only."""

from flask import Blueprint, current_app, jsonify
from flask_login import current_user
from sqlalchemy import func

from . import mail, turnstile
from .meeting_models import Meeting
from .models import User, db, int_setting, new_password, set_setting
from .security import admin_required
from .validation import (
    bounded_int,
    check,
    clean_email,
    clean_name,
    email_problem,
    json_body,
    password_problem,
    refuse,
)

bp = Blueprint("admin", __name__, url_prefix="/admin")

INSTANCE_SETTINGS = {
    # key: (lowest, highest, how the error names it)
    "worker_minutes": (0, 1440, "The background interval"),
    "max_participants": (2, 100, "The participant limit"),
}


def pane_context() -> dict:
    """What the Admin and Security sections need. Empty for anyone else, so
    the queries never run for an ordinary account."""
    if not current_user.is_admin:
        return {}
    counts = db.session.query(Meeting.host_id, func.count(Meeting.id)).filter(
        Meeting.deleted.is_(False), Meeting.kind != "personal"
    )
    return {
        "admin_users": User.query.order_by(User.created_at).all(),
        "admin_meeting_counts": dict(counts.group_by(Meeting.host_id).all()),
        "inst_worker": int_setting("worker_minutes", current_app.config["WORKER_MINUTES"]),
        "inst_max": max_participants(),
        "turnstile": turnstile.status(),
        "mail": mail.settings_json(),
        "new_password": new_password(),
    }


def max_participants() -> int:
    """How many people a meeting holds: the admin setting, else MAX_PARTICIPANTS."""
    return int_setting("max_participants", current_app.config["MAX_PARTICIPANTS"])


@bp.post("/instance")
@admin_required
def instance():
    data = json_body()
    for key, (low, high, label) in INSTANCE_SETTINGS.items():
        if key in data:
            # Saved as each passes: a later bad value leaves earlier ones saved.
            set_setting(key, str(bounded_int(data[key], low, high, label)))
    return jsonify(ok=True)


@bp.post("/registration")
@admin_required
def registration():
    open_ = bool(json_body().get("open"))
    set_setting("registration_open", "1" if open_ else "0")
    return jsonify(ok=True, open=open_)


@bp.post("/users")
@admin_required
def create_user():
    data = json_body()
    username = clean_email(data.get("username"))
    password = data.get("password") or ""
    check(email_problem(username))
    check(password_problem(password))
    if User.find(username):
        refuse("An account with that email already exists.", 409)
    emailing = bool(data.get("send_details"))
    if emailing and not mail.offers_resets():
        refuse("Set a mail server in Settings, Email, to email the sign-in details.")
    user = User.create(
        username,
        password,
        name=clean_name(data.get("name")),
        is_admin=bool(data.get("is_admin")),
        temporary=bool(data.get("temporary")),
    )
    answer = {"ok": True, "id": user.id, "emailed": False}
    if emailing:
        problem = mail.credentials(user, password, current_user.display_name)
        answer["emailed"] = problem is None
        if problem:
            answer["warning"] = f"{user.display_name} was added, but the email didn't go out: {problem}"
    return jsonify(answer)


@bp.get("/password")
@admin_required
def suggest_password():
    """Another strong password for the Add user form."""
    return jsonify(password=new_password())


@bp.post("/users/<int:user_id>/password")
@admin_required
def reset_password(user_id):
    user = db.get_or_404(User, user_id)
    new = json_body().get("new", "")
    check(password_problem(new))
    user.set_password(new)
    db.session.commit()
    return jsonify(ok=True)


@bp.post("/users/<int:user_id>/toggle-admin")
@admin_required
def toggle_admin(user_id):
    user = db.get_or_404(User, user_id)
    if user.id == current_user.id:
        refuse("You can't change your own admin status.")
    user.is_admin = not user.is_admin
    db.session.commit()
    return jsonify(ok=True, is_admin=user.is_admin)


@bp.post("/users/<int:user_id>/delete")
@admin_required
def delete_user(user_id):
    user = db.get_or_404(User, user_id)
    if user.id == current_user.id:
        refuse("You can't delete your own account from here.")
    db.session.delete(user)  # their meetings cascade through the relationship
    db.session.commit()
    return jsonify(ok=True)
