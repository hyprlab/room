"""Running meetings: starting a session, letting people in, what each person
may publish, and keeping LiveKit's view of the room in step.

The database is the authority. Every change a host makes lands here first;
then ``publish`` writes the room's metadata (the in-meeting settings and who
is host), which LiveKit hands to every browser in the room, and
``update_rights`` changes what LiveKit lets each person publish, so a muted
or stopped participant is held to it by the media server, not by the page.
"""

import secrets

from flask import session as cookie

from . import admin, livekit
from .meeting_models import Attendee, Meeting, MeetingSession, new_identity
from .models import db, utcnow

# Room names: the meeting code, a dash and a short random part, so every
# session is a fresh LiveKit room with nothing left over from the last.
TOPIC = "room"


def browser_key() -> str:
    """This browser's key, kept in the session cookie: it ties a guest to
    the same attendee across a reload."""
    if "room_key" not in cookie:
        cookie["room_key"] = secrets.token_hex(16)
        cookie.permanent = True
    return cookie["room_key"]


def start(meeting: Meeting, by_host: bool) -> MeetingSession:
    state = {k: v for k, v in meeting.options.items()}
    # A meeting holds no more than the server allows (Settings, Server, General).
    state["max_participants"] = min(int(state.get("max_participants", 50)), admin.max_participants())
    state.update({"spotlight": [], "recording": {}, "breakouts": None, "poll": None, "rev": 0})
    live = MeetingSession(
        meeting_id=meeting.id,
        room=f"{meeting.code}-{secrets.token_hex(3)}",
        host_started=by_host,
    )
    live.state = state
    db.session.add(live)
    db.session.commit()
    return live


def end(live: MeetingSession) -> None:
    """End the session for everyone: in the database first, then the rooms."""
    now = utcnow()
    live.ended_at = now
    for att in live.attendees.filter(Attendee.status.in_(("waiting", "admitted", "in"))):
        settle(att, now)
        att.status = "left"
    db.session.commit()
    send(live, {"type": "ended"})
    for room in rooms(live):
        livekit.delete_room(room)


def settle(att: Attendee, now) -> None:
    """Count the time since they joined into their attendance."""
    if att.status == "in" and att.joined_at:
        att.seconds += int((now - att.joined_at).total_seconds())
        att.left_at = now
        att.joined_at = None


def rooms(live: MeetingSession) -> list[str]:
    """The main room and any breakout rooms."""
    breakouts = live.state.get("breakouts") or {}
    return [live.room] + [room["room"] for room in breakouts.get("rooms", [])]


# ———— who may do what ————


def _allowed(att: Attendee, own, state: dict, key: str, on_value=True) -> bool:
    if own is not None:
        return bool(own)
    return state.get(key) == on_value


def sources(att: Attendee, state: dict) -> list[str]:
    """What LiveKit lets this person publish now."""
    if att.is_host:
        return list(livekit.SOURCES)
    if state.get("suspended"):
        return []
    found = []
    if _allowed(att, att.can_video, state, "allow_video"):
        found.append("camera")
    if _allowed(att, att.can_unmute, state, "allow_unmute"):
        found.append("microphone")
    if _allowed(att, att.can_share, state, "share", "all"):
        found += ["screen_share", "screen_share_audio"]
    return found


def attributes(att: Attendee) -> dict:
    """What every browser sees on the person: role, hand, feedback."""
    return {
        "role": att.role,
        "hand": att.hand_at.isoformat() + "Z" if att.hand_at else "",
        "feedback": att.feedback,
        "user": "1" if att.user_id else "",
        "avatar": f"/avatars/{att.user.avatar}" if att.user and att.user.avatar else "",
    }


def token(att: Attendee) -> dict:
    live = att.session
    room = att.room or live.room
    return {
        "token": livekit.access_token(
            room, att.identity, att.name, sources(att, live.state), attributes(att)
        ),
        "room": room,
        "identity": att.identity,
    }


def update_rights(att: Attendee) -> None:
    """Tell LiveKit what this person may publish, and what others see on them."""
    livekit.update_participant(
        att.room or att.session.room,
        att.identity,
        sources=sources(att, att.session.state),
        attributes=attributes(att),
    )


# ———— the room's shared state ————


def metadata(live: MeetingSession) -> dict:
    meeting = live.meeting
    roles = {a.identity: a.role for a in live.attendees.filter(Attendee.role != "attendee")}
    return {
        "code": meeting.code,
        "topic": meeting.topic,
        "host": meeting.host.display_name,
        # Everyone in the meeting may invite others, as the info dialog does.
        "passcode": meeting.passcode,
        "state": live.state,
        "roles": roles,
        "started": live.started_at.isoformat() + "Z",
    }


def change_state(live: MeetingSession, **changes) -> dict:
    state = live.state
    state.update(changes)
    state["rev"] = state.get("rev", 0) + 1
    live.state = state
    return state


def publish(live: MeetingSession) -> None:
    """Write the session's state to every room it has."""
    meta = metadata(live)
    for room in rooms(live):
        livekit.set_room_metadata(room, meta)


def open_room(live: MeetingSession, room: str) -> None:
    """Create a room in LiveKit with the session's state on it."""
    cap = int(live.state.get("max_participants", 50))
    livekit.ensure_room(room, metadata(live), cap + 5)


def send(live: MeetingSession, payload: dict, to: list[str] | None = None, room: str | None = None) -> None:
    """A message from the server to the browsers in the session."""
    for name in [room] if room else rooms(live):
        livekit.send(name, TOPIC, payload, to)


def hosts(live: MeetingSession) -> list[str]:
    return [a.identity for a in live.attendees.filter(Attendee.role != "attendee", Attendee.status == "in")]


def tell_hosts(live: MeetingSession, payload: dict) -> None:
    targets = hosts(live)
    if targets:
        send(live, payload, targets)


# ———— letting people in ————


def find_attendee(live: MeetingSession, key: str, user_id: int | None) -> Attendee | None:
    query = live.attendees.filter(Attendee.key == key)
    found = query.order_by(Attendee.id.desc()).first()
    if found is None and user_id:
        found = live.attendees.filter(Attendee.user_id == user_id).order_by(Attendee.id.desc()).first()
    return found


def new_attendee(live: MeetingSession, key: str, user, name: str, role: str) -> Attendee:
    att = Attendee(
        session=live,
        identity=new_identity(),
        key=key,
        user_id=user.id if user else None,
        name=name,
        role=role,
    )
    db.session.add(att)
    return att


def admit(att: Attendee) -> None:
    att.status = "admitted"
    att.room = None
    live = att.session
    if not live.host_started and att.is_host:
        live.host_started = True


def mark_in(att: Attendee) -> None:
    if att.status != "in":
        att.status = "in"
        att.joined_at = utcnow()
    live = att.session
    live.peak = max(live.peak, live.present().count())


def mark_out(att: Attendee) -> None:
    if att.status == "in":
        settle(att, utcnow())
        att.status = "left"
