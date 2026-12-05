"""After a meeting, and while meetings run: a session's report (attendance,
chat, transcript, polls, recordings), its attendance as CSV, and the admin
dashboard of what is live now. The routes join main's blueprint, which
imports this module."""

import csv
import io
from datetime import timedelta
from pathlib import Path

from flask import Response, abort, current_app, jsonify
from flask_login import current_user, login_required
from sqlalchemy import func

from . import polls, sessions
from .main import bp, render_page
from .meeting_models import Attendee, ChatMessage, Meeting, MeetingSession, Poll, Recording, TranscriptLine
from .models import User, db, utcnow
from .security import admin_required


def _session(session_id: int) -> MeetingSession:
    """A session of the account's own meeting; an admin sees every one."""
    live = db.session.get(MeetingSession, session_id)
    if live is None or (live.meeting.host_id != current_user.id and not current_user.is_admin):
        abort(404)
    return live


def attendance(live: MeetingSession) -> list[Attendee]:
    """Everyone who was let in, in the order they arrived."""
    query = live.attendees.filter(Attendee.status.notin_(("waiting", "denied")))
    return query.order_by(Attendee.created_at).all()


@bp.route("/reports/<int:session_id>")
@login_required
def report(session_id):
    live = _session(session_id)
    messages = live.messages.filter(ChatMessage.to.in_(("everyone", "hosts")), ChatMessage.deleted.is_(False))
    polls_run = live.meeting.polls.filter(Poll.session_id == live.id).order_by(Poll.id)
    return render_page(
        "report.html",
        "meetings",
        live=live,
        meeting=live.meeting,
        people=attendance(live),
        messages=messages.order_by(ChatMessage.id).all(),
        lines=TranscriptLine.query.filter_by(session_id=live.id).order_by(TranscriptLine.id).all(),
        polls=[polls.as_json(p, True) for p in polls_run],
        recordings=Recording.query.filter_by(session_id=live.id).order_by(Recording.created_at).all(),
    )


@bp.route("/reports/<int:session_id>/attendance.csv")
@login_required
def attendance_csv(session_id):
    live = _session(session_id)
    out = io.StringIO()
    writer = csv.writer(out)
    writer.writerow(["Name", "Account", "Role", "First joined (UTC)", "Left (UTC)", "Minutes"])
    for att in attendance(live):
        writer.writerow(
            [
                att.name,
                att.user.username if att.user else "guest",
                att.role,
                att.created_at.strftime("%Y-%m-%d %H:%M:%S"),
                att.left_at.strftime("%Y-%m-%d %H:%M:%S") if att.left_at else "",
                round(att.seconds / 60, 1),
            ]
        )
    resp = Response(out.getvalue(), mimetype="text/csv")
    name = f"attendance-{live.meeting.code}-{live.started_at:%Y%m%d-%H%M}.csv"
    resp.headers["Content-Disposition"] = f'attachment; filename="{name}"'
    return resp


# ———— the admin dashboard ————


def _folder_size(path: Path) -> int:
    if not path.exists():
        return 0
    return sum(f.stat().st_size for f in path.rglob("*") if f.is_file())


def totals() -> dict:
    """The dashboard's numbers, here and in the apps' Overview (api_settings.py)."""
    week = utcnow() - timedelta(days=7)
    seconds = db.session.query(func.coalesce(func.sum(Attendee.seconds), 0)).scalar()
    data = Path(current_app.config["DATA_DIR"])
    return {
        "users": User.query.count(),
        "meetings": Meeting.query.filter_by(deleted=False).count(),
        "sessions_week": MeetingSession.query.filter(MeetingSession.started_at >= week).count(),
        "minutes": int(seconds) // 60,
        "recordings": _folder_size(data / "recordings"),
        "uploads": _folder_size(data / "uploads"),
    }


def live_now() -> list[tuple[MeetingSession, int]]:
    """The meetings running, newest first, with how many people are in each."""
    live = MeetingSession.query.filter(MeetingSession.ended_at.is_(None))
    return [(s, s.present().count()) for s in live.order_by(MeetingSession.started_at.desc())]


@bp.route("/dashboard")
@admin_required
def dashboard():
    return render_page("dashboard.html", "dashboard", live=live_now(), totals=totals())


@bp.post("/dashboard/sessions/<int:session_id>/end")
@admin_required
def end_session(session_id):
    live = db.session.get(MeetingSession, session_id)
    if live is None:
        abort(404)
    if live.ended_at is None:
        sessions.end(live)
    return jsonify(ok=True)
