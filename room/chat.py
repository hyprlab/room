"""Meeting chat: to everyone, to the hosts, or privately to one person,
with files, replies, reactions and deleting your own message.

Messages go through the server rather than straight between browsers, so
the host's chat setting holds, the session keeps a record, and someone who
joins late sees what was said. Each message is saved, then handed to
LiveKit, which delivers it to exactly the people who should see it.

Every body is sealed end to end (e2ee.py) before it leaves the sender, and a
file is sealed before it is uploaded, its name and type inside the sealed
body: the server keeps and passes on what it can't read, and refuses
anything that isn't sealed.
"""

import mimetypes
import re
from pathlib import Path

from flask import Blueprint, abort, current_app, jsonify, request, send_file

from . import sessions
from .join import current
from .meeting_models import Attendee, ChatMessage, Upload
from .models import db, dumps, loads
from .validation import json_body, refuse

bp = Blueprint("chat", __name__)

#: A sealed body: e2ee1, "s" (the sender's key) or "p" (private, between
#: two people), the key's index, the nonce and the ciphertext. 4000
#: characters of text seal to about 22000.
SEALED = re.compile(r"^e2ee1\.[sp]\.\d{1,2}\.[A-Za-z0-9_-]{16}\.[A-Za-z0-9_-]{22,}$")
MAX_BODY = 24000
EMOJI_MAX = 16


def _can_send(me: Attendee, to: str) -> None:
    mode = me.session.state.get("chat", "all")
    if me.is_host or to == "hosts" and mode != "none":
        return
    if mode == "none":
        refuse("The host has turned chat off.", 403)
    if mode == "host":
        refuse("The host allows chat with the hosts only.", 403)
    if mode == "public" and to != "everyone":
        refuse("The host allows messages to everyone only.", 403)


def _visible(me: Attendee):
    """The messages this person may read."""
    query = me.session.messages.filter(ChatMessage.room == (me.room or ""))
    if me.is_host:
        return query.filter(
            (ChatMessage.to.in_(("everyone", "hosts")))
            | (ChatMessage.to == me.identity)
            | (ChatMessage.sender == me.identity)
        )
    return query.filter(
        (ChatMessage.to == "everyone") | (ChatMessage.to == me.identity) | (ChatMessage.sender == me.identity)
    )


def as_json(msg: ChatMessage) -> dict:
    return {
        "id": msg.id,
        "from": msg.sender,
        "fromName": msg.sender_name,
        "to": msg.to,
        "toName": msg.to_name,
        "body": "" if msg.deleted else msg.body,
        "deleted": msg.deleted,
        "replyTo": msg.reply_to,
        "reactions": loads(msg.reactions_json),
        "file": _file_json(msg.file) if msg.file and not msg.deleted else None,
        "at": msg.created_at.isoformat() + "Z",
    }


def _file_json(upload: Upload) -> dict:
    return {"name": upload.name, "size": upload.size, "mime": upload.mime, "url": f"/files/{upload.token}"}


def _recipients(me: Attendee, msg: ChatMessage) -> list[str] | None:
    """None for everyone in the room."""
    if msg.to == "everyone":
        return None
    if msg.to == "hosts":
        return sorted(set(sessions.hosts(me.session)) | {me.identity})
    return [msg.to, me.identity]


def deliver(me: Attendee, msg: ChatMessage, kind: str = "chat") -> None:
    room = me.room or me.session.room
    sessions.send(me.session, {"type": kind, "message": as_json(msg)}, _recipients(me, msg), room)


def _address(me: Attendee, to: str) -> tuple[str, str]:
    if to in ("everyone", "hosts"):
        return to, ""
    other = me.session.attendees.filter(Attendee.identity == to).first()
    if other is None or other.status != "in" and other.status != "admitted":
        refuse("That person is no longer in the meeting.", 404)
    return other.identity, other.name


@bp.get("/api/m/<code>/chat")
def history(code):
    me = current(code)
    rows = _visible(me).order_by(ChatMessage.id).limit(1000).all()
    return jsonify(messages=[as_json(m) for m in rows])


def _new_message(
    me: Attendee, to: str, body: str, upload: Upload | None = None, reply_to=None
) -> ChatMessage:
    _can_send(me, to)
    to, to_name = _address(me, to)
    msg = ChatMessage(
        session_id=me.session_id,
        sender=me.identity,
        sender_name=me.name,
        to=to,
        to_name=to_name,
        room=me.room or "",
        body=body,
        file=upload,
        reply_to=reply_to,
    )
    db.session.add(msg)
    db.session.commit()
    deliver(me, msg)
    return msg


@bp.post("/api/m/<code>/chat")
def send_message(code):
    me = current(code)
    data = json_body()
    body = _sealed(data.get("body"))
    reply_to = data.get("replyTo") if isinstance(data.get("replyTo"), int) else None
    msg = _new_message(me, str(data.get("to") or "everyone"), body, reply_to=reply_to)
    return jsonify(ok=True, message=as_json(msg))


def _sealed(body) -> str:
    body = str(body or "")
    if len(body) > MAX_BODY:
        refuse("Messages are limited to 4000 characters.")
    if not SEALED.match(body):
        refuse("This meeting is end-to-end encrypted. Update Room to send messages.", 426)
    return body


def _own(me: Attendee, message_id: int) -> ChatMessage:
    """A message this person may read, or 404: reacting or deleting sends
    the whole message back to them, so it must be one they could see."""
    msg = _visible(me).filter(ChatMessage.id == message_id).first()
    if msg is None:
        abort(404)
    return msg


@bp.post("/api/m/<code>/chat/<int:message_id>/delete")
def delete_message(code, message_id):
    me = current(code)
    msg = _own(me, message_id)
    if msg.sender != me.identity and not me.is_host:
        refuse("You can only delete your own messages.", 403)
    msg.deleted = True
    db.session.commit()
    deliver(me, msg, "chat_update")
    return jsonify(ok=True)


@bp.post("/api/m/<code>/chat/<int:message_id>/react")
def react(code, message_id):
    """Toggle this person's emoji on a message."""
    me = current(code)
    msg = _own(me, message_id)
    emoji = str(json_body().get("emoji") or "")[:EMOJI_MAX]
    if not emoji:
        refuse("Pick an emoji.")
    reactions = loads(msg.reactions_json)
    people = reactions.get(emoji, [])
    people = [p for p in people if p != me.identity] if me.identity in people else people + [me.identity]
    reactions = {k: v for k, v in {**reactions, emoji: people}.items() if v}
    msg.reactions_json = dumps(reactions)
    db.session.commit()
    deliver(me, msg, "chat_update")
    return jsonify(ok=True)


# ———— files ————


def upload_dir() -> Path:
    path = Path(current_app.config["DATA_DIR"]) / "uploads"
    path.mkdir(parents=True, exist_ok=True)
    return path


@bp.post("/api/m/<code>/chat/file")
def send_file_message(code):
    me = current(code)
    if not me.session.state.get("file_transfer", True) and not me.is_host:
        refuse("The host has turned off sending files.", 403)
    sent = request.files.get("file")
    if sent is None or not sent.filename:
        refuse("Choose a file to send.")
    body = _sealed(request.form.get("body"))
    # Sealed: its name and type are in the sealed body, not here.
    upload = Upload(session_id=me.session_id, name="sealed", mime="application/octet-stream")
    db.session.add(upload)
    db.session.flush()
    path = upload_dir() / upload.token
    sent.save(path)
    upload.size = path.stat().st_size
    msg = _new_message(me, request.form.get("to", "everyone"), body, upload)
    return jsonify(ok=True, message=as_json(msg))


@bp.get("/files/<token>")
def download(token):
    """A shared file, for anyone who was given its link in chat."""
    upload = Upload.query.filter_by(token=token).first_or_404()
    path = upload_dir() / upload.token
    if not path.exists():
        abort(404)
    guessed = mimetypes.guess_type(upload.name)[0]
    inline = (guessed or "").startswith("image/") and request.args.get("inline") == "1"
    return send_file(
        path, mimetype=guessed or upload.mime, as_attachment=not inline, download_name=upload.name
    )
