"""Recording in the browser, uploaded as it goes; the recordings page;
captions kept as the transcript."""

import pytest

from .test_join import set_state
from .test_moderation import published, state


def record(person, chunks=(b"abc", b"defg"), mime="video/webm;codecs=vp9"):
    begun = person.api("recording", {"mime": mime})
    token = begun.get_json()["id"]
    for n, data in enumerate(chunks):
        person.client.post(
            f"/api/m/{person.code}/recording/{token}/chunk?t={n + 1}",
            data=data,
            headers={"X-CSRF": person.token, "Content-Type": "application/octet-stream"},
        )
    person.api(f"recording/{token}/stop")
    return token


def test_recording_a_meeting(app, client, host, lk):
    token = host.api("recording", {"mime": "video/mp4"}).get_json()["id"]
    assert state(app)["recording"] == {host.identity: "Ada"}
    assert published(lk)["state"]["recording"] == {host.identity: "Ada"}
    host.client.post(
        f"/api/m/{host.code}/recording/{token}/chunk?t=4",
        data=b"12345",
        headers={"X-CSRF": host.token},
    )
    host.api(f"recording/{token}/stop")
    assert state(app)["recording"] == {}
    page = client.get("/recordings").data.decode()
    assert f"/recordings/{token}.mp4" in page and "Standup" in page
    played = client.get(f"/recordings/{token}.mp4")
    assert played.data == b"12345" and played.mimetype == "video/mp4"
    saved = client.get(f"/recordings/{token}.mp4?download=1")
    assert "attachment" in saved.headers["Content-Disposition"]


def test_an_unknown_kind_records_as_webm(app, client, host):
    token = record(host, mime="video/avi")
    assert client.get(f"/recordings/{token}.webm").data == b"abcdefg"


def test_participants_need_permission(app, host, guest):
    bo = guest("Bo")
    resp = bo.api("recording")
    assert resp.status_code == 403 and resp.get_json() == {"error": "Ask the host for permission to record."}
    host.do("allow", target=bo.identity, what="record", value=True)
    assert bo.api("recording").status_code == 200
    cy = guest("Cy")
    set_state(app, record="all")
    assert cy.api("recording").status_code == 200


def test_only_the_recorder_adds_to_a_recording(app, host, guest):
    token = host.api("recording").get_json()["id"]
    set_state(app, record="all")
    bo = guest("Bo")
    assert bo.api(f"recording/{token}/stop").status_code == 404


def test_deleting_a_recording(app, client, post, host):
    token = record(host)
    assert post(f"/recordings/{token}/delete").get_json() == {"ok": True}
    assert client.get(f"/recordings/{token}.webm").status_code == 404


def test_a_recording_whose_file_is_gone(app, client, host):
    token = record(host)
    for path in (app.config["DATA_DIR"] / "recordings").iterdir():
        path.unlink()
    assert client.get(f"/recordings/{token}.webm").status_code == 404


def test_recordings_are_the_hosts(app, host, second_user):
    token = record(host)
    other, csrf = second_user
    assert other.get(f"/recordings/{token}.webm").status_code == 404
    assert other.post(f"/recordings/{token}/delete", headers={"X-CSRF": csrf}).status_code == 404
    assert token not in other.get("/recordings").data.decode()


def test_the_recordings_page_when_empty(client, admin):
    assert "No recordings yet" in client.get("/recordings").data.decode()


def test_captions_make_the_transcript(app, host, guest):
    bo = guest("Bo")
    assert bo.api("transcript", {"text": "  Hello everyone "}).get_json() == {"ok": True}
    host.api("transcript", {"text": "Welcome"})
    lines = host.get("transcript").get_json()["lines"]
    assert [(ln["name"], ln["text"]) for ln in lines] == [("Bo", "Hello everyone"), ("Ada", "Welcome")]
    assert bo.api("transcript", {"text": " "}).status_code == 400


@pytest.mark.parametrize("url", ["/recordings/nothing.webm", "/recordings/nothing/delete"])
def test_an_unknown_recording(client, csrf, admin, url):
    method = client.post if url.endswith("delete") else client.get
    assert method(url, headers={"X-CSRF": csrf}).status_code == 404
