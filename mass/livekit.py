"""LiveKit, the media server: access tokens, its room API, its webhooks, and
the config file it starts from.

LiveKit forwards every camera, microphone and screen between browsers (a
selective forwarding unit), which is what lets one machine carry 50 cameras.
The app never touches media. It decides who may join and with what rights,
signs a token that says so, and steers rooms through LiveKit's Twirp API.
Tokens are HS256 JWTs, signed here with the standard library.
"""

import base64
import hashlib
import hmac
import json
import logging
import time
from pathlib import Path

import requests
from flask import Flask, current_app

log = logging.getLogger(__name__)

TOKEN_HOURS = 12
SOURCES = ("camera", "microphone", "screen_share", "screen_share_audio")


class LiveKitError(Exception):
    """LiveKit refused a call or could not be reached."""


# ———— JWT ————


def _b64(raw: bytes) -> str:
    return base64.urlsafe_b64encode(raw).rstrip(b"=").decode()


def _unb64(text: str) -> bytes:
    return base64.urlsafe_b64decode(text + "=" * (-len(text) % 4))


def sign(claims: dict, secret: str) -> str:
    head = _b64(json.dumps({"alg": "HS256", "typ": "JWT"}, separators=(",", ":")).encode())
    body = _b64(json.dumps(claims, separators=(",", ":")).encode())
    mac = hmac.new(secret.encode(), f"{head}.{body}".encode(), hashlib.sha256).digest()
    return f"{head}.{body}.{_b64(mac)}"


def verify(token: str, secret: str) -> dict | None:
    """The claims of a token signed with this secret and not expired, or None."""
    try:
        head, body, mac = token.split(".")
        expected = hmac.new(secret.encode(), f"{head}.{body}".encode(), hashlib.sha256).digest()
        if not hmac.compare_digest(expected, _unb64(mac)):
            return None
        claims = json.loads(_unb64(body))
    except (ValueError, TypeError):
        return None
    if claims.get("exp", 0) < time.time():
        return None
    return claims


def _keys() -> tuple[str, str]:
    cfg = current_app.config
    return cfg["LIVEKIT_API_KEY"], cfg["LIVEKIT_API_SECRET"]


def access_token(room: str, identity: str, name: str, sources, attributes: dict | None = None) -> str:
    """A browser's ticket into one room, publishing only the sources given."""
    key, secret = _keys()
    now = int(time.time())
    claims = {
        "iss": key,
        "sub": identity,
        "name": name,
        "nbf": now - 10,
        "exp": now + TOKEN_HOURS * 3600,
        "video": {
            "room": room,
            "roomJoin": True,
            "canSubscribe": True,
            "canPublish": bool(sources),
            "canPublishData": True,
            "canPublishSources": list(sources),
            "canUpdateOwnMetadata": False,
        },
        "attributes": attributes or {},
    }
    return sign(claims, secret)


def _admin_token(room: str = "") -> str:
    key, secret = _keys()
    now = int(time.time())
    grant = {"roomAdmin": True, "roomCreate": True, "roomList": True}
    if room:
        grant["room"] = room
    return sign({"iss": key, "nbf": now - 10, "exp": now + 600, "video": grant}, secret)


# ———— the room API ————


def call(method: str, body: dict, room: str = "") -> dict:
    """One RoomService call. Raises LiveKitError when it fails."""
    url = f"{current_app.config['LIVEKIT_API_URL']}/twirp/livekit.RoomService/{method}"
    try:
        resp = requests.post(
            url, json=body, headers={"Authorization": f"Bearer {_admin_token(room)}"}, timeout=8
        )
    except requests.RequestException as err:
        log.warning("LiveKit %s unreachable: %s", method, err)
        raise LiveKitError("The media server can't be reached.") from err
    if resp.status_code >= 400:
        log.warning("LiveKit %s refused (%s): %s", method, resp.status_code, resp.text[:300])
        raise LiveKitError(f"The media server refused: {resp.text[:200]}")
    return resp.json() if resp.content else {}


def quietly(method: str, body: dict, room: str = "") -> dict:
    """A call whose failure is logged, not raised: for a room that may have
    emptied, or a notice nobody is waiting on."""
    try:
        return call(method, body, room)
    except LiveKitError:
        return {}


def ensure_room(room: str, metadata: dict, max_participants: int) -> None:
    call(
        "CreateRoom",
        {
            "name": room,
            "empty_timeout": 300,
            "departure_timeout": 20,
            "max_participants": max_participants,
            "metadata": json.dumps(metadata),
        },
        room,
    )


def set_room_metadata(room: str, metadata: dict) -> None:
    quietly("UpdateRoomMetadata", {"room": room, "metadata": json.dumps(metadata)}, room)


def participants(room: str) -> list[dict]:
    return quietly("ListParticipants", {"room": room}, room).get("participants", [])


def update_participant(room: str, identity: str, **fields) -> None:
    """fields: name, attributes (dict), sources (list) for the permission."""
    body = {"room": room, "identity": identity}
    if "name" in fields:
        body["name"] = fields["name"]
    if "attributes" in fields:
        body["attributes"] = fields["attributes"]
    if "sources" in fields:
        sources = fields["sources"]
        body["permission"] = {
            "can_subscribe": True,
            "can_publish": bool(sources),
            "can_publish_data": True,
            "can_publish_sources": [s.upper() for s in sources],
        }
    quietly("UpdateParticipant", body, room)


def mute_track(room: str, identity: str, track_sid: str, muted: bool = True) -> None:
    quietly(
        "MutePublishedTrack",
        {"room": room, "identity": identity, "track_sid": track_sid, "muted": muted},
        room,
    )


def remove_participant(room: str, identity: str) -> None:
    quietly("RemoveParticipant", {"room": room, "identity": identity}, room)


def delete_room(room: str) -> None:
    quietly("DeleteRoom", {"room": room}, room)


def send(room: str, topic: str, payload: dict, to: list[str] | None = None) -> None:
    """A reliable data message to everyone in the room, or to these identities."""
    body = {
        "room": room,
        "data": base64.b64encode(json.dumps(payload).encode()).decode(),
        "kind": "RELIABLE",
        "topic": topic,
    }
    if to:
        body["destination_identities"] = list(to)
    quietly("SendData", body, room)


# ———— webhooks ————


def webhook_event(body: bytes, authorization: str) -> dict | None:
    """The event LiveKit posted, if its signature and body hash check out."""
    token = authorization.removeprefix("Bearer ").strip()
    claims = verify(token, current_app.config["LIVEKIT_API_SECRET"])
    if not claims or claims.get("iss") != current_app.config["LIVEKIT_API_KEY"]:
        return None
    digest = base64.b64encode(hashlib.sha256(body).digest()).decode()
    if not hmac.compare_digest(claims.get("sha256", ""), digest):
        return None
    try:
        return json.loads(body)
    except ValueError:
        return None


# ———— the server's config file ————


def server_config(cfg) -> str:
    """livekit.yaml, written into the data directory, which the LiveKit
    container mounts. JSON is YAML, so it is written as JSON."""
    rtc = {"tcp_port": 7881, "udp_port": 7882, "use_external_ip": bool(cfg["MASS_PUBLIC"])}
    if cfg["MASS_HOST_IP"]:
        rtc["node_ip"] = cfg["MASS_HOST_IP"]
    conf = {
        "port": 7880,
        "log_level": "info",
        "rtc": rtc,
        "keys": {cfg["LIVEKIT_API_KEY"]: cfg["LIVEKIT_API_SECRET"]},
        "webhook": {"api_key": cfg["LIVEKIT_API_KEY"], "urls": [cfg["LIVEKIT_WEBHOOK_URL"]]},
        "room": {"empty_timeout": 300, "max_participants": max(cfg["MAX_PARTICIPANTS"], 2) + 10},
        "limit": {"max_metadata_size": 64000},
    }
    return json.dumps(conf, indent=2) + "\n"


def write_server_config(app: Flask) -> None:
    path = Path(app.config["DATA_DIR"]) / "livekit.yaml"
    text = server_config(app.config)
    if not path.exists() or path.read_text() != text:
        path.write_text(text)
        path.chmod(0o644)
