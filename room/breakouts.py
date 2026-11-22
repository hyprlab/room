"""Breakout rooms: the host splits the meeting into smaller rooms, each its
own LiveKit room, and brings everyone back at the end.

The plan (the rooms, who goes where, the options) lives in the session's
state, so every browser sees it. Opening the rooms points each assigned
person at their room; their browser asks for a new token and reconnects.
Closing gives everyone a countdown, after which their browsers return to
the main room on their own.
"""

import random

from flask import Blueprint, jsonify

from . import sessions
from .join import current
from .meeting_models import Attendee
from .models import db, utcnow
from .validation import json_body, refuse

bp = Blueprint("breakouts", __name__)

MAX_ROOMS = 50
OPTIONS = {"allow_choose": bool, "allow_return": bool, "auto_move": bool, "minutes": int, "countdown": int}


def _plan(live) -> dict:
    plan = live.state.get("breakouts")
    if not plan:
        refuse("There are no breakout rooms yet.", 409)
    return plan


def _room(plan: dict, room_id) -> dict:
    for room in plan["rooms"]:
        if room["id"] == room_id:
            return room
    refuse("That breakout room doesn't exist.", 404)


def _new_room(live, plan: dict, name: str = "") -> dict:
    next_id = max([r["id"] for r in plan["rooms"]] + [0]) + 1
    room = {"id": next_id, "name": name or f"Room {next_id}", "room": f"{live.room}-bo{next_id}"}
    plan["rooms"].append(room)
    return room


def _people(live):
    return live.present().filter(Attendee.role == "attendee").order_by(Attendee.joined_at).all()


def _create(me, live, data: dict) -> dict:
    count = max(1, min(int(data.get("count") or 2), MAX_ROOMS))
    plan = {
        "rooms": [],
        "assign": {},
        "open": False,
        "allow_choose": data.get("mode") == "choose",
        "allow_return": True,
        "auto_move": True,
        "minutes": 0,
        "countdown": 60,
        "help": [],
    }
    for _ in range(count):
        _new_room(live, plan)
    if data.get("mode", "auto") == "auto":
        people = _people(live)
        random.shuffle(people)
        for i, att in enumerate(people):
            plan["assign"][att.identity] = plan["rooms"][i % count]["id"]
    return plan


def _move(live, att: Attendee, room: dict | None) -> None:
    att.room = room["room"] if room else None
    sessions.send(live, {"type": "breakout_move", "room": room["id"] if room else None}, [att.identity])


def _open(live, plan: dict) -> None:
    plan["open"], plan["opened_at"], plan["closing_at"] = True, utcnow().isoformat() + "Z", None
    for room in plan["rooms"]:
        sessions.open_room(live, room["room"])
    if not plan["auto_move"]:
        return
    rooms = {r["id"]: r for r in plan["rooms"]}
    for att in live.present():
        if plan["assign"].get(att.identity) in rooms:
            _move(live, att, rooms[plan["assign"][att.identity]])


def _close(live, plan: dict) -> None:
    plan["open"] = False
    plan["closing_at"] = utcnow().isoformat() + "Z"
    for att in live.attendees.filter(Attendee.room.isnot(None)):
        att.room = None
    sessions.send(live, {"type": "breakout_closing", "seconds": int(plan.get("countdown") or 0)})


def _options(plan: dict, data: dict) -> None:
    for key, kind in OPTIONS.items():
        if key in data:
            plan[key] = max(0, min(int(data[key] or 0), 24 * 60)) if kind is int else bool(data[key])


def _add(me, live, plan, data):
    _new_room(live, plan, str(data.get("name") or "")[:60])


def _rename(me, live, plan, data):
    _room(plan, data.get("room"))["name"] = str(data.get("name") or "").strip()[:60] or "Room"


def _delete_room(me, live, plan, data):
    plan["rooms"] = [r for r in plan["rooms"] if r["id"] != data.get("room")]
    plan["assign"] = {k: v for k, v in plan["assign"].items() if v != data.get("room")}


def _broadcast(me, live, plan, data):
    sessions.send(live, {"type": "broadcast", "from": me.name, "text": str(data.get("text") or "")[:500]})


STEPS = {
    "add": _add,
    "rename": _rename,
    "delete_room": _delete_room,
    "assign": lambda me, live, plan, data: _assign(live, plan, data),
    "options": lambda me, live, plan, data: _options(plan, data),
    "open": lambda me, live, plan, data: _open(live, plan),
    "close": lambda me, live, plan, data: _close(live, plan),
    "broadcast": _broadcast,
}


def _host_step(me, live, data: dict) -> dict | None:
    """The plan after one step: create, recreate (None: start over), or a STEPS one."""
    op = data.get("op")
    if op == "create":
        return _create(me, live, data)
    if op == "recreate":
        return None
    if op not in STEPS:
        refuse("That isn't a breakout room step.")
    plan = _plan(live)
    STEPS[op](me, live, plan, data)
    return plan


def _assign(live, plan: dict, data: dict) -> None:
    identity = str(data.get("target") or "")
    if data.get("room") is None:
        plan["assign"].pop(identity, None)
        room = None
    else:
        room = _room(plan, data.get("room"))
        plan["assign"][identity] = room["id"]
    att = live.attendees.filter(Attendee.identity == identity).first()
    if plan["open"] and att is not None and att.status == "in":
        _move(live, att, room)


@bp.post("/api/m/<code>/breakouts")
def host_step(code):
    me = current(code)
    if not me.is_host:
        refuse("Only the host can manage breakout rooms.", 403)
    live = me.session
    plan = _host_step(me, live, json_body())
    sessions.change_state(live, breakouts=plan)
    db.session.commit()
    sessions.publish(live)
    return jsonify(ok=True, breakouts=plan)


@bp.post("/api/m/<code>/breakouts/go")
def go(code):
    """Someone joining a room (theirs, or one they chose), or returning (room: null)."""
    me = current(code)
    live = me.session
    plan = _plan(live)
    room_id = json_body().get("room")
    if room_id is None:
        if not (plan.get("allow_return") or me.is_host or not plan["open"]):
            refuse("The host hasn't allowed returning to the main room.", 403)
        room = None
    else:
        room = _room(plan, room_id)
        assigned = plan["assign"].get(me.identity) == room_id
        if not (plan["open"] and (assigned or plan.get("allow_choose") or me.is_host)):
            refuse("You can't join that room.", 403)
    me.room = room["room"] if room else None
    db.session.commit()
    return jsonify(ok=True, room=room_id)


@bp.post("/api/m/<code>/breakouts/help")
def ask_for_help(code):
    me = current(code)
    live = me.session
    plan = _plan(live)
    room = next((r for r in plan["rooms"] if r["room"] == me.room), None)
    sessions.tell_hosts(live, {"type": "help", "from": me.name, "room": room["id"] if room else None})
    return jsonify(ok=True)
