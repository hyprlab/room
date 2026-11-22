"""The host portal's pages: Home, Meetings (upcoming, previous and the
personal room), a meeting's own page, and Recordings.

Pages render the shell (app.html) with one page block; what changes things
is JSON in meetings.py, invite.py, polls.py and recordings.py, called from
static/js. Times are shown in the account's timezone (the ``local`` filter).
"""

from datetime import datetime, timedelta

from flask import Blueprint, render_template, request
from flask_login import current_user, login_required
from sqlalchemy import or_

from . import account, admin
from .meeting_models import Meeting, MeetingSession, pretty_code
from .meetings import join_url, next_start, own, personal_room, zone
from .models import utcnow
from .recordings import recordings_for

bp = Blueprint("main", __name__)

TABS = ("upcoming", "previous", "personal")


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


def mine():
    """The meetings this account hosts or is an alternative host of."""
    email = current_user.username.lower()
    query = Meeting.query.filter(Meeting.deleted.is_(False)).filter(
        or_(Meeting.host_id == current_user.id, Meeting.alt_hosts.ilike(f"%{email}%"))
    )
    return [m for m in query if m.host_id == current_user.id or email in m.alt_host_emails()]


def upcoming(days: int | None = None) -> list[tuple[Meeting, datetime]]:
    """Scheduled meetings still to come (or running now), soonest first."""
    now = utcnow()
    horizon = now + timedelta(days=days) if days else None
    found = []
    for meeting in mine():
        start = next_start(meeting, now)
        if meeting.kind != "scheduled" or start is None:
            continue
        if start + timedelta(minutes=meeting.duration) < now or horizon and start > horizon:
            continue
        found.append((meeting, start))
    return sorted(found, key=lambda pair: pair[1])


@bp.route("/")
@login_required
def index():
    return render_page("home.html", "home", upcoming=upcoming(days=7), personal=personal_room(current_user))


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
