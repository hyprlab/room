"""Recording on the recording person's computer: the server only shows
everyone that it is happening. Recordings uploaded before meetings were
end-to-end encrypted stay on the recordings page until deleted."""

import pytest

from room.meeting_models import MeetingSession, Recording
from room.models import db
from room.recordings import file_of

from .test_join import set_state
from .test_moderation import published, state


def uploaded_before(app, data=b"12345", mime="video/mp4") -> str:
    """A recording as versions before encryption kept one."""
    with app.app_context():
        live = MeetingSession.query.first()
        rec = Recording(
            meeting_id=live.meeting_id, session_id=live.id, by_identity="x", by_name="Ada", mime=mime
        )
        db.session.add(rec)
        db.session.commit()
        file_of(rec).write_bytes(data)
        return rec.token


def test_recording_shows_everyone(app, host, lk):
    assert host.api("recording", {"on": True}).get_json() == {"ok": True}
    assert state(app)["recording"] == {host.identity: "Ada"}
    assert published(lk)["state"]["recording"] == {host.identity: "Ada"}
    host.api("recording", {"on": False})
    assert state(app)["recording"] == {}


def test_nothing_is_uploaded(app, host):
    host.api("recording", {"on": True})
    assert host.api("recording/x/chunk").status_code == 404
    assert list((app.config["DATA_DIR"] / "recordings").glob("*")) == []


def test_participants_need_permission(app, host, guest):
    bo = guest("Bo")
    resp = bo.api("recording", {"on": True})
    assert resp.status_code == 403 and resp.get_json() == {"error": "Ask the host for permission to record."}
    assert bo.api("recording", {"on": False}).status_code == 200
    host.do("allow", target=bo.identity, what="record", value=True)
    assert bo.api("recording", {"on": True}).status_code == 200
    cy = guest("Cy")
    set_state(app, record="all")
    assert cy.api("recording", {"on": True}).status_code == 200


def test_a_recording_from_before(app, client, host):
    token = uploaded_before(app)
    page = client.get("/recordings").data.decode()
    assert f"/recordings/{token}.mp4" in page and "Standup" in page
    played = client.get(f"/recordings/{token}.mp4")
    assert played.data == b"12345" and played.mimetype == "video/mp4"
    saved = client.get(f"/recordings/{token}.mp4?download=1")
    assert "attachment" in saved.headers["Content-Disposition"]


def test_deleting_a_recording(app, client, post, host):
    token = uploaded_before(app, mime="video/webm")
    assert post(f"/recordings/{token}/delete").get_json() == {"ok": True}
    assert client.get(f"/recordings/{token}.webm").status_code == 404


def test_a_recording_whose_file_is_gone(app, client, host):
    token = uploaded_before(app, mime="video/webm")
    for path in (app.config["DATA_DIR"] / "recordings").iterdir():
        path.unlink()
    assert client.get(f"/recordings/{token}.webm").status_code == 404


def test_recordings_are_the_hosts(app, host, second_user):
    token = uploaded_before(app, mime="video/webm")
    other, csrf = second_user
    assert other.get(f"/recordings/{token}.webm").status_code == 404
    assert other.post(f"/recordings/{token}/delete", headers={"X-CSRF": csrf}).status_code == 404
    assert token not in other.get("/recordings").data.decode()


def test_the_recordings_page_when_empty(client, admin):
    assert "No recordings" in client.get("/recordings").data.decode()


def test_no_transcript_on_the_server(host):
    assert host.api("transcript", {"text": "hello"}).status_code in (404, 405)


@pytest.mark.parametrize("url", ["/recordings/nothing.webm", "/recordings/nothing/delete"])
def test_an_unknown_recording(client, csrf, admin, url):
    method = client.post if url.endswith("delete") else client.get
    assert method(url, headers={"X-CSRF": csrf}).status_code == 404
