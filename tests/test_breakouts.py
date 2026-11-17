"""Breakout rooms: planning, opening, moving people, closing, asking for help."""

import pytest

from .test_join import attendee
from .test_moderation import state


def step(host, op, **data):
    return host.api("breakouts", {"op": op, **data})


def test_only_hosts_plan_rooms(host, guest):
    resp = guest("Bo").api("breakouts", {"op": "create"})
    assert resp.status_code == 403 and resp.get_json() == {
        "error": "Only the host can manage breakout rooms."
    }


def test_nothing_to_change_before_rooms_exist(host):
    resp = step(host, "open")
    assert resp.status_code == 409 and resp.get_json() == {"error": "There are no breakout rooms yet."}
    assert host.api("breakouts/help").status_code == 409


def test_creating_rooms_assigns_everyone_automatically(app, host, guest):
    people = [guest(f"P{n}") for n in range(5)]
    plan = step(host, "create", count=2).get_json()["breakouts"]
    assert [r["name"] for r in plan["rooms"]] == ["Room 1", "Room 2"]
    assert plan["rooms"][0]["room"] == f"{host.last['room']}-bo1"
    assert sorted(plan["assign"]) == sorted(p.identity for p in people)
    assert sorted(plan["assign"].values()).count(1) in (2, 3)
    assert host.identity not in plan["assign"]  # hosts stay to look after things
    assert state(app)["breakouts"] == plan


@pytest.mark.parametrize("count, made", [(0, 2), (-3, 1), (99, 50)])
def test_the_number_of_rooms_is_bounded(host, count, made):
    plan = step(host, "create", count=count, mode="manual").get_json()["breakouts"]
    assert len(plan["rooms"]) == made and plan["assign"] == {}


def test_editing_the_plan(host, guest):
    bo = guest("Bo")
    step(host, "create", count=2, mode="manual")
    step(host, "add", name="Corner")
    step(host, "rename", room=1, name="  Garden ")
    step(host, "assign", target=bo.identity, room=3)
    plan = step(host, "options", allow_return=False, countdown="30", minutes=None).get_json()["breakouts"]
    assert [r["name"] for r in plan["rooms"]] == ["Garden", "Room 2", "Corner"]
    assert plan["assign"] == {bo.identity: 3}
    assert (plan["allow_return"], plan["countdown"], plan["minutes"]) == (False, 30, 0)
    plan = step(host, "delete_room", room=3).get_json()["breakouts"]
    assert [r["id"] for r in plan["rooms"]] == [1, 2] and plan["assign"] == {}
    step(host, "assign", target=bo.identity, room=1)
    plan = step(host, "assign", target=bo.identity, room=None).get_json()["breakouts"]
    assert plan["assign"] == {}
    assert step(host, "rename", room=9, name="x").status_code == 404
    assert step(host, "dance").get_json() == {"error": "That isn't a breakout room step."}
    assert step(host, "recreate").get_json()["breakouts"] is None


def test_opening_moves_people_and_closing_brings_them_back(app, host, guest, lk):
    bo, cy = guest("Bo"), guest("Cy")
    step(host, "create", count=2, mode="manual")
    step(host, "assign", target=bo.identity, room=2)
    plan = step(host, "open").get_json()["breakouts"]
    assert plan["open"] and plan["opened_at"].endswith("Z")
    room2 = plan["rooms"][1]["room"]
    assert attendee(app, bo.identity).room == room2 and attendee(app, cy.identity).room is None
    assert {b["name"] for b in lk.bodies("CreateRoom")} >= {plan["rooms"][0]["room"], room2}
    assert (lk.sent("breakout_move")[-1][0], lk.sent("breakout_move")[-1][1]) == (
        {"type": "breakout_move", "room": 2},
        [bo.identity],
    )
    # Their token is now for the breakout room.
    assert bo.get("token").get_json()["room"] == room2
    # Moving someone while the rooms are open.
    step(host, "assign", target=cy.identity, room=1)
    assert attendee(app, cy.identity).room == plan["rooms"][0]["room"]
    step(host, "assign", target=cy.identity, room=None)
    assert attendee(app, cy.identity).room is None

    step(host, "broadcast", text="Two minutes left")
    assert lk.sent("broadcast")[-1][0] == {"type": "broadcast", "from": "Ada", "text": "Two minutes left"}
    bo.api("breakouts/help")
    assert lk.sent("help")[-1][0] == {"type": "help", "from": "Bo", "room": 2}

    plan = step(host, "close").get_json()["breakouts"]
    assert not plan["open"] and attendee(app, bo.identity).room is None
    assert lk.sent("breakout_closing")[-1][0] == {"type": "breakout_closing", "seconds": 60}


def test_opening_without_moving_people(app, host, guest, lk):
    bo = guest("Bo")
    step(host, "create", count=1)
    step(host, "options", auto_move=False)
    step(host, "open")
    assert attendee(app, bo.identity).room is None
    # They join their room when they choose to.
    assert bo.api("breakouts/go", {"room": 1}).get_json() == {"ok": True, "room": 1}
    assert attendee(app, bo.identity).room is not None
    assert bo.api("breakouts/go", {"room": None}).status_code == 200
    assert attendee(app, bo.identity).room is None


def test_who_may_go_where(app, host, guest):
    bo, cy = guest("Bo"), guest("Cy")
    step(host, "create", count=2, mode="manual")
    step(host, "assign", target=bo.identity, room=1)
    assert bo.api("breakouts/go", {"room": 1}).status_code == 403  # not open yet
    step(host, "options", auto_move=False, allow_return=False)
    step(host, "open")
    assert cy.api("breakouts/go", {"room": 1}).get_json() == {"error": "You can't join that room."}
    assert host.api("breakouts/go", {"room": 2}).status_code == 200  # hosts visit any room
    bo.api("breakouts/go", {"room": 1})
    resp = bo.api("breakouts/go", {"room": None})
    assert resp.get_json() == {"error": "The host hasn't allowed returning to the main room."}
    step(host, "options", allow_choose=True)
    assert cy.api("breakouts/go", {"room": 2}).status_code == 200


def test_help_from_the_main_room(host, guest, lk):
    bo = guest("Bo")
    step(host, "create", count=1, mode="choose")
    bo.api("breakouts/help")
    assert lk.sent("help")[-1][0]["room"] is None
