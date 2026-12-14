"""What people do in a meeting that the server has to know about: raising a
hand, renaming, and every host control (mute, admit, spotlight, lock,
remove, roles, the security settings, ending the meeting).

One route takes {"action": ..., ...}. Each action is a function here, marked
by who may use it. After it runs, the session's state goes to every browser
(sessions.publish), and LiveKit is told what changed for whom.
"""

from flask import Blueprint, jsonify

from . import livekit, sessions
from .join import current
from .meeting_models import Attendee
from .models import db, utcnow
from .validation import json_body, refuse, same_secret

bp = Blueprint("control", __name__)

ACTIONS: dict = {}
FEEDBACK = ("", "yes", "no", "slow", "fast", "away")


def action(name: str, who: str = "anyone"):
    """Register an action. who: anyone, host (host or co-host), owner (host)."""

    def register(fn):
        ACTIONS[name] = (who, fn)
        return fn

    return register


def _target(me: Attendee, data: dict) -> Attendee:
    identity = str(data.get("target") or "")
    att = me.session.attendees.filter(Attendee.identity == identity).first()
    if att is None:
        refuse("That person is no longer in the meeting.", 404)
    return att


def _not_above(me: Attendee, att: Attendee) -> None:
    """A co-host can't act on the host."""
    if att.role == "host" and me.role != "host":
        refuse("Only the host can do that to the host.", 403)


@bp.post("/api/m/<code>/do")
def do(code):
    me = current(code)
    data = json_body()
    name = str(data.get("action") or "")
    if name not in ACTIONS:
        refuse("That isn't something you can do in a meeting.")
    who, fn = ACTIONS[name]
    if who == "host" and not me.is_host or who == "owner" and me.role != "host":
        refuse("Only the host can do that.", 403)
    result = fn(me, data) or {}
    db.session.commit()
    if not result.pop("quiet", False):
        sessions.publish(me.session)
    return jsonify(ok=True, **result)


# ———— anyone ————


@action("hand")
def hand(me, data):
    me.hand_at = utcnow() if data.get("value") else None
    sessions.update_rights(me)
    return {"quiet": True}


@action("feedback")
def feedback(me, data):
    value = str(data.get("value") or "")
    if value not in FEEDBACK:
        refuse("That isn't a feedback option.")
    me.feedback = value
    sessions.update_rights(me)
    return {"quiet": True}


@action("rename")
def rename(me, data):
    att = _target(me, data) if data.get("target") else me
    if att is not me and not me.is_host:
        refuse("Only the host can rename someone else.", 403)
    if att is me and not me.is_host and not me.session.state.get("allow_rename"):
        refuse("The host has turned off renaming.", 403)
    name = " ".join(str(data.get("name") or "").split())[:80]
    if not name:
        refuse("Names can't be empty.")
    att.name = name
    livekit.update_participant(att.room or att.session.room, att.identity, name=name)
    return {"quiet": True}


@action("leave")
def leave(me, data):
    sessions.mark_out(me)
    live = me.session
    if me.is_host and not sessions.hosts(live):
        _hand_over(live, exclude=me)
    return {}


@action("claim_host")
def claim_host(me, data):
    owner = me.session.meeting.host
    if not same_secret(str(data.get("key") or "").strip(), owner.host_key):
        refuse("That host key is not right.", 403)
    _set_role(me, "host")
    return {}


def _hand_over(live, exclude: Attendee) -> None:
    """The last host left with people still in: the longest-present co-host,
    else the longest-present participant, becomes host."""
    present = live.present().filter(Attendee.id != exclude.id).order_by(Attendee.joined_at).all()
    if not present:
        return
    chosen = next((a for a in present if a.role == "cohost"), present[0])
    _set_role(chosen, "host")
    sessions.send(live, {"type": "host", "identity": chosen.identity, "name": chosen.name})


# ———— roles and people ————


def _set_role(att: Attendee, role: str) -> None:
    att.role = role
    sessions.update_rights(att)


@action("role", "owner")
def role(me, data):
    att = _target(me, data)
    new = str(data.get("role") or "")
    if new not in ("host", "cohost", "attendee"):
        refuse("That isn't a role.")
    if new == "host" and att is not me:
        _set_role(me, "cohost")  # one host at a time; the old one stays a co-host
    _set_role(att, new)
    return {}


@action("remove", "host")
def remove(me, data):
    att = _target(me, data)
    _not_above(me, att)
    sessions.mark_out(att)
    att.status = "removed" if data.get("block", True) else "left"
    sessions.send(me.session, {"type": "removed"}, [att.identity])
    livekit.remove_participant(att.room or att.session.room, att.identity)
    return {}


@action("to_waiting", "host")
def to_waiting(me, data):
    att = _target(me, data)
    _not_above(me, att)
    sessions.mark_out(att)
    att.status = "waiting"
    att.joined_at = None
    sessions.send(me.session, {"type": "to_waiting"}, [att.identity])
    livekit.remove_participant(att.room or att.session.room, att.identity)
    sessions.tell_hosts(me.session, {"type": "waiting"})
    return {"quiet": True}


@action("admit", "host")
def admit(me, data):
    live = me.session
    query = live.attendees.filter(Attendee.status == "waiting")
    if not data.get("all"):
        query = query.filter(Attendee.identity == str(data.get("target") or ""))
    for att in query:
        sessions.admit(att)
    sessions.tell_hosts(live, {"type": "waiting"})
    return {"quiet": True}


@action("deny", "host")
def deny(me, data):
    att = _target(me, data)
    if att.status == "waiting":
        att.status = "denied"
    sessions.tell_hosts(me.session, {"type": "waiting"})
    return {"quiet": True}


@action("waiting", "host")
def waiting(me, data):
    people = me.session.attendees.filter(Attendee.status == "waiting").order_by(Attendee.created_at)
    return {"quiet": True, "waiting": [{"identity": a.identity, "name": a.name} for a in people]}


@action("allow", "host")
def allow(me, data):
    """Let one person unmute, share, start video or record, or take it back."""
    att = _target(me, data)
    what = {"unmute": "can_unmute", "share": "can_share", "video": "can_video", "record": "can_record"}
    column = what.get(str(data.get("what") or ""))
    if column is None:
        refuse("That isn't a permission.")
    setattr(att, column, bool(data.get("value")))
    sessions.update_rights(att)
    sessions.send(me.session, {"type": "rights"}, [att.identity])
    return {"quiet": True}


@action("lower_hands", "host")
def lower_hands(me, data):
    query = me.session.attendees.filter(Attendee.hand_at.isnot(None))
    if data.get("target"):
        query = query.filter(Attendee.identity == str(data["target"]))
    for att in query:
        att.hand_at = None
        sessions.update_rights(att)
    return {"quiet": True}


# The host's settings, spotlight, muting and asking register themselves.
from . import moderation  # noqa: E402, F401
