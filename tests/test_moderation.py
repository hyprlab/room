"""The host's controls over the meeting as a whole: settings, spotlight,
muting, asking, and ending it."""

import json

from room.meeting_models import MeetingSession

from .test_control import rights
from .test_join import attendee


def state(app) -> dict:
    with app.app_context():
        return MeetingSession.query.order_by(MeetingSession.id.desc()).first().state


def published(lk) -> dict:
    return json.loads(lk.bodies("UpdateRoomMetadata")[-1]["metadata"])


def test_settings_change_the_state_and_reach_every_browser(app, host, lk):
    assert host.do("setting", values={"locked": True, "chat": "public", "junk": 1}).status_code == 200
    assert state(app)["locked"] is True and state(app)["chat"] == "public" and "junk" not in state(app)
    meta = published(lk)
    assert meta["state"]["locked"] is True and meta["roles"] == {host.identity: "host"}
    assert meta["topic"] == "Standup" and meta["host"] == "Ada"


def test_a_setting_must_be_one(host):
    assert host.do("setting", values={"junk": 1}).get_json() == {"error": "Nothing to change."}
    assert host.do("setting", values={"chat": "shout"}).status_code == 400


def test_turning_off_unmuting_holds_participants_to_it(app, host, guest, lk):
    bo = guest("Bo")
    host.do("setting", values={"allow_unmute": False, "allow_video": False, "share": "host"})
    assert rights(lk, bo.identity)["permission"]["can_publish_sources"] == []
    # A host keeps everything.
    assert host.identity not in [b["identity"] for b in lk.bodies("UpdateParticipant")]


def test_suspending_everything(app, host, guest, lk):
    bo = guest("Bo")
    host.do("setting", values={"suspended": True})
    assert rights(lk, bo.identity)["permission"] == {
        "can_subscribe": True,
        "can_publish": False,
        "can_publish_data": True,
        "can_publish_sources": [],
    }
    assert lk.sent("suspended")


def test_spotlight(app, host, guest):
    people = [guest(f"P{n}") for n in range(10)]
    host.do("spotlight", target=people[0].identity)
    assert state(app)["spotlight"] == [people[0].identity]
    for person in people[1:]:
        host.do("spotlight", target=person.identity, mode="add")
    host.do("spotlight", target=people[9].identity, mode="add")  # already there
    assert state(app)["spotlight"] == [p.identity for p in people[1:]]
    host.do("spotlight", target=people[1].identity, mode="clear")
    assert people[1].identity not in state(app)["spotlight"]
    host.do("spotlight", mode="clear")
    assert state(app)["spotlight"] == []


def test_ending_the_meeting_for_everyone(app, host, guest, lk):
    bo = guest("Bo")
    host.do("end")
    with app.app_context():
        assert MeetingSession.query.one().ended_at is not None
    assert attendee(app, bo.identity).status == "left"
    assert lk.sent("ended") and lk.bodies("DeleteRoom")[0]["room"] == host.last["room"]


def test_asking_one_person_to_unmute_gives_them_the_right(app, host, guest, lk):
    bo = guest("Bo")
    host.do("setting", values={"allow_unmute": False})
    host.do("ask", target=bo.identity, what="unmute")
    assert attendee(app, bo.identity).can_unmute is True
    assert "MICROPHONE" in rights(lk, bo.identity)["permission"]["can_publish_sources"]
    payload, to, _ = lk.sent("ask")[-1]
    assert payload == {"type": "ask", "what": "unmute", "from": "Ada"} and to == [bo.identity]


def test_asking_everyone_to_start_video(app, host, guest, lk):
    bo, cy = guest("Bo"), guest("Cy")
    host.do("ask", what="video")
    assert {tuple(to) for _, to, _ in lk.sent("ask")} == {(bo.identity,), (cy.identity,)}
    assert host.do("ask", what="dance").status_code == 400


def tracks(identity, *sources, muted=False):
    return {
        "identity": identity,
        "tracks": [{"sid": f"TR_{s}", "source": s, "muted": muted} for s in sources],
    }


def test_muting_one_person(app, host, guest, lk):
    bo = guest("Bo")
    room = host.last["room"]
    lk.rooms[room] = [tracks(bo.identity, "MICROPHONE", "CAMERA"), tracks("someone", "MICROPHONE")]
    host.do("mute", target=bo.identity)
    assert lk.bodies("MutePublishedTrack") == [
        {"room": room, "identity": bo.identity, "track_sid": "TR_MICROPHONE", "muted": True}
    ]
    host.do("mute", target=bo.identity, what="video")
    assert lk.bodies("MutePublishedTrack")[-1]["track_sid"] == "TR_CAMERA"
    assert lk.sent("muted")[-1][0]["what"] == "camera"


def test_muting_everyone_but_the_hosts(app, host, guest, lk):
    bo, cy = guest("Bo"), guest("Cy")
    room = host.last["room"]
    lk.rooms[room] = [
        tracks(host.identity, "MICROPHONE"),
        tracks(bo.identity, "MICROPHONE"),
        tracks(cy.identity, "MICROPHONE", muted=True),
    ]
    host.do("mute_all", allow_unmute=False)
    assert [b["identity"] for b in lk.bodies("MutePublishedTrack")] == [bo.identity]
    assert state(app)["allow_unmute"] is False
    assert "MICROPHONE" not in rights(lk, bo.identity)["permission"]["can_publish_sources"]
    assert lk.sent("muted_all")
    lk.clear()
    host.do("mute_all")
    assert not lk.bodies("UpdateParticipant")
