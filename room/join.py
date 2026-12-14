"""Joining a meeting: the page a shared link opens, and the calls it makes.

No account is needed. The link carries the meeting ID and its passcode; the
page asks for a name (remembered in the browser), shows the camera and
microphone, and one click joins. A signed-in host who opens their own link
starts the meeting. The waiting room, a locked meeting and a full one all
answer here, before anyone reaches the media server.
"""

from flask import Blueprint, abort, current_app, jsonify, render_template, request
from flask_login import current_user

from . import icons, livekit, sessions
from .meeting_models import Attendee, Meeting
from .models import User, db
from .options import prefs_with_defaults
from .templating import static_url
from .validation import json_body, refuse, same_secret

bp = Blueprint("join", __name__)

MAX_NAME = 80


def meeting_by_code(code: str) -> Meeting:
    code = "".join(ch for ch in code if ch.isdigit())
    meeting = Meeting.query.filter_by(code=code, deleted=False).first()
    if meeting is None:
        personal = User.query.filter_by(pmi=code).first()
        if personal is not None:
            from .meetings import personal_room

            meeting = personal_room(personal)
    if meeting is None:
        abort(404, "This meeting ID is not valid.")
    return meeting


def is_owner(meeting: Meeting) -> bool:
    """The meeting's host, or one of its alternative hosts, signed in."""
    if not current_user.is_authenticated:
        return False
    return current_user.id == meeting.host_id or current_user.username.lower() in meeting.alt_host_emails()


def client_config(meeting: Meeting) -> dict:
    user = current_user if current_user.is_authenticated else None
    return {
        "code": meeting.code,
        "pretty": meeting.pretty_code,
        "topic": meeting.topic,
        "host": meeting.host.display_name,
        "needsPasscode": bool(meeting.passcode) and not is_owner(meeting),
        "owner": is_owner(meeting),
        "signedIn": bool(user),
        "name": user.display_name if user else "",
        "prefs": prefs_with_defaults(user.prefs if user else {}),
        "guestPrefs": user is None,
        "signalPort": current_app.config["LIVEKIT_SIGNAL_PORT"],
        "hostVideo": meeting.options["host_video"],
        "participantVideo": meeting.options["participant_video"],
        "muteOnEntry": meeting.options["mute_on_entry"],
        "theater": meeting.options["theater"],
        "e2eeWorker": static_url("vendor/livekit-client.e2ee.worker.mjs"),
    }


@bp.route("/j/<code>")
def page(code):
    meeting = meeting_by_code(code)
    sessions.browser_key()
    return render_template(
        "meeting.html", meeting=meeting, config=client_config(meeting), icon_names=sorted(icons.PATHS)
    )


# ———— the join call ————


def _check_entry(meeting: Meeting, data: dict, owner: bool) -> str:
    # Every meeting is end-to-end encrypted (e2ee.py): an app too old to
    # encrypt would join and see nothing, or show others its media unsealed.
    if data.get("e2ee") != 1:
        refuse("This meeting is end-to-end encrypted. Update Room to join it.", 426)
    name = " ".join(str(data.get("name") or "").split())[:MAX_NAME]
    if not name:
        refuse("Enter your name to join.")
    pwd = str(data.get("pwd") or "").strip()
    if meeting.passcode and not owner and not same_secret(pwd, meeting.passcode):
        refuse("That passcode is not right.", 403)
    if meeting.options["auth_only"] and not current_user.is_authenticated:
        refuse("Only people signed in to this server can join this meeting.", 403)
    return name


def _live_session(meeting: Meeting, owner: bool):
    live = meeting.live_session
    if live is None and (owner or meeting.options["join_before_host"]):
        live = sessions.start(meeting, by_host=owner)
    return live


def _attendee(live, name: str, owner: bool) -> Attendee:
    key = sessions.browser_key()
    user = current_user if current_user.is_authenticated else None
    att = sessions.find_attendee(live, key, user.id if user else None)
    if att is not None and att.status in ("removed",):
        refuse("The host removed you from this meeting.", 403)
    if att is None:
        att = sessions.new_attendee(live, key, user, name, "host" if owner else "attendee")
    elif owner:
        att.role = "host"
    att.name = name
    return att


def _gate(live, att: Attendee) -> str:
    """admitted, or waiting. Refuses a locked or full meeting. Someone back
    after a dropped connection skips the lock and the waiting room."""
    returning = att.status in ("admitted", "in") or (att.status == "left" and att.seconds > 0)
    if att.is_host or returning:
        return "admitted"
    state = live.state
    if state.get("locked"):
        refuse("The host has locked this meeting. No one else can join.", 403)
    if live.present().count() >= int(state.get("max_participants", 50)):
        refuse("This meeting is full.", 403)
    return "waiting" if state.get("waiting_room") else "admitted"


@bp.post("/api/m/<code>/join")
def join(code):
    meeting = meeting_by_code(code)
    owner = is_owner(meeting)
    name = _check_entry(meeting, json_body(), owner)
    live = _live_session(meeting, owner)
    if live is None:
        return jsonify(state="wait_host", topic=meeting.topic)
    att = _attendee(live, name, owner)
    if _gate(live, att) == "admitted":
        sessions.admit(att)
    else:
        att.status = "waiting"
    stood_in = _take_back_host(live, att) if owner else []
    db.session.commit()
    if stood_in:
        sessions.publish(live)
    return jsonify(_answer(live, att))


def _take_back_host(live, owner: Attendee) -> list[Attendee]:
    """The owner is back: whoever stood in as host while they were away
    carries on as a co-host, so there is one host again."""
    others = live.attendees.filter(Attendee.role == "host", Attendee.identity != owner.identity).all()
    for other in others:
        other.role = "cohost"
        sessions.update_rights(other)
    return others


def _answer(live, att: Attendee) -> dict:
    if att.status == "waiting":
        sessions.tell_hosts(live, {"type": "waiting"})
        return {
            "state": "waiting",
            "message": live.state.get("waiting_message", ""),
            "topic": live.meeting.topic,
        }
    try:
        sessions.open_room(live, att.room or live.room)
    except livekit.LiveKitError as err:
        refuse(f"{err} Try again in a moment.", 503)
    return {"state": "in", **sessions.token(att)}


def user_id() -> int | None:
    return current_user.id if current_user.is_authenticated else None


def current(code: str, statuses=("admitted", "in")) -> Attendee:
    """The attendee this browser is in the meeting's live session."""
    meeting = meeting_by_code(code)
    live = meeting.live_session
    if live is None:
        refuse("This meeting has ended.", 410)
    att = sessions.find_attendee(live, sessions.browser_key(), user_id())
    if att is None or att.status not in statuses:
        refuse("You are not in this meeting.", 403)
    return att


@bp.get("/api/m/<code>/lobby")
def lobby(code):
    """What a waiting browser asks every few seconds: still waiting, let in,
    turned away, or the meeting ended."""
    meeting = meeting_by_code(code)
    live = meeting.live_session
    if live is None:
        return jsonify(state="ended")
    att = sessions.find_attendee(live, sessions.browser_key(), user_id())
    if att is None or att.status in ("denied", "removed", "left"):
        return jsonify(state="denied")
    if att.status == "waiting":
        return jsonify(state="waiting", message=live.state.get("waiting_message", ""))
    return jsonify(_answer(live, att))


@bp.get("/api/m/<code>/token")
def fresh_token(code):
    """A new token for the room this person belongs in now: after a move to
    or from a breakout room, or a dropped connection."""
    att = current(code)
    return jsonify(_answer(att.session, att))


@bp.post("/api/m/<code>/presence")
def presence(code):
    """The browser saying it connected, or is leaving (sent as a beacon)."""
    att = current(code, ("admitted", "in", "left"))
    if request.values.get("here", str(json_body().get("here", "1"))) not in ("0", "False", "false"):
        sessions.mark_in(att)
    else:
        sessions.mark_out(att)
    db.session.commit()
    return jsonify(ok=True)
