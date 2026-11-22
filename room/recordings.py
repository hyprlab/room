"""Recordings and transcripts.

A recording is made in the recording person's browser (the layout drawn to
a canvas with everyone's audio mixed in) and uploaded in pieces as it goes,
so stopping, or losing the connection, never loses more than a few seconds.
Everyone in the meeting sees that it is being recorded. Captions are made in
each speaker's browser; the finished lines are kept as the transcript.
"""

from pathlib import Path

from flask import Blueprint, abort, current_app, jsonify, request, send_file
from flask_login import current_user, login_required

from . import sessions
from .join import current
from .meeting_models import Meeting, Recording, TranscriptLine
from .models import db
from .validation import json_body, refuse

bp = Blueprint("recordings", __name__)

MIME = ("video/webm", "video/mp4")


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
def begin(code):
    me = current(code)
    _may_record(me)
    mime = str(json_body().get("mime") or "video/webm").split(";")[0]
    rec = Recording(
        meeting_id=me.session.meeting_id,
        session_id=me.session_id,
        by_identity=me.identity,
        by_name=me.name,
        mime=mime if mime in MIME else "video/webm",
    )
    db.session.add(rec)
    db.session.commit()
    file_of(rec).touch()
    _set_recording(me, True)
    db.session.commit()
    return jsonify(ok=True, id=rec.token)


def _mine(me, token: str) -> Recording:
    rec = Recording.query.filter_by(token=token, by_identity=me.identity).first()
    if rec is None:
        abort(404)
    return rec


@bp.post("/api/m/<code>/recording/<token>/chunk")
def chunk(code, token):
    """One piece of the recording, appended in order."""
    me = current(code, ("admitted", "in", "left"))
    rec = _mine(me, token)
    data = request.get_data()
    with open(file_of(rec), "ab") as out:
        out.write(data)
    rec.size += len(data)
    rec.seconds = max(rec.seconds, request.args.get("t", 0, type=int))
    db.session.commit()
    return jsonify(ok=True)


@bp.post("/api/m/<code>/recording/<token>/stop")
def stop(code, token):
    me = current(code, ("admitted", "in", "left"))
    rec = _mine(me, token)
    rec.status = "done"
    _set_recording(me, False)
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


# ———— captions ————


@bp.post("/api/m/<code>/transcript")
def transcript_line(code):
    me = current(code)
    text = str(json_body().get("text") or "").strip()[:2000]
    if not text:
        refuse("Nothing to save.")
    db.session.add(TranscriptLine(session_id=me.session_id, identity=me.identity, name=me.name, text=text))
    db.session.commit()
    return jsonify(ok=True)


@bp.get("/api/m/<code>/transcript")
def transcript(code):
    me = current(code)
    lines = TranscriptLine.query.filter_by(session_id=me.session_id).order_by(TranscriptLine.id).all()
    return jsonify(
        lines=[{"name": ln.name, "text": ln.text, "at": ln.created_at.isoformat() + "Z"} for ln in lines]
    )
