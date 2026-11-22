"""Polls: written before the meeting or during it, launched by a host,
answered by everyone, and the results shared back if the host chooses.

A poll belongs to the meeting, so one written ahead is there every time the
meeting runs. Launching it again clears the last answers.
"""

import json

from flask import Blueprint, abort, jsonify
from flask_login import login_required

from . import sessions
from .join import current
from .meeting_models import Meeting, Poll, PollVote
from .meetings import own
from .models import db
from .validation import json_body, refuse

bp = Blueprint("polls", __name__)

KINDS = ("single", "multi")
MAX_QUESTIONS = 25
MAX_OPTIONS = 10


def _questions(raw) -> list[dict]:
    if not isinstance(raw, list) or not raw:
        refuse("Add at least one question.")
    if len(raw) > MAX_QUESTIONS:
        refuse(f"A poll can have up to {MAX_QUESTIONS} questions.")
    found = []
    for item in raw:
        text = str((item or {}).get("text") or "").strip()[:500]
        options = [str(o).strip()[:200] for o in (item or {}).get("options") or [] if str(o).strip()]
        if not text:
            refuse("Every question needs its text.")
        if not 2 <= len(options) <= MAX_OPTIONS:
            refuse(f"Each question needs between 2 and {MAX_OPTIONS} answers.")
        kind = item.get("type") if item.get("type") in KINDS else "single"
        found.append({"text": text, "type": kind, "options": options})
    return found


def results(poll: Poll) -> list[list[int]]:
    """For each question, how many chose each answer."""
    questions = loads_list(poll.questions_json)
    counts = [[0] * len(q["options"]) for q in questions]
    for vote in poll.votes:
        for q, chosen in enumerate(loads_list(vote.answers_json)[: len(counts)]):
            for i in chosen if isinstance(chosen, list) else []:
                if isinstance(i, int) and 0 <= i < len(counts[q]):
                    counts[q][i] += 1
    return counts


def loads_list(text: str) -> list:
    try:
        value = json.loads(text or "[]")
    except ValueError:
        return []
    return value if isinstance(value, list) else []


def as_json(poll: Poll, for_host: bool, identity: str = "") -> dict:
    shown = for_host or poll.status == "shared"
    mine = poll.votes.filter_by(identity=identity).first() if identity else None
    data = {
        "id": poll.id,
        "title": poll.title,
        "anonymous": poll.anonymous,
        "questions": loads_list(poll.questions_json),
        "status": poll.status,
        "voters": poll.votes.count(),
        "results": results(poll) if shown else None,
        "mine": loads_list(mine.answers_json) if mine else None,
    }
    if for_host and not poll.anonymous:
        data["votes"] = [{"name": v.name, "answers": loads_list(v.answers_json)} for v in poll.votes]
    return data


def _save(meeting: Meeting, data: dict) -> Poll:
    poll = None
    if data.get("id"):
        poll_id = data["id"] if isinstance(data["id"], int) else abort(404)
        poll = meeting.polls.filter_by(id=poll_id).first() or abort(404)
        if poll.status == "open":
            refuse("End the poll before changing it.")
    title = str(data.get("title") or "").strip()[:200] or "Poll"
    questions = _questions(data.get("questions"))
    if poll is None:
        poll = Poll(meeting_id=meeting.id, title=title)
        db.session.add(poll)
    poll.title, poll.anonymous = title, bool(data.get("anonymous"))
    poll.questions_json = dumps_list(questions)
    db.session.commit()
    return poll


def dumps_list(value: list) -> str:
    return json.dumps(value, separators=(",", ":"))


# ———— before the meeting ————


@bp.get("/meetings/<int:meeting_id>/polls")
@login_required
def list_for_meeting(meeting_id):
    meeting = own(meeting_id)
    return jsonify(polls=[as_json(p, True) for p in meeting.polls.order_by(Poll.id)])


@bp.post("/meetings/<int:meeting_id>/polls")
@login_required
def save_for_meeting(meeting_id):
    poll = _save(own(meeting_id), json_body())
    return jsonify(ok=True, poll=as_json(poll, True))


@bp.post("/meetings/<int:meeting_id>/polls/<int:poll_id>/delete")
@login_required
def delete_for_meeting(meeting_id, poll_id):
    meeting = own(meeting_id)
    poll = meeting.polls.filter_by(id=poll_id).first() or abort(404)
    db.session.delete(poll)
    db.session.commit()
    return jsonify(ok=True)


# ———— in the meeting ————


def _host(code: str):
    me = current(code)
    if not me.is_host:
        refuse("Only the host can manage polls.", 403)
    return me


@bp.get("/api/m/<code>/polls")
def in_meeting(code):
    me = current(code)
    polls = me.session.meeting.polls.order_by(Poll.id)
    if not me.is_host:
        polls = polls.filter(Poll.status.in_(("open", "shared")), Poll.session_id == me.session_id)
    return jsonify(polls=[as_json(p, me.is_host, me.identity) for p in polls])


@bp.post("/api/m/<code>/polls")
def save_in_meeting(code):
    me = _host(code)
    poll = _save(me.session.meeting, json_body())
    return jsonify(ok=True, poll=as_json(poll, True))


def _announce(me, poll: Poll) -> None:
    live = me.session
    sessions.send(live, {"type": "poll", "poll": as_json(poll, False)})
    sessions.tell_hosts(live, {"type": "poll_results", "poll": as_json(poll, True)})


@bp.post("/api/m/<code>/polls/<int:poll_id>/<step>")
def run(code, poll_id, step):
    """launch, end, share, unshare or delete."""
    me = _host(code)
    poll = me.session.meeting.polls.filter_by(id=poll_id).first() or abort(404)
    if step == "delete":
        db.session.delete(poll)
        db.session.commit()
        return jsonify(ok=True)
    moves = {"launch": "open", "end": "closed", "share": "shared", "unshare": "closed"}
    if step not in moves:
        abort(404)
    if step == "launch":
        PollVote.query.filter_by(poll_id=poll.id).delete()
        poll.session_id = me.session_id
    poll.status = moves[step]
    db.session.commit()
    _announce(me, poll)
    return jsonify(ok=True, poll=as_json(poll, True))


@bp.post("/api/m/<code>/polls/<int:poll_id>/vote")
def vote(code, poll_id):
    me = current(code)
    poll = me.session.meeting.polls.filter_by(id=poll_id).first() or abort(404)
    if poll.status != "open" or poll.session_id != me.session_id:
        refuse("This poll has ended.", 409)
    answers = json_body().get("answers")
    questions = loads_list(poll.questions_json)
    if not isinstance(answers, list) or len(answers) != len(questions):
        refuse("Answer every question.")
    for chosen, question in zip(answers, questions, strict=True):
        valid = isinstance(chosen, list) and chosen and all(isinstance(i, int) for i in chosen)
        if not valid or question["type"] == "single" and len(chosen) != 1:
            refuse("Answer every question.")
    row = poll.votes.filter_by(identity=me.identity).first()
    if row is None:
        row = PollVote(poll_id=poll.id, identity=me.identity, name=me.name)
        db.session.add(row)
    row.answers_json = dumps_list(answers)
    db.session.commit()
    sessions.tell_hosts(me.session, {"type": "poll_results", "poll": as_json(poll, True)})
    return jsonify(ok=True)
