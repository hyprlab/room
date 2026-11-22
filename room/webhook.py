"""LiveKit's webhooks: who connected and who left, and rooms closing.

This is the backstop for attendance. A browser says when it connects and
when it leaves (join.presence), but a closed lid or a lost network never
gets to say goodbye; LiveKit always does. When the main room of a session
closes, the session ends.
"""

from flask import Blueprint, jsonify, request

from . import livekit, sessions
from .control import _hand_over
from .meeting_models import Attendee, MeetingSession
from .models import db

bp = Blueprint("webhook", __name__)


def _attendee(identity: str) -> Attendee | None:
    return Attendee.query.filter_by(identity=identity).first() if identity else None


def _left(att: Attendee, room: str) -> None:
    # A move between breakout rooms leaves one room for another: only
    # leaving the room they belong in counts.
    if room != (att.room or att.session.room):
        return
    was_host = att.is_host
    sessions.mark_out(att)
    live = att.session
    if was_host and live.ended_at is None and not sessions.hosts(live):
        _hand_over(live, exclude=att)
        sessions.publish(live)


def _room_finished(room: str) -> None:
    live = MeetingSession.query.filter_by(room=room, ended_at=None).first()
    if live is not None:
        sessions.end(live)


@bp.post("/api/livekit/webhook")
def receive():
    event = livekit.webhook_event(request.get_data(), request.headers.get("Authorization", ""))
    if event is None:
        return jsonify(error="Bad signature."), 401
    kind = event.get("event", "")
    room = (event.get("room") or {}).get("name", "")
    att = _attendee((event.get("participant") or {}).get("identity", ""))
    if kind == "participant_joined" and att is not None and att.status in ("admitted", "in", "left"):
        sessions.mark_in(att)
    elif kind == "participant_left" and att is not None:
        _left(att, room)
    elif kind == "room_finished":
        _room_finished(room)
    db.session.commit()
    return jsonify(ok=True)
