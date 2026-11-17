"""The link to LiveKit: tokens, the room API, webhooks and its config file."""

import base64
import hashlib
import json
import time

import pytest
import requests

from mass import livekit

REAL_CALL = livekit.call  # taken before the fake replaces it for each test


def test_tokens_sign_and_verify():
    token = livekit.sign({"sub": "x", "exp": time.time() + 60}, "s3cret")
    assert livekit.verify(token, "s3cret")["sub"] == "x"
    assert livekit.verify(token, "other") is None
    assert livekit.verify(livekit.sign({"exp": time.time() - 1}, "s3cret"), "s3cret") is None
    assert livekit.verify("not.a.token!", "s3cret") is None
    assert livekit.verify("onlyonepart", "s3cret") is None
    head, _, mac = token.split(".")
    assert livekit.verify(f"{head}.{base64.urlsafe_b64encode(b'[').decode()}.{mac}", "s3cret") is None


def test_an_access_token_carries_the_grants(app):
    with app.app_context():
        token = livekit.access_token("room1", "id1", "Ada", [], {"role": "attendee"})
        claims = livekit.verify(token, app.config["LIVEKIT_API_SECRET"])
    assert claims["iss"] == "mass" and claims["name"] == "Ada"
    video = claims["video"]
    assert (video["room"], video["roomJoin"], video["canPublish"], video["canPublishSources"]) == (
        "room1",
        True,
        False,
        [],
    )
    assert video["canUpdateOwnMetadata"] is False and claims["attributes"] == {"role": "attendee"}


class Answer:
    def __init__(self, status=200, body=b'{"a": 1}'):
        self.status_code, self.content, self.text = status, body, body.decode()

    def json(self):
        return json.loads(self.content)


def test_a_call_is_signed_and_posted(app, monkeypatch):
    seen = {}

    def post(url, json, headers, timeout):
        seen.update(url=url, body=json, auth=headers["Authorization"])
        return Answer()

    monkeypatch.setattr(requests, "post", post)
    with app.app_context():
        assert REAL_CALL("ListRooms", {"x": 1}, "room1") == {"a": 1}
        claims = livekit.verify(seen["auth"].removeprefix("Bearer "), app.config["LIVEKIT_API_SECRET"])
    assert seen["url"] == "http://127.0.0.1:7880/twirp/livekit.RoomService/ListRooms"
    assert claims["video"] == {"roomAdmin": True, "roomCreate": True, "roomList": True, "room": "room1"}


@pytest.mark.parametrize("answer", [Answer(404, b"no room"), requests.ConnectionError("down")])
def test_a_failed_call_raises_and_quietly_does_not(app, monkeypatch, answer):
    def post(*a, **k):
        if isinstance(answer, Exception):
            raise answer
        return answer

    monkeypatch.setattr(requests, "post", post)
    monkeypatch.setattr(livekit, "call", REAL_CALL)
    with app.app_context():
        with pytest.raises(livekit.LiveKitError):
            REAL_CALL("DeleteRoom", {})
        assert livekit.quietly("DeleteRoom", {}) == {}


def test_an_empty_answer_is_an_empty_object(app, monkeypatch):
    monkeypatch.setattr(requests, "post", lambda *a, **k: Answer(200, b""))
    with app.app_context():
        assert REAL_CALL("DeleteRoom", {}) == {}


def test_participant_updates(app, lk):
    with app.app_context():
        livekit.update_participant("r", "i")
        livekit.update_participant("r", "i", name="N", attributes={"a": "1"}, sources=["camera"])
        livekit.mute_track("r", "i", "TR")
        livekit.send("r", "mass", {"type": "x"})
    first, second = lk.bodies("UpdateParticipant")
    assert first == {"room": "r", "identity": "i"}
    assert second["permission"]["can_publish_sources"] == ["CAMERA"] and second["name"] == "N"
    assert lk.bodies("MutePublishedTrack") == [
        {"room": "r", "identity": "i", "track_sid": "TR", "muted": True}
    ]
    assert "destination_identities" not in lk.bodies("SendData")[0]


def signed(app, body: bytes, **claims) -> str:
    digest = base64.b64encode(hashlib.sha256(body).digest()).decode()
    payload = {"iss": "mass", "exp": time.time() + 60, "sha256": digest, **claims}
    return "Bearer " + livekit.sign(payload, app.config["LIVEKIT_API_SECRET"])


def test_webhook_events_are_checked(app):
    body = b'{"event": "room_started"}'
    with app.app_context():
        assert livekit.webhook_event(body, signed(app, body)) == {"event": "room_started"}
        assert livekit.webhook_event(body + b" ", signed(app, body)) is None
        assert livekit.webhook_event(body, signed(app, body, iss="someone")) is None
        assert livekit.webhook_event(body, "Bearer nope") is None
        assert livekit.webhook_event(b"not json", signed(app, b"not json")) is None


def test_the_server_config(app):
    path = app.config["DATA_DIR"] / "livekit.yaml"
    conf = json.loads(path.read_text())
    assert conf["keys"] == {"mass": app.config["LIVEKIT_API_SECRET"]}
    assert conf["rtc"] == {"tcp_port": 7881, "udp_port": 7882, "use_external_ip": False}
    assert conf["webhook"]["urls"] == [app.config["LIVEKIT_WEBHOOK_URL"]]
    cfg = {**app.config, "MASS_HOST_IP": "10.0.0.5", "MASS_PUBLIC": True}
    rtc = json.loads(livekit.server_config(cfg))["rtc"]
    assert rtc["node_ip"] == "10.0.0.5" and rtc["use_external_ip"] is True
    stamp = path.stat().st_mtime_ns
    livekit.write_server_config(app)  # unchanged: not rewritten
    assert path.stat().st_mtime_ns == stamp
