"""Meetings as a host keeps them: scheduling, editing, deleting with Undo,
an instant meeting, one with no set time, the personal room, and the invitation in its forms
(the link, the text to paste, a calendar file)."""

from datetime import datetime, timedelta
from zoneinfo import ZoneInfo, ZoneInfoNotFoundError

from flask import Blueprint, abort, jsonify, redirect, request, url_for
from flask_login import current_user, login_required

from .meeting_models import Meeting, new_code, new_passcode
from .models import db, utcnow
from .options import THEATER, saved_options
from .validation import json_body, refuse

bp = Blueprint("meetings", __name__)

RECURRENCE = ("none", "daily", "weekly", "monthly")
STEP = {"daily": timedelta(days=1), "weekly": timedelta(weeks=1)}


def zone(name: str) -> ZoneInfo:
    try:
        return ZoneInfo(name or "UTC")
    except (ZoneInfoNotFoundError, ValueError):
        return ZoneInfo("UTC")


def personal_room(user) -> Meeting:
    """The account's personal meeting room, made the first time it's needed."""
    meeting = Meeting.query.filter_by(host_id=user.id, kind="personal").first()
    if meeting is None:
        if not user.pmi:
            user.pmi = new_code()
        meeting = Meeting(
            code=user.pmi,
            host_id=user.id,
            topic=f"{user.display_name}'s Personal Meeting Room",
            kind="personal",
            passcode=new_passcode(),
            timezone=user.timezone,
        )
        meeting.options = user.meeting_defaults
        db.session.add(meeting)
        db.session.commit()
    return meeting


def own(meeting_id: int) -> Meeting:
    """The signed-in host's meeting, or an alternative host's; 404 otherwise."""
    meeting = db.session.get(Meeting, meeting_id)
    if meeting is None or meeting.deleted:
        abort(404)
    allowed = meeting.host_id == current_user.id or current_user.username.lower() in meeting.alt_host_emails()
    if not allowed and not current_user.is_admin:
        abort(404)
    return meeting


def kind_name(meeting: Meeting) -> str:
    """What people call it: a Theater, for watching something together, or a Meeting."""
    return "Theater" if meeting.options.get("theater") else "Meeting"


def join_url(meeting: Meeting, with_passcode: bool = True) -> str:
    args = {"pwd": meeting.passcode} if with_passcode and meeting.passcode else {}
    return url_for("join.page", code=meeting.code, _external=True, **args)


def next_start(meeting: Meeting, now: datetime | None = None) -> datetime | None:
    """The next time a recurring meeting starts (UTC), or its one start."""
    if meeting.start_at is None or meeting.recurrence == "none":
        return meeting.start_at
    now = now or utcnow()
    start = meeting.start_at
    ends = timedelta(minutes=meeting.duration)
    month = 0
    while start + ends < now:
        if meeting.recurrence == "monthly":
            month += 1
            start = _add_months(meeting.start_at, month)
        else:
            start += STEP[meeting.recurrence]
    return start


def ahead(meetings, days: int | None = None) -> list[tuple[Meeting, datetime]]:
    """The scheduled ones still to come (or running now) with their next
    start, soonest first; with days, only those starting within that many."""
    now = utcnow()
    horizon = now + timedelta(days=days) if days else None
    found = []
    for meeting in meetings:
        start = next_start(meeting, now)
        if meeting.kind != "scheduled" or start is None:
            continue
        if start + timedelta(minutes=meeting.duration) < now or horizon and start > horizon:
            continue
        found.append((meeting, start))
    return sorted(found, key=lambda pair: pair[1])


def on_sign_in(limit: int = 6) -> list[tuple[Meeting, datetime]]:
    """The meetings their hosts chose to show on the sign-in page, next 14 days."""
    query = Meeting.query.filter(
        Meeting.deleted.is_(False), Meeting.kind == "scheduled", Meeting.options_json.contains("on_sign_in")
    )
    return ahead([m for m in query if m.options.get("on_sign_in")], days=14)[:limit]


def _add_months(when: datetime, months: int) -> datetime:
    month = when.month - 1 + months
    year, month = when.year + month // 12, month % 12 + 1
    for day in (when.day, 30, 29, 28):
        try:
            return when.replace(year=year, month=month, day=day)
        except ValueError:
            continue
    return when  # pragma: no cover  (day 28 exists in every month)


def as_json(meeting: Meeting) -> dict:
    start = next_start(meeting)
    return {
        "id": meeting.id,
        "code": meeting.code,
        "pretty": meeting.pretty_code,
        "topic": meeting.topic,
        "agenda": meeting.agenda,
        "kind": meeting.kind,
        "start": start.isoformat() + "Z" if start else None,
        "duration": meeting.duration,
        "timezone": meeting.timezone,
        "recurrence": meeting.recurrence,
        "passcode": meeting.passcode,
        "altHosts": meeting.alt_hosts,
        "options": meeting.options,
        "url": join_url(meeting),
        "live": meeting.live_session is not None,
        "theater": bool(meeting.options.get("theater")),
    }


# ———— reading the form ————


def _start(data: dict, tz: ZoneInfo) -> datetime | None:
    raw = str(data.get("start") or "").strip()
    if not raw:
        return None
    try:
        local = datetime.fromisoformat(raw)
    except ValueError:
        refuse("Enter the start as a date and time.")
    if local.tzinfo is None:
        local = local.replace(tzinfo=tz)
    return local.astimezone(ZoneInfo("UTC")).replace(tzinfo=None)


def _kind(meeting: Meeting, data: dict) -> dict:
    """Scheduled, or always available with no set time, as the form's "No set
    time" chose. Only a scheduled meeting keeps a start and repeats; what is
    left of the form to read is returned."""
    if "anytime" in data and meeting.kind in ("scheduled", "anytime"):
        meeting.kind = "anytime" if data["anytime"] else "scheduled"
    if meeting.kind == "scheduled":
        return data
    meeting.start_at, meeting.recurrence = None, "none"
    return {key: value for key, value in data.items() if key not in ("start", "recurrence")}


def _has_start(meeting: Meeting) -> None:
    if meeting.kind == "scheduled" and meeting.start_at is None:
        refuse("Choose when the meeting starts.")


def _fields(meeting: Meeting, data: dict) -> None:
    if isinstance(data.get("options"), dict):
        meeting.options = {**meeting.options, **saved_options(data["options"])}
    if "topic" in data:
        topic = " ".join(str(data["topic"] or "").split())[:200]
        meeting.topic = topic or f"{current_user.display_name}'s {kind_name(meeting)}"
    if "agenda" in data:
        meeting.agenda = str(data["agenda"] or "")[:5000]
    if "timezone" in data:
        meeting.timezone = zone(str(data["timezone"])).key
    if "start" in data:
        meeting.start_at = _start(data, zone(meeting.timezone))
    if "duration" in data:
        try:
            meeting.duration = max(5, min(int(data["duration"]), 24 * 60))
        except (TypeError, ValueError):
            refuse("The duration must be a number of minutes.")
    if data.get("recurrence") in RECURRENCE:
        meeting.recurrence = data["recurrence"]
    _security(meeting, data)


def _security(meeting: Meeting, data: dict) -> None:
    if "passcode" in data:
        code = str(data["passcode"] or "").strip()
        if len(code) > 10 or (code and not code.isalnum()):
            refuse("Passcodes are up to 10 letters and digits.")
        meeting.passcode = code
    if "altHosts" in data:
        emails = [e.strip().lower() for e in str(data["altHosts"] or "").split(",") if e.strip()]
        meeting.alt_hosts = ",".join(emails)[:2000]


# ———— routes ————


@bp.post("/meetings")
@login_required
def create():
    data = json_body()
    meeting = Meeting(
        code=new_code(),
        host_id=current_user.id,
        topic="",
        kind="instant" if data.get("instant") else "scheduled",
        passcode=new_passcode(),
        timezone=current_user.timezone,
    )
    meeting.options = current_user.meeting_defaults
    if data.get("theater"):
        meeting.options = {**meeting.options, **THEATER}
    _fields(meeting, _kind(meeting, {"topic": "", **data}))
    _has_start(meeting)
    db.session.add(meeting)
    db.session.commit()
    return jsonify(ok=True, meeting=as_json(meeting))


@bp.get("/meetings/<int:meeting_id>.json")
@login_required
def detail(meeting_id):
    return jsonify(ok=True, meeting=as_json(own(meeting_id)))


@bp.post("/meetings/<int:meeting_id>")
@login_required
def update(meeting_id):
    meeting = own(meeting_id)
    _fields(meeting, _kind(meeting, json_body()))
    _has_start(meeting)
    db.session.commit()
    return jsonify(ok=True, meeting=as_json(meeting))


@bp.post("/meetings/<int:meeting_id>/delete")
@login_required
def delete(meeting_id):
    meeting = own(meeting_id)
    if meeting.kind == "personal":
        refuse("The personal room can't be deleted.")
    meeting.deleted = True
    db.session.commit()
    return jsonify(ok=True)


@bp.post("/meetings/<int:meeting_id>/restore")
@login_required
def restore(meeting_id):
    """Undo for a delete."""
    meeting = db.session.get(Meeting, meeting_id)
    if meeting is None or meeting.host_id != current_user.id:
        abort(404)
    meeting.deleted = False
    db.session.commit()
    return jsonify(ok=True)


@bp.post("/meetings/personal")
@login_required
def personal():
    return jsonify(ok=True, meeting=as_json(personal_room(current_user)))


@bp.get("/join")
def join_by_id():
    """The Join form: a meeting ID, or a whole link pasted in."""
    raw = request.args.get("code", "")
    digits = "".join(ch for ch in raw.split("/j/")[-1].split("?")[0] if ch.isdigit())
    if not digits:
        return redirect(url_for("main.index"))
    pwd = request.args.get("pwd") or (raw.split("pwd=")[1].split("&")[0] if "pwd=" in raw else "")
    return redirect(url_for("join.page", code=digits, **({"pwd": pwd} if pwd else {})))
