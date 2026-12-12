"""The host portal's pages: Home, Meetings (upcoming, always available,
previous and the personal room), a meeting's own page, and Recordings.

Pages render the shell (app.html) with one page block; what changes things
is JSON in meetings.py, invite.py, polls.py and recordings.py, called from
static/js. Times are shown in the account's timezone (the ``local`` filter).
"""

from datetime import datetime

from flask import Blueprint, render_template, request
from flask_login import current_user, login_required
from sqlalchemy import or_

from . import account, admin
from .meeting_models import Meeting, MeetingSession, pretty_code
from .meetings import ahead, join_url, next_start, own, personal_room, zone
from .models import utcnow
from .recordings import recordings_for

bp = Blueprint("main", __name__)

TABS = ("upcoming", "anytime", "previous", "personal")


@bp.app_template_filter("local")
def local(when: datetime | None, fmt: str = "%a, %b %-d · %-I:%M %p") -> str:
    """A stored UTC time in the signed-in account's timezone."""
    if when is None:
        return ""
    tz = zone(current_user.timezone if current_user.is_authenticated else "UTC")
    return when.replace(tzinfo=zone("UTC")).astimezone(tz).strftime(fmt)


bp.add_app_template_global(utcnow, "now")
bp.add_app_template_filter(pretty_code, "pretty")


@bp.app_template_filter("minutes")
def minutes(seconds: int | None) -> str:
    total = int(seconds or 0) // 60
    hours, rest = divmod(total, 60)
    if not hours:
        return f"{rest} min"
    return f"{hours} h {rest} min" if rest else f"{hours} h"


def render_page(template: str, page: str, **context) -> str:
    """A portal page: the shell, the settings window's context, and the page."""
    return render_template(template, page=page, **admin.pane_context(), **account.pane_context(), **context)


@bp.app_template_global()
def hosts(meeting: Meeting) -> bool:
    """This account hosts the meeting, or is one of its alternative hosts."""
    return meeting.host_id == current_user.id or current_user.username.lower() in meeting.alt_host_emails()


def mine():
    """The meetings this account hosts or is an alternative host of."""
    email = current_user.username.lower()
    query = Meeting.query.filter(Meeting.deleted.is_(False)).filter(
        or_(Meeting.host_id == current_user.id, Meeting.alt_hosts.ilike(f"%{email}%"))
    )
    return [m for m in query if hosts(m)]


def in_progress() -> list[tuple[MeetingSession, int]]:
    """Every meeting running on the server now, the newest first, with how
    many are in it."""
    live = MeetingSession.query.join(Meeting).filter(
        MeetingSession.ended_at.is_(None), Meeting.deleted.is_(False)
    )
    return [(s, s.present().count()) for s in live.order_by(MeetingSession.started_at.desc())]


@bp.app_template_global()
def live_join_url(meeting: Meeting) -> str:
    """Where Join on a meeting in progress goes: with its passcode for one
    this account hosts, else the plain link, which asks for it."""
    return join_url(meeting, with_passcode=hosts(meeting))


def upcoming(days: int | None = None) -> list[tuple[Meeting, datetime]]:
    """This account's scheduled meetings still to come (or running now)."""
    return ahead(mine(), days)


def anytime() -> list[Meeting]:
    """This account's meetings with no set time, always available, by topic."""
    return sorted((m for m in mine() if m.kind == "anytime"), key=lambda m: m.topic.lower())


@bp.route("/")
@login_required
def index():
    return render_page(
        "home.html",
        "home",
        live=in_progress(),
        upcoming=upcoming(days=7),
        anytime=anytime(),
        personal=personal_room(current_user),
    )


def previous_sessions(limit: int = 200) -> list[MeetingSession]:
    query = MeetingSession.query.join(Meeting).filter(MeetingSession.ended_at.isnot(None))
    if not current_user.is_admin:
        query = query.filter(Meeting.host_id == current_user.id)
    return query.order_by(MeetingSession.started_at.desc()).limit(limit).all()


@bp.route("/meetings")
@login_required
def meetings():
    tab = request.args.get("tab", "upcoming")
    tab = tab if tab in TABS else "upcoming"
    context = {"tab": tab}
    if tab == "upcoming":
        context["upcoming"] = upcoming()
    elif tab == "anytime":
        context["anytime"] = anytime()
    elif tab == "previous":
        context["sessions"] = previous_sessions()
    else:
        context["personal"] = personal_room(current_user)
    return render_page("meetings.html", "meetings", **context)


@bp.route("/meetings/<int:meeting_id>")
@login_required
def meeting_page(meeting_id):
    meeting = own(meeting_id)
    sessions = meeting.sessions.order_by(MeetingSession.started_at.desc()).limit(50).all()
    return render_page(
        "meeting_detail.html",
        "meetings",
        meeting=meeting,
        start=next_start(meeting),
        url=join_url(meeting),
        past=sessions,
    )


@bp.route("/recordings")
@login_required
def recordings_page():
    return render_page("recordings.html", "recordings", recordings=recordings_for(current_user))


# The reports and the dashboard add their routes to this blueprint.
from . import reports  # noqa: E402, F401
