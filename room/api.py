"""The API the Room apps use (the desktop app first; docs/API.md).

An app keeps the server's cookies as a browser does, so the meeting calls
under /api/m/ and the portal's JSON calls work for it unchanged. What it
can't get from a page, it gets here: the session's CSRF token, signing in
and out, and the portal's lists (Home, Meetings, Recordings) as JSON.
"""

from flask import Blueprint, current_app, jsonify, request
from flask_login import current_user, login_required, login_user, logout_user

from . import auth, mail, main, turnstile
from .join import client_config, meeting_by_code
from .meeting_models import MeetingSession
from .meetings import as_json, on_sign_in, personal_room
from .recordings import file_of, recordings_for
from .security import csrf_token
from .sessions import browser_key
from .setup import needs_setup
from .validation import clean_email, json_body, refuse

bp = Blueprint("api", __name__, url_prefix="/api/v1")


def me_json(user) -> dict:
    return {
        "id": user.id,
        "name": user.display_name,
        "email": user.username,
        "admin": user.is_admin,
        "avatar": f"/avatars/{user.avatar}" if user.avatar else "",
        "timezone": user.timezone,
        "temporaryPassword": user.temporary_password,
    }


def _signed_in() -> dict | None:
    return me_json(current_user) if current_user.is_authenticated else None


@bp.get("/hello")
def hello():
    """What an app asks first: that this is a Room server, its name, the
    session's CSRF token for every POST after, and who is signed in."""
    from . import __version__  # set after the modules load

    return jsonify(
        app="room",
        name=current_app.config["APP_NAME"],
        version=__version__,
        csrf=csrf_token(),
        me=_signed_in(),
        registration=auth.registration_open(),
        resets=mail.offers_resets(),
        setup=needs_setup(),
    )


@bp.get("/listed")
def listed():
    """The meetings their hosts show on the sign-in page, for an app's own
    sign-in page: no account needed, as the web page's isn't."""
    found = [
        {
            "topic": m.topic,
            "code": m.code,
            "start": start.isoformat() + "Z",
            "duration": m.duration,
            "live": m.live_session is not None,
        }
        for m, start in on_sign_in()
    ]
    return jsonify(meetings=found)


@bp.post("/sign-in")
def sign_in():
    data = json_body()
    user, problem, status = auth.attempt(
        str(data.get("email") or "").strip(), str(data.get("password") or "")
    )
    if user is None:
        refuse(problem, status)
    login_user(user, remember=True)
    return jsonify(me=me_json(user), csrf=csrf_token())


@bp.post("/sign-up")
def sign_up():
    if not auth.registration_open():
        refuse("This server isn't taking new accounts.", 403)
    if turnstile.config():
        refuse(
            "This server checks new accounts in a browser. Create yours on its website, then sign in here.",
            403,
        )
    data = json_body()
    email, password = clean_email(data.get("email")), str(data.get("password") or "")
    problem = auth.sign_up_problem(email, password, password)
    if problem:
        refuse(problem)
    user = auth.new_account(email, password, data.get("name"))
    login_user(user, remember=True)
    return jsonify(me=me_json(user), csrf=csrf_token())


@bp.post("/sign-out")
def sign_out():
    logout_user()
    return jsonify(ok=True)


# ———— the portal's lists ————


def _scheduled(pairs) -> list[dict]:
    return [{**as_json(meeting), "at": start.isoformat() + "Z"} for meeting, start in pairs]


def live_json(live: MeetingSession, present: int) -> dict:
    """A meeting in progress, as Home lists it: its passcode only for one
    this account hosts, so anyone else's still asks for it."""
    meeting = live.meeting
    mine = main.hosts(meeting)
    return {
        "id": live.id,
        "meetingId": meeting.id,
        "topic": meeting.topic,
        "code": meeting.code,
        "pretty": meeting.pretty_code,
        "passcode": (meeting.passcode or "") if mine else "",
        "host": meeting.host.display_name,
        "started": live.started_at.isoformat() + "Z",
        "present": present,
        "theater": bool(meeting.options.get("theater")),
        "mine": mine,
    }


@bp.get("/home")
@login_required
def home():
    return jsonify(
        me=me_json(current_user),
        live=[live_json(s, present) for s, present in main.in_progress()],
        upcoming=_scheduled(main.upcoming(days=7)),
        anytime=[as_json(m) for m in main.anytime()],
        personal=as_json(personal_room(current_user)),
    )


def session_json(live: MeetingSession) -> dict:
    ended = live.ended_at or live.started_at
    return {
        "id": live.id,
        "meetingId": live.meeting_id,
        "topic": live.meeting.topic,
        "pretty": live.meeting.pretty_code,
        "started": live.started_at.isoformat() + "Z",
        "seconds": int((ended - live.started_at).total_seconds()),
        "people": live.peak,
    }


@bp.get("/meetings")
@login_required
def meetings():
    tab = request.args.get("tab", "upcoming")
    if tab == "anytime":
        return jsonify(meetings=[as_json(m) for m in main.anytime()])
    if tab == "previous":
        return jsonify(sessions=[session_json(s) for s in main.previous_sessions()])
    if tab == "personal":
        return jsonify(meetings=[as_json(personal_room(current_user))], hostKey=current_user.host_key)
    return jsonify(meetings=_scheduled(main.upcoming()))


def recording_url(rec) -> str:
    """Where a kept recording plays, for an account that may watch it."""
    return f"/recordings/{rec.token}.{file_of(rec).suffix[1:] or 'webm'}"


@bp.get("/recordings")
@login_required
def recordings():
    found = []
    for rec in recordings_for(current_user):
        found.append(
            {
                "token": rec.token,
                "topic": rec.meeting.topic,
                "by": rec.by_name,
                "created": rec.created_at.isoformat() + "Z",
                "seconds": rec.seconds,
                "size": rec.size,
                "mime": rec.mime,
                "status": rec.status,
                "url": recording_url(rec),
            }
        )
    return jsonify(recordings=found)


@bp.get("/m/<code>")
def meeting(code):
    """What the meeting page is given: the meeting, the person's
    preferences, and where LiveKit listens."""
    found = meeting_by_code(code)
    browser_key()
    return jsonify(client_config(found))


# A meeting's page and report, the settings window's answer and asking for
# a new password join this blueprint.
from . import api_pages, api_settings, forgot  # noqa: E402, F401
