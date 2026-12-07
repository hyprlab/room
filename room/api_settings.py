"""What the settings window shows, for the apps: what the web app's
settings sections are rendered with (account.pane_context, admin.pane_context),
as one JSON answer. Changes go through the same routes the web app posts to.
Its routes join the API's blueprint (api.py)."""

from flask import jsonify
from flask_login import current_user, login_required

from . import account, admin, auth, reports
from .api import bp, me_json
from .meeting_models import pretty_code
from .options import prefs_with_defaults, with_defaults
from .security import admin_required


def _account() -> dict:
    user = current_user
    return {
        **me_json(user),
        "pmi": pretty_code(user.pmi) if user.pmi else "",
        "hostKey": user.host_key or "",
        "since": user.created_at.strftime("%B %Y"),
    }


def _admin() -> dict | None:
    """The Admin and Security sections, for admins only."""
    if not current_user.is_admin:
        return None
    pane = admin.pane_context()
    counts = pane["admin_meeting_counts"]
    users = [
        {
            **me_json(u),
            "joined": u.created_at.strftime("%b %-d, %Y"),
            "meetings": counts.get(u.id, 0),
            "you": u.id == current_user.id,
        }
        for u in pane["admin_users"]
    ]
    return {
        "registration": auth.registration_open(),
        "workerMinutes": pane["inst_worker"],
        "maxParticipants": pane["inst_max"],
        "users": users,
        "turnstile": pane["turnstile"],
        "mail": pane["mail"],
        "newPassword": pane["new_password"],
    }


@bp.get("/settings")
@login_required
def settings():
    from . import __version__  # set after the modules load

    return jsonify(
        version=__version__,
        account=_account(),
        defaults=with_defaults(current_user.meeting_defaults),
        prefs=prefs_with_defaults(current_user.prefs),
        optionLabels=account.OPTION_LABELS,
        prefLabels=account.PREF_LABELS,
        timezones=sorted(account.timezones()),
        admin=_admin(),
    )


@bp.get("/server")
@admin_required
def server():
    """Settings, Server, Overview: the web app's dashboard (reports.py)."""
    from . import __version__  # set after the modules load

    live = [
        {
            "id": s.id,
            "topic": s.meeting.topic,
            "code": s.meeting.code,
            "passcode": s.meeting.passcode or "",
            "host": s.meeting.host.display_name,
            "started": s.started_at.isoformat() + "Z",
            "present": present,
        }
        for s, present in reports.live_now()
    ]
    return jsonify(version=__version__, totals=reports.totals(), live=live)
