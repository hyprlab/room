"""What people do in a meeting that the server decides: hands and feedback,
names, roles, removing, the waiting room, and per-person permissions."""

import pytest

from room.models import User

from .test_join import attendee, set_state


def rights(lk, identity) -> dict:
    """The last UpdateParticipant sent for someone."""
    return [b for b in lk.bodies("UpdateParticipant") if b["identity"] == identity][-1]


def test_an_unknown_action(host):
    resp = host.do("fly")
    assert resp.status_code == 400 and resp.get_json() == {
        "error": "That isn't something you can do in a meeting."
    }


@pytest.mark.parametrize("action", ["remove", "setting", "end", "mute_all", "admit", "spotlight"])
def test_host_actions_refuse_a_participant(host, guest, action):
    resp = guest("Bo").do(action, target=host.identity)
    assert resp.status_code == 403 and resp.get_json() == {"error": "Only the host can do that."}


def test_a_co_host_cannot_give_out_roles(host, guest):
    bo, cy = guest("Bo"), guest("Cy")
    host.do("role", target=bo.identity, role="cohost")
    assert bo.do("role", target=cy.identity, role="cohost").status_code == 403


def test_raising_and_lowering_a_hand(app, host, guest, lk):
    bo = guest("Bo")
    lk.clear()
    assert bo.do("hand", value=True).get_json() == {"ok": True}
    assert rights(lk, bo.identity)["attributes"]["hand"].endswith("Z")
    assert not lk.bodies("UpdateRoomMetadata")  # quiet: no state to publish
    bo.do("hand", value=False)
    assert rights(lk, bo.identity)["attributes"]["hand"] == ""


def test_lowering_hands(app, host, guest, lk):
    bo, cy = guest("Bo"), guest("Cy")
    bo.do("hand", value=True)
    cy.do("hand", value=True)
    host.do("lower_hands", target=bo.identity)
    assert attendee(app, bo.identity).hand_at is None and attendee(app, cy.identity).hand_at is not None
    host.do("lower_hands")
    assert attendee(app, cy.identity).hand_at is None


@pytest.mark.parametrize("value, status", [("yes", 200), ("away", 200), ("", 200), ("maybe", 400)])
def test_feedback(app, host, guest, value, status):
    bo = guest("Bo")
    assert bo.do("feedback", value=value).status_code == status
    if status == 200:
        assert attendee(app, bo.identity).feedback == value


def test_renaming(app, host, guest, lk):
    bo = guest("Bo")
    assert bo.do("rename", name="  Bo  B ").status_code == 200
    assert attendee(app, bo.identity).name == "Bo B"
    assert rights(lk, bo.identity)["name"] == "Bo B"
    assert bo.do("rename", name="   ").get_json() == {"error": "Names can't be empty."}
    assert bo.do("rename", target=host.identity, name="X").status_code == 403
    host.do("rename", target=bo.identity, name="Robert")
    assert attendee(app, bo.identity).name == "Robert"
    set_state(app, allow_rename=False)
    resp = bo.do("rename", name="Bob")
    assert resp.status_code == 403 and resp.get_json() == {"error": "The host has turned off renaming."}


def test_someone_who_left(host, guest):
    resp = host.do("remove", target="nobody")
    assert resp.status_code == 404 and resp.get_json() == {
        "error": "That person is no longer in the meeting."
    }


def test_the_last_host_leaving_hands_over_to_a_co_host(app, host, guest, lk):
    bo, cy = guest("Bo"), guest("Cy")
    host.do("role", target=cy.identity, role="cohost")
    host.do("role", target=cy.identity, role="attendee")
    host.do("role", target=cy.identity, role="cohost")
    # A co-host is still in, so the host leaving hands nothing over.
    host.do("leave")
    assert attendee(app, cy.identity).role == "cohost"
    cy.do("leave")
    assert attendee(app, bo.identity).role == "host"
    assert lk.sent("host")[-1][0]["identity"] == bo.identity


def test_the_last_one_out_hands_over_to_no_one(app, host):
    host.do("leave")
    assert attendee(app, host.identity).status == "left"


def test_claiming_host_with_the_host_key(app, host, guest):
    bo = guest("Bo")
    for wrong in ("nope", "", "clé"):
        assert bo.do("claim_host", key=wrong).status_code == 403
    with app.app_context():
        key = User.query.first().host_key
    assert bo.do("claim_host", key=key).status_code == 200
    assert attendee(app, bo.identity).role == "host"


def test_roles(app, host, guest):
    bo = guest("Bo")
    assert host.do("role", target=bo.identity, role="king").status_code == 400
    host.do("role", target=bo.identity, role="host")
    assert attendee(app, bo.identity).role == "host" and attendee(app, host.identity).role == "cohost"


def test_removing_someone(app, host, guest, lk):
    bo, cy = guest("Bo"), guest("Cy")
    host.do("remove", target=bo.identity)
    assert attendee(app, bo.identity).status == "removed"
    assert lk.sent("removed")[-1][1] == [bo.identity]
    assert lk.bodies("RemoveParticipant")[-1]["identity"] == bo.identity
    host.do("remove", target=cy.identity, block=False)
    assert attendee(app, cy.identity).status == "left"


def test_a_co_host_cannot_remove_the_host(app, host, guest):
    bo = guest("Bo")
    host.do("role", target=bo.identity, role="cohost")
    resp = bo.do("remove", target=host.identity)
    assert resp.status_code == 403 and resp.get_json() == {"error": "Only the host can do that to the host."}


def test_back_to_the_waiting_room_and_in_again(app, host, guest, lk):
    bo = guest("Bo")
    host.do("to_waiting", target=bo.identity)
    assert attendee(app, bo.identity).status == "waiting"
    assert host.do("waiting").get_json()["waiting"] == [{"identity": bo.identity, "name": "Bo"}]
    host.do("admit", all=True)
    assert attendee(app, bo.identity).status == "admitted"


def test_denying_only_touches_the_waiting(app, host, guest):
    bo = guest("Bo")
    host.do("deny", target=bo.identity)
    assert attendee(app, bo.identity).status == "in"


@pytest.mark.parametrize(
    "what, column, source",
    [
        ("unmute", "can_unmute", "MICROPHONE"),
        ("video", "can_video", "CAMERA"),
        ("share", "can_share", "SCREEN_SHARE"),
    ],
)
def test_allowing_one_person(app, host, guest, lk, what, column, source):
    bo = guest("Bo")
    host.do("allow", target=bo.identity, what=what, value=False)
    assert getattr(attendee(app, bo.identity), column) is False
    assert source not in rights(lk, bo.identity)["permission"]["can_publish_sources"]
    host.do("allow", target=bo.identity, what=what, value=True)
    assert source in rights(lk, bo.identity)["permission"]["can_publish_sources"]
    assert lk.sent("rights")[-1][1] == [bo.identity]


def test_allowing_recording_and_nonsense(app, host, guest):
    bo = guest("Bo")
    host.do("allow", target=bo.identity, what="record", value=True)
    assert attendee(app, bo.identity).can_record is True
    assert host.do("allow", target=bo.identity, what="fly").status_code == 400


def test_the_owner_coming_back_takes_host_again(app, host, guest, meeting):
    bo = guest("Bo")
    host.do("leave")
    assert attendee(app, bo.identity).role == "host"
    host.join("Ada")
    assert attendee(app, host.identity).role == "host"
    assert attendee(app, bo.identity).role == "cohost"
