"""The invitation: the text a host pastes into an email or a chat, and the
calendar file (.ics) that adds the meeting to a calendar."""

from datetime import timedelta

from flask import Blueprint, Response, current_app
from flask_login import login_required

from .meeting_models import Meeting
from .meetings import join_url, next_start, own, zone
from .models import utcnow

bp = Blueprint("invite", __name__)

RRULE = {"daily": "FREQ=DAILY", "weekly": "FREQ=WEEKLY", "monthly": "FREQ=MONTHLY"}


def invitation(meeting: Meeting, host_name: str) -> str:
    app_name = current_app.config["APP_NAME"]
    lines = [f"{host_name} is inviting you to a {app_name} meeting.", "", f"Topic: {meeting.topic}"]
    start = next_start(meeting)
    if start:
        local = start.replace(tzinfo=zone("UTC")).astimezone(zone(meeting.timezone))
        lines.append(f"Time: {local:%b %-d, %Y %-I:%M %p} {meeting.timezone}")
        if meeting.recurrence != "none":
            lines.append(f"Repeats: {meeting.recurrence}")
    lines += ["", "Join from a browser, no account or app needed:", join_url(meeting), ""]
    lines.append(f"Meeting ID: {meeting.pretty_code}")
    if meeting.passcode:
        lines.append(f"Passcode: {meeting.passcode}")
    return "\n".join(lines) + "\n"


def _ics_text(value: str) -> str:
    return value.replace("\\", "\\\\").replace(";", r"\;").replace(",", "\\,").replace("\n", "\\n")


def _stamp(when) -> str:
    return when.strftime("%Y%m%dT%H%M%SZ")


def ics(meeting: Meeting, host_name: str) -> str:
    start = meeting.start_at or utcnow()
    end = start + timedelta(minutes=meeting.duration)
    body = invitation(meeting, host_name)
    lines = [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        f"PRODID:-//{current_app.config['APP_NAME']}//Meetings//EN",
        "METHOD:PUBLISH",
        "BEGIN:VEVENT",
        f"UID:room-{meeting.code}@{current_app.config['APP_NAME'].lower()}",
        f"DTSTAMP:{_stamp(utcnow())}",
        f"DTSTART:{_stamp(start)}",
        f"DTEND:{_stamp(end)}",
        f"SUMMARY:{_ics_text(meeting.topic)}",
        f"DESCRIPTION:{_ics_text(body)}",
        f"URL:{join_url(meeting)}",
        f"LOCATION:{_ics_text(join_url(meeting))}",
    ]
    if meeting.recurrence in RRULE:
        lines.append(f"RRULE:{RRULE[meeting.recurrence]}")
    lines += ["END:VEVENT", "END:VCALENDAR"]
    return "\r\n".join(lines) + "\r\n"


@bp.get("/meetings/<int:meeting_id>/invitation")
@login_required
def invitation_text(meeting_id):
    meeting = own(meeting_id)
    return Response(invitation(meeting, meeting.host.display_name), mimetype="text/plain")


@bp.get("/meetings/<int:meeting_id>/calendar.ics")
@login_required
def calendar(meeting_id):
    meeting = own(meeting_id)
    resp = Response(ics(meeting, meeting.host.display_name), mimetype="text/calendar")
    resp.headers["Content-Disposition"] = f'attachment; filename="meeting-{meeting.code}.ics"'
    return resp
