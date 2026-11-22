"""Polls: written ahead or in the meeting, launched, answered, shared."""

import pytest

from room.meeting_models import Poll, PollVote
from room.models import db
from room.polls import loads_list, results

Q = [{"text": "Lunch?", "type": "single", "options": ["Pizza", "Salad", " "]}]
MULTI = {"text": "Days?", "type": "multi", "options": ["Mon", "Tue", "Wed"]}


def write(post, meeting, **extra):
    return post(f"/meetings/{meeting['id']}/polls", {"title": " Food ", "questions": Q, **extra})


def test_writing_a_poll_before_the_meeting(post, client, meeting):
    poll = write(post, meeting).get_json()["poll"]
    assert poll["title"] == "Food" and poll["questions"][0]["options"] == ["Pizza", "Salad"]
    assert poll["status"] == "draft" and poll["results"] == [[0, 0]] and poll["votes"] == []
    listed = client.get(f"/meetings/{meeting['id']}/polls").get_json()["polls"]
    assert [p["id"] for p in listed] == [poll["id"]]
    edited = write(post, meeting, id=poll["id"], title="", anonymous=True).get_json()["poll"]
    assert edited["title"] == "Poll" and edited["anonymous"] and "votes" not in edited
    assert post(f"/meetings/{meeting['id']}/polls/{poll['id']}/delete").get_json() == {"ok": True}
    assert client.get(f"/meetings/{meeting['id']}/polls").get_json()["polls"] == []


@pytest.mark.parametrize(
    "questions, error",
    [
        ([], "Add at least one question."),
        ("nope", "Add at least one question."),
        ([{"text": "q", "options": ["a"]}] * 26, "A poll can have up to 25 questions."),
        ([{"text": " ", "options": ["a", "b"]}], "Every question needs its text."),
        ([{"text": "q", "options": ["a"]}], "Each question needs between 2 and 10 answers."),
        (
            [{"text": "q", "options": [str(n) for n in range(11)]}],
            "Each question needs between 2 and 10 answers.",
        ),
        ([None], "Every question needs its text."),
    ],
)
def test_a_poll_is_checked(post, meeting, questions, error):
    resp = post(f"/meetings/{meeting['id']}/polls", {"questions": questions})
    assert resp.status_code == 400 and resp.get_json() == {"error": error}


def test_an_unknown_kind_is_one_answer(post, meeting):
    q = [{"text": "q", "type": "essay", "options": ["a", "b"]}]
    assert write(post, meeting, questions=q).get_json()["poll"]["questions"][0]["type"] == "single"


def test_another_meetings_poll_is_not_found(post, meeting):
    assert write(post, meeting, id=999).status_code == 404
    assert post(f"/meetings/{meeting['id']}/polls/999/delete").status_code == 404


def test_running_a_poll_in_the_meeting(app, host, guest, lk):
    bo, cy = guest("Bo"), guest("Cy")
    poll = host.api("polls", {"title": "Food", "questions": Q + [MULTI]}).get_json()["poll"]
    assert bo.get("polls").get_json() == {"polls": []}  # a draft is the host's
    assert host.api(f"polls/{poll['id']}/launch").get_json()["poll"]["status"] == "open"
    shown = lk.sent("poll")[-1][0]["poll"]
    assert shown["status"] == "open" and shown["results"] is None

    assert bo.api(f"polls/{poll['id']}/vote", {"answers": [[0], [0, 2]]}).get_json() == {"ok": True}
    assert cy.api(f"polls/{poll['id']}/vote", {"answers": [[1], [2]]}).status_code == 200
    assert bo.api(f"polls/{poll['id']}/vote", {"answers": [[1], [2]]}).status_code == 200  # a change of mind
    assert lk.sent("poll_results")[-1][1] == [host.identity]
    mine = bo.get("polls").get_json()["polls"][0]
    assert mine["mine"] == [[1], [2]] and mine["results"] is None

    assert host.api(f"polls/{poll['id']}/vote", {"answers": [[0], [0]]}).status_code == 200
    host.api(f"polls/{poll['id']}/end")
    assert bo.api(f"polls/{poll['id']}/vote", {"answers": [[0], [0]]}).get_json() == {
        "error": "This poll has ended."
    }
    host.api(f"polls/{poll['id']}/share")
    shared = bo.get("polls").get_json()["polls"][0]
    assert shared["results"] == [[1, 2], [1, 0, 2]] and shared["voters"] == 3
    names = sorted(v["name"] for v in host.get("polls").get_json()["polls"][0]["votes"])
    assert names == ["Ada", "Bo", "Cy"]
    host.api(f"polls/{poll['id']}/unshare")
    assert bo.get("polls").get_json() == {"polls": []}
    # Launching again starts over.
    host.api(f"polls/{poll['id']}/launch")
    assert host.get("polls").get_json()["polls"][0]["voters"] == 0


@pytest.mark.parametrize(
    "answers",
    [None, [[0]], [[0, 1], [0]], [[], [0]], [["a"], [0]], ["x", [0]]],
)
def test_answers_are_checked(host, guest, answers):
    bo = guest("Bo")
    poll = host.api("polls", {"questions": Q + [MULTI]}).get_json()["poll"]
    host.api(f"polls/{poll['id']}/launch")
    resp = bo.api(f"polls/{poll['id']}/vote", {"answers": answers})
    assert resp.status_code == 400 and resp.get_json() == {"error": "Answer every question."}


def test_only_hosts_manage_polls_in_the_meeting(host, guest):
    bo = guest("Bo")
    resp = bo.api("polls", {"questions": Q})
    assert resp.status_code == 403 and resp.get_json() == {"error": "Only the host can manage polls."}


def test_poll_steps(host):
    poll = host.api("polls", {"questions": Q}).get_json()["poll"]
    assert host.api(f"polls/{poll['id']}/explode").status_code == 404
    assert host.api(f"polls/{poll['id']}/vote", {"answers": [[0]]}).status_code == 409
    assert host.api(f"polls/{poll['id']}/delete").get_json() == {"ok": True}
    assert host.api(f"polls/{poll['id']}/launch").status_code == 404
    assert host.api("polls/999/vote", {"answers": []}).status_code == 404


def test_an_open_poll_cannot_be_rewritten(host):
    poll = host.api("polls", {"questions": Q}).get_json()["poll"]
    host.api(f"polls/{poll['id']}/launch")
    resp = host.api("polls", {"id": poll["id"], "questions": Q})
    assert resp.status_code == 400 and resp.get_json() == {"error": "End the poll before changing it."}


def test_results_ignore_answers_out_of_range(app, meeting):
    with app.app_context():
        poll = Poll(meeting_id=meeting["id"], title="p", questions_json='[{"options": ["a", "b"]}]')
        db.session.add(poll)
        db.session.flush()
        db.session.add(PollVote(poll_id=poll.id, identity="x", name="x", answers_json='[[1, 7, "a"], [0]]'))
        db.session.add(PollVote(poll_id=poll.id, identity="y", name="y", answers_json='["no"]'))
        assert results(poll) == [[0, 1]]


@pytest.mark.parametrize("text", ["{}", "nope", None])
def test_lists_read_from_json(text):
    assert loads_list(text) == []
