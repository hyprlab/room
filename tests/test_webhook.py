"""LiveKit's webhooks: attendance when browsers can't report it, the host
handed over when the last one drops, and a room closing ends the session."""

import json

from room.meeting_models import MeetingSession

from .test_join import attendee
from .test_livekit import signed


def hook(app, event: dict):
    body = json.dumps(event).encode()
    return app.test_client().post(
        "/api/livekit/webhook",
        data=body,
        headers={"Authorization": signed(app, body), "Content-Type": "application/webhook+json"},
    )


def test_a_bad_signature_is_refused(app, admin):
    resp = app.test_client().post("/api/livekit/webhook", data=b"{}", headers={"Authorization": "x"})
    assert resp.status_code == 401


def test_joining_and_leaving(app, host, guest):
    bo = guest("Bo")
    room = {"name": host.last["room"]}
    assert (
        hook(
            app, {"event": "participant_left", "room": room, "participant": {"identity": bo.identity}}
        ).status_code
        == 200
    )
    assert attendee(app, bo.identity).status == "left"
    hook(app, {"event": "participant_joined", "room": room, "participant": {"identity": bo.identity}})
    assert attendee(app, bo.identity).status == "in"
    # Leaving some other room (a move to a breakout room) doesn't count.
    hook(
        app,
        {
            "event": "participant_left",
            "room": {"name": "elsewhere"},
            "participant": {"identity": bo.identity},
        },
    )
    assert attendee(app, bo.identity).status == "in"
    # Unknown people and events are ignored.
    assert hook(app, {"event": "participant_left", "participant": {"identity": "ghost"}}).status_code == 200
    assert hook(app, {"event": "track_published"}).status_code == 200


def test_the_host_dropping_hands_over(app, host, guest, lk):
    bo = guest("Bo")
    hook(
        app,
        {
            "event": "participant_left",
            "room": {"name": host.last["room"]},
            "participant": {"identity": host.identity},
        },
    )
    assert attendee(app, bo.identity).role == "host"
    assert lk.bodies("UpdateRoomMetadata")


def test_a_closed_room_ends_the_session(app, host):
    hook(app, {"event": "room_finished", "room": {"name": host.last["room"]}})
    with app.app_context():
        assert MeetingSession.query.one().ended_at is not None
    hook(app, {"event": "room_finished", "room": {"name": host.last["room"]}})  # already ended
