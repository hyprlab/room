"""Meeting chat: who may write to whom, who sees what, files, replies,
reactions, deleting, and saving the chat."""

import io

import pytest

from .test_join import set_state


def say(person, body, to="everyone", **extra):
    return person.api("chat", {"body": body, "to": to, **extra})


def history(person) -> list[str]:
    return [m["body"] for m in person.get("chat").get_json()["messages"]]


def test_a_message_to_everyone(app, host, guest, lk):
    bo = guest("Bo")
    msg = say(bo, "  hello  ").get_json()["message"]
    assert (msg["body"], msg["fromName"], msg["to"], msg["file"]) == ("hello", "Bo", "everyone", None)
    payload, to, room = lk.sent("chat")[-1]
    assert payload["message"]["id"] == msg["id"] and to is None and room == host.last["room"]
    assert history(host) == ["hello"]


@pytest.mark.parametrize(
    "body, error", [("   ", "Type a message first."), ("x" * 4001, "Messages are limited")]
)
def test_a_message_needs_text(host, body, error):
    resp = say(host, body)
    assert resp.status_code == 400 and resp.get_json()["error"].startswith(error)


def test_a_private_message_reaches_only_the_two(app, host, guest, lk):
    bo, cy = guest("Bo"), guest("Cy")
    msg = say(bo, "psst", to=cy.identity).get_json()["message"]
    assert msg["toName"] == "Cy"
    assert sorted(lk.sent("chat")[-1][1]) == sorted([cy.identity, bo.identity])
    assert history(cy) == ["psst"] and history(bo) == ["psst"] and history(host) == []


def test_a_message_to_the_hosts(app, host, guest, lk):
    bo, cy = guest("Bo"), guest("Cy")
    say(bo, "help", to="hosts")
    assert sorted(lk.sent("chat")[-1][1]) == sorted([host.identity, bo.identity])
    assert history(host) == ["help"] and history(cy) == []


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
    assert history(host) == ["", ""]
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


def test_a_reply_points_at_its_message(host):
    first = say(host, "q").get_json()["message"]["id"]
    reply = say(host, "a", replyTo=first).get_json()["message"]
    assert reply["replyTo"] == first
    assert say(host, "b", replyTo="nope").get_json()["message"]["replyTo"] is None


def send_file(person, data=b"hello file", name="notes.txt", to="everyone"):
    return person.client.post(
        f"/api/m/{person.code}/chat/file",
        data={"file": (io.BytesIO(data), name), "to": to},
        headers={"X-CSRF": person.token},
        content_type="multipart/form-data",
    )


def test_sending_a_file(app, host, guest):
    bo = guest("Bo")
    msg = send_file(bo).get_json()["message"]
    assert msg["file"]["name"] == "notes.txt" and msg["file"]["size"] == 10
    stranger = app.test_client()
    got = stranger.get(msg["file"]["url"])
    assert got.data == b"hello file" and "attachment" in got.headers["Content-Disposition"]


def test_an_image_can_be_shown_inline(app, host):
    png = b"\x89PNG\r\n\x1a\n0000"
    url = send_file(host, png, "pic.png").get_json()["message"]["file"]["url"]
    got = app.test_client().get(url + "?inline=1")
    assert got.mimetype == "image/png" and "attachment" not in got.headers.get("Content-Disposition", "")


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


def test_saving_the_chat(app, host, guest):
    bo = guest("Bo")
    say(bo, "hello")
    say(bo, "to the hosts", to="hosts")
    send_file(bo)
    text = host.get("chat/export").data.decode()
    assert text.startswith("Standup, meeting ")
    assert "From Bo to Everyone: hello" in text and "From Bo to Hosts: to the hosts" in text
    assert "[file] notes.txt" in text
