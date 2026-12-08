"""End-to-end encryption's two server routes: the server only passes keys
along, sealed so it can't open them.

Every meeting is end-to-end encrypted. Each app or browser in a meeting
makes a key pair and its own media key, and seals that media key for each
other person with a key only the two of them can work out from their key
pairs (ECDH). The server publishes each person's public key as a LiveKit
attribute ("e2ee") and relays the sealed keys, so it never holds a key that
opens the media, the chat or the meeting's data. The clients do the rest
(m-e2ee.js, room-core's e2ee.rs); docs/SECURITY.md has the design.
"""

import re

from flask import Blueprint, jsonify

from . import livekit, sessions
from .join import current
from .meeting_models import Attendee
from .validation import json_body, refuse

bp = Blueprint("e2ee", __name__)

#: An uncompressed P-256 public key or a sealed key, in unpadded base64url.
B64 = re.compile(r"^[A-Za-z0-9_-]{16,200}$")
#: The most people one request seals keys for: a rotation sends to everyone.
MAX_KEYS = 1000
#: LiveKit's key ring: indexes 0 to 15.
KEY_RING = 16


@bp.post("/api/m/<code>/e2ee")
def publish(code):
    """Shows my public key to everyone in my room."""
    me = current(code, ("in",))
    pub = str(json_body().get("pub") or "")
    if not B64.match(pub):
        refuse("That isn't a public key.")
    livekit.update_participant(me.room or me.session.room, me.identity, attributes={"e2ee": pub})
    return jsonify(ok=True)


def _sealed(item, people: set[str]) -> tuple[str, str]:
    if not isinstance(item, dict):
        refuse("That isn't a sealed key.")
    to, key = str(item.get("to") or ""), str(item.get("key") or "")
    if to not in people or not B64.match(key):
        refuse("That isn't a sealed key for someone here.")
    return to, key


@bp.post("/api/m/<code>/e2ee/keys")
def hand_out(code):
    """Passes my media key, sealed for each person, to each of them."""
    me = current(code, ("in",))
    data = json_body()
    index, keys, pub = data.get("n"), data.get("keys"), str(data.get("pub") or "")
    if not isinstance(index, int) or not 0 <= index < KEY_RING or not B64.match(pub):
        refuse("That isn't a key index.")
    if not isinstance(keys, list) or not 0 < len(keys) <= MAX_KEYS:
        refuse("No sealed keys to pass on.")
    live = me.session
    people = {a.identity for a in live.attendees.filter(Attendee.status == "in")} - {me.identity}
    for item in keys:
        to, key = _sealed(item, people)
        message = {"type": "e2ee-key", "from": me.identity, "pub": pub, "n": index, "key": key}
        sessions.send(live, message, [to])
    return jsonify(ok=True)
