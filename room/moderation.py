"""The host's controls over the meeting as a whole: the in-meeting
settings (the Security menu among them), spotlight, muting, asking people
to unmute or start video, and ending the meeting. Registered with the
dispatcher in control.py."""

from . import livekit, sessions
from .control import _not_above, _target, action
from .meeting_models import Attendee
from .options import OPTIONS, clean
from .validation import refuse

# ———— settings and the meeting itself ————


@action("setting", "host")
def setting(me, data):
    """One or more in-meeting settings: {"values": {"locked": true, ...}}."""
    values = clean(OPTIONS, data.get("values") or {})
    if not values:
        refuse("Nothing to change.")
    live = me.session
    sessions.change_state(live, **values)
    if {"allow_unmute", "allow_video", "share", "suspended"} & values.keys():
        for att in live.present().filter(Attendee.role == "attendee"):
            sessions.update_rights(att)
    if values.get("suspended"):
        sessions.send(live, {"type": "suspended"})
    return {}


@action("spotlight", "host")
def spotlight(me, data):
    live = me.session
    current_list = list(live.state.get("spotlight") or [])
    mode = data.get("mode", "replace")
    target = str(data.get("target") or "")
    if mode == "clear":
        current_list = [] if not target else [i for i in current_list if i != target]
    elif mode == "add" and target not in current_list:
        current_list = (current_list + [target])[-9:]
    elif mode == "replace":
        current_list = [target]
    sessions.change_state(live, spotlight=current_list)
    return {}


@action("end", "host")
def end_meeting(me, data):
    sessions.end(me.session)
    return {"quiet": True}


# ———— asking ————


@action("ask", "host")
def ask(me, data):
    """Ask one person, or everyone, to unmute or start video."""
    what = str(data.get("what") or "")
    if what not in ("unmute", "video"):
        refuse("Ask to unmute or to start video.")
    live = me.session
    targets = (
        [_target(me, data)] if data.get("target") else live.present().filter(Attendee.role == "attendee")
    )
    for att in targets:
        if what == "unmute" and (att.can_unmute is False or not live.state.get("allow_unmute")):
            att.can_unmute = True
            sessions.update_rights(att)
        sessions.send(live, {"type": "ask", "what": what, "from": me.name}, [att.identity])
    return {"quiet": True}


@action("mute", "host")
def mute(me, data):
    """Mute one person's microphone, or stop their camera (what: video)."""
    att = _target(me, data)
    _not_above(me, att)
    source = "CAMERA" if data.get("what") == "video" else "MICROPHONE"
    _mute_source(att.room or me.session.room, att.identity, source)
    sessions.send(me.session, {"type": "muted", "what": source.lower(), "from": me.name}, [att.identity])
    return {"quiet": True}


@action("mute_all", "host")
def mute_all(me, data):
    live = me.session
    if "allow_unmute" in data:
        sessions.change_state(live, allow_unmute=bool(data["allow_unmute"]))
        for att in live.present().filter(Attendee.role == "attendee"):
            att.can_unmute = None
            sessions.update_rights(att)
    keep = set(sessions.hosts(live))
    for room in sessions.rooms(live):
        for person in livekit.participants(room):
            if person.get("identity") not in keep:
                _mute_tracks(room, person, "MICROPHONE")
    sessions.send(live, {"type": "muted_all", "from": me.name})
    return {}


def _mute_tracks(room: str, person: dict, source: str) -> None:
    for track in person.get("tracks", []):
        if track.get("source") == source and not track.get("muted"):
            livekit.mute_track(room, person["identity"], track["sid"])


def _mute_source(room: str, identity: str, source: str) -> None:
    for person in livekit.participants(room):
        if person.get("identity") == identity:
            _mute_tracks(room, person, source)
