"""Meeting chat: who may write to whom, who sees what, files, replies,
reactions and deleting. Bodies are sealed end to end, so the server only
checks their shape and refuses plain text."""

import base64
import io

import pytest

from .test_breakouts import step
from .test_join import set_state


def sealed(text: str) -> str:
    """A body shaped as the apps seal one; the server can't tell the difference."""
    ct = base64.urlsafe_b64encode(text.encode().ljust(24, b".")).decode().rstrip("=")
    return f"e2ee1.s.0.{'n' * 16}.{ct}"


def say(person, text, to="everyone", **extra):
    return person.api("chat", {"body": sealed(text), "to": to, **extra})


def history(person) -> list[str]:
    return [m["body"] for m in person.get("chat").get_json()["messages"]]


def test_a_message_to_everyone(app, host, guest, lk):
    bo = guest("Bo")
    msg = say(bo, "hello").get_json()["message"]
    assert (msg["body"], msg["fromName"], msg["to"], msg["file"]) == (sealed("hello"), "Bo", "everyone", None)
    payload, to, room = lk.sent("chat")[-1]
    assert payload["message"]["id"] == msg["id"] and to is None and room == host.last["room"]
    assert history(host) == [sealed("hello")]


@pytest.mark.parametrize(
    "body, status, error",
    [
        ("hello", 426, "This meeting is end-to-end encrypted"),
        ("", 426, "This meeting is end-to-end encrypted"),
        ("e2ee1.s.0.nnnnnnnnnnnnnnnn." + "x" * 24001, 400, "Messages are limited"),
    ],
)
def test_only_sealed_messages_are_taken(host, body, status, error):
    resp = host.api("chat", {"body": body, "to": "everyone"})
    assert resp.status_code == status and resp.get_json()["error"].startswith(error)


def test_a_private_message_reaches_only_the_two(app, host, guest, lk):
    bo, cy = guest("Bo"), guest("Cy")
    msg = say(bo, "psst", to=cy.identity).get_json()["message"]
    assert msg["toName"] == "Cy"
    assert sorted(lk.sent("chat")[-1][1]) == sorted([cy.identity, bo.identity])
    assert history(cy) == [sealed("psst")] and history(bo) == [sealed("psst")] and history(host) == []


def test_a_message_to_the_hosts(app, host, guest, lk):
    bo, cy = guest("Bo"), guest("Cy")
    say(bo, "help", to="hosts")
    assert sorted(lk.sent("chat")[-1][1]) == sorted([host.identity, bo.identity])
    assert history(host) == [sealed("help")] and history(cy) == []


def test_writing_to_someone_who_left(host):
    resp = say(host, "hi", to="ghost")
    assert resp.status_code == 404


@pytest.mark.parametrize(
    "mode, to, status",
    [
        ("none", "everyone", 403),
        ("none", "hosts", 403),
        ("host", "everyone", 403),
        ("host", "hosts", 200),
        ("public", "everyone", 200),
        ("public", "private", 403),
        ("all", "private", 200),
    ],
)
def test_the_chat_setting(app, host, guest, mode, to, status):
    bo, cy = guest("Bo"), guest("Cy")
    set_state(app, chat=mode)
    assert say(bo, "x", to=cy.identity if to == "private" else to).status_code == status


def test_hosts_may_always_write(app, host, guest):
    set_state(app, chat="none")
    assert say(host, "announcement").status_code == 200


def test_deleting_messages(app, host, guest, lk):
    bo, cy = guest("Bo"), guest("Cy")
    mine = say(bo, "oops").get_json()["message"]["id"]
    theirs = say(cy, "fine").get_json()["message"]["id"]
    assert bo.api(f"chat/{theirs}/delete").status_code == 403
    assert bo.api(f"chat/{mine}/delete").get_json() == {"ok": True}
    assert host.api(f"chat/{theirs}/delete").status_code == 200
    assert history(host) == ["", ""]  # a deleted message keeps nothing
    assert lk.sent("chat_update")[-1][0]["message"]["deleted"] is True
    assert bo.api("chat/999/delete").status_code == 404


def test_reactions_toggle(app, host, guest):
    bo = guest("Bo")
    mid = say(host, "news").get_json()["message"]["id"]
    bo.api(f"chat/{mid}/react", {"emoji": "+1"})
    host.api(f"chat/{mid}/react", {"emoji": "+1"})
    reactions = host.get("chat").get_json()["messages"][0]["reactions"]
    assert sorted(reactions["+1"]) == sorted([bo.identity, host.identity])
    bo.api(f"chat/{mid}/react", {"emoji": "+1"})
    host.api(f"chat/{mid}/react", {"emoji": "+1"})
    assert host.get("chat").get_json()["messages"][0]["reactions"] == {}
    assert bo.api(f"chat/{mid}/react", {"emoji": ""}).status_code == 400


def test_reacting_needs_a_message_you_can_see(app, host, guest, lk):
    bo, cy, dee = guest("Bo"), guest("Cy"), guest("Dee")
    to_hosts = say(bo, "help", to="hosts").get_json()["message"]["id"]
    private = say(bo, "psst", to=dee.identity).get_json()["message"]["id"]
    step(host, "create", count=1)
    step(host, "options", auto_move=False)
    step(host, "open")
    bo.api("breakouts/go", {"room": 1})
    elsewhere = say(bo, "in the room").get_json()["message"]["id"]
    lk.clear()
    for mid in (to_hosts, private, elsewhere):
        assert cy.api(f"chat/{mid}/react", {"emoji": "+1"}).status_code == 404
        assert cy.api(f"chat/{mid}/delete").status_code == 404
    assert host.api(f"chat/{private}/react", {"emoji": "+1"}).status_code == 404
    assert lk.sent("chat_update") == []
    # The hosts still see what was written to them, and may delete it.
    assert host.api(f"chat/{to_hosts}/react", {"emoji": "+1"}).status_code == 200
    assert host.api(f"chat/{to_hosts}/delete").status_code == 200


def test_a_reply_points_at_its_message(host):
    first = say(host, "q").get_json()["message"]["id"]
    reply = say(host, "a", replyTo=first).get_json()["message"]
    assert reply["replyTo"] == first
    assert say(host, "b", replyTo="nope").get_json()["message"]["replyTo"] is None


def send_file(person, data=b"hello file", name="notes.txt", to="everyone"):
    return person.client.post(
        f"/api/m/{person.code}/chat/file",
        data={"file": (io.BytesIO(data), name), "to": to, "body": sealed(name)},
        headers={"X-CSRF": person.token},
        content_type="multipart/form-data",
    )


def test_sending_a_file(app, host, guest):
    bo = guest("Bo")
    msg = send_file(bo).get_json()["message"]
    # Sealed: the name is in the sealed body, never on the server.
    assert (
        msg["body"] == sealed("notes.txt") and msg["file"]["name"] == "sealed" and msg["file"]["size"] == 10
    )
    stranger = app.test_client()
    got = stranger.get(msg["file"]["url"])
    assert got.data == b"hello file" and "attachment" in got.headers["Content-Disposition"]


def test_a_file_needs_a_sealed_body(host):
    resp = host.client.post(
        f"/api/m/{host.code}/chat/file",
        data={"file": (io.BytesIO(b"x"), "a.txt"), "to": "everyone"},
        headers={"X-CSRF": host.token},
        content_type="multipart/form-data",
    )
    assert resp.status_code == 426


def test_files_can_be_turned_off(app, host, guest):
    bo = guest("Bo")
    set_state(app, file_transfer=False)
    assert send_file(bo).status_code == 403
    assert send_file(host).status_code == 200


def test_a_file_is_needed(host):
    resp = host.client.post(
        f"/api/m/{host.code}/chat/file", headers={"X-CSRF": host.token}, content_type="multipart/form-data"
    )
    assert resp.status_code == 400 and resp.get_json() == {"error": "Choose a file to send."}


def test_a_missing_file(app, host):
    url = send_file(host).get_json()["message"]["file"]["url"]
    for path in (app.config["DATA_DIR"] / "uploads").iterdir():
        path.unlink()
    assert app.test_client().get(url).status_code == 404
    assert app.test_client().get("/files/nothing").status_code == 404
