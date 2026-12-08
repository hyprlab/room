"""Recordings: made and kept on the recording person's own computer.

Every meeting is end-to-end encrypted (e2ee.py), so a recording never comes
to the server: the recording person's browser draws the layout to a canvas
with everyone's audio mixed in and writes it to a file on their computer
(m-recorder.js). The server only tells everyone that someone is recording.
Recordings uploaded by versions before encryption are still listed, played
and deleted here until their owners delete them. Captions stay on each
computer too: there is no transcript on the server.
"""

from pathlib import Path

from flask import Blueprint, abort, current_app, jsonify, request, send_file
from flask_login import current_user, login_required

from . import sessions
from .join import current
from .meeting_models import Meeting, Recording
from .models import db
from .validation import json_body, refuse

bp = Blueprint("recordings", __name__)


def folder() -> Path:
    path = Path(current_app.config["DATA_DIR"]) / "recordings"
    path.mkdir(parents=True, exist_ok=True)
    return path


def file_of(rec: Recording) -> Path:
    return folder() / f"{rec.token}.{'mp4' if rec.mime == 'video/mp4' else 'webm'}"


def _may_record(me) -> None:
    state = me.session.state
    if not (me.is_host or me.can_record or state.get("record") == "all"):
        refuse("Ask the host for permission to record.", 403)


def _set_recording(me, on: bool) -> None:
    live = me.session
    recording = dict(live.state.get("recording") or {})
    if on:
        recording[me.identity] = me.name
    else:
        recording.pop(me.identity, None)
    sessions.change_state(live, recording=recording)
    sessions.publish(live)


@bp.post("/api/m/<code>/recording")
def recording(code):
    """I started (on) or stopped recording on my computer: everyone sees it."""
    me = current(code, ("admitted", "in", "left"))
    on = json_body().get("on") is True
    if on:
        _may_record(me)
    _set_recording(me, on)
    db.session.commit()
    return jsonify(ok=True)


# ———— afterwards ————


def _viewable(token: str) -> Recording:
    rec = Recording.query.filter_by(token=token).first()
    if rec is None:
        abort(404)
    meeting = rec.meeting
    if meeting.host_id != current_user.id and not current_user.is_admin:
        abort(404)
    return rec


@bp.get("/recordings/<token>.<ext>")
@login_required
def play(token, ext):
    rec = _viewable(token)
    path = file_of(rec)
    if not path.exists():
        abort(404)
    name = f"{rec.meeting.topic[:60]} {rec.created_at:%Y-%m-%d %H%M}.{path.suffix[1:]}"
    download = request.args.get("download") == "1"
    return send_file(path, mimetype=rec.mime, as_attachment=download, download_name=name, conditional=True)


@bp.post("/recordings/<token>/delete")
@login_required
def delete(token):
    rec = _viewable(token)
    file_of(rec).unlink(missing_ok=True)
    db.session.delete(rec)
    db.session.commit()
    return jsonify(ok=True)


def recordings_for(user) -> list[Recording]:
    query = Recording.query.join(Meeting).order_by(Recording.created_at.desc())
    if not user.is_admin:
        query = query.filter(Meeting.host_id == user.id)
    return query.limit(500).all()
