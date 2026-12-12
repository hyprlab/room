"""A meeting's page and a session's report as JSON for the apps
(docs/API.md): what main.meeting_page and reports.report show in the web
app, joining the API's blueprint."""

from flask import jsonify
from flask_login import login_required

from . import polls
from .api import bp, recording_url, session_json
from .meeting_models import MeetingSession, Poll, Recording
from .meetings import as_json, own
from .reports import attendance, own_session

ROLES = {"host": "Host", "cohost": "Co-host"}


def _when(moment) -> str | None:
    return moment.isoformat() + "Z" if moment else None


@bp.get("/meetings/<int:meeting_id>")
@login_required
def meeting_page(meeting_id):
    meeting = own(meeting_id)
    sessions = meeting.sessions.order_by(MeetingSession.started_at.desc()).limit(50).all()
    past = [{**session_json(s), "running": s.ended_at is None} for s in sessions]
    return jsonify(meeting=as_json(meeting), past=past)


def _attendee(att) -> dict:
    return {
        "name": att.name,
        "account": att.user.username if att.user else "",
        "role": ROLES.get(att.role, "Participant"),
        "joined": _when(att.created_at),
        "left": _when(att.left_at),
        "seconds": att.seconds,
    }


@bp.get("/sessions/<int:session_id>")
@login_required
def report(session_id):
    live = own_session(session_id)
    run = live.meeting.polls.filter(Poll.session_id == live.id).order_by(Poll.id)
    kept = Recording.query.filter_by(session_id=live.id).order_by(Recording.created_at)
    return jsonify(
        session={**session_json(live), "running": live.ended_at is None},
        people=[_attendee(a) for a in attendance(live)],
        polls=[polls.as_json(p, True) for p in run],
        recordings=[recording_url(r) for r in kept],
        csv=f"/reports/{live.id}/attendance.csv",
    )
