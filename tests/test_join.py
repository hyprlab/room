"""Joining a meeting by its link: no account, a name and the passcode; the
waiting room, a locked or full meeting, and coming back after a reload."""

from room import livekit
from room.meeting_models import Attendee, MeetingSession
from room.models import db

from .fakes import Person


def attendee(app, identity) -> Attendee:
    with app.app_context():
        return Attendee.query.filter_by(identity=identity).one()


def set_state(app, **values):
    with app.app_context():
        live = MeetingSession.query.filter_by(ended_at=None).one()
        state = live.state
        state.update(values)
        live.state = state
        db.session.commit()


def test_the_join_page_needs_no_account(app, meeting):
    page = app.test_client().get(f"/j/{meeting['code']}")
    assert page.status_code == 200 and "Standup" in page.data.decode()


def test_an_unknown_meeting_id(app, admin):
    assert app.test_client().get("/j/999").status_code == 404
    resp = app.test_client().post("/api/m/999/join", json={}, headers={"X-CSRF": "x"})
    assert resp.status_code in (400, 404)


def test_a_personal_meeting_id_opens_the_personal_room(app, client, post, admin):
    personal = post("/meetings/personal").get_json()["meeting"]
    assert app.test_client().get(f"/j/{personal['code']}").status_code == 200
    with app.app_context():
        from room.meeting_models import Meeting

        Meeting.query.filter_by(kind="personal").delete()
        db.session.commit()
    # The room is made again from the account's PMI.
    assert app.test_client().get(f"/j/{personal['code']}").status_code == 200


def test_a_name_is_needed(guest):
    person = guest(join=False)
    resp = person.join("   ")
    assert resp.status_code == 400 and resp.get_json() == {"error": "Enter your name to join."}


def test_the_passcode_must_match(guest):
    person = guest(join=False)
    for pwd in ("wrong", "pässcode"):
        resp = person.join("Bo", pwd=pwd)
        assert resp.status_code == 403 and resp.get_json() == {"error": "That passcode is not right."}


def test_the_host_needs_no_passcode_and_starts_the_meeting(app, host, lk):
    assert host.last["state"] == "in"
    claims = livekit.verify(host.last["token"], app.config["LIVEKIT_API_SECRET"])
    assert claims["sub"] == host.identity and claims["video"]["room"] == host.last["room"]
    assert "screen_share" in claims["video"]["canPublishSources"]
    assert claims["attributes"]["role"] == "host"
    assert lk.bodies("CreateRoom")[0]["name"] == host.last["room"]
    with app.app_context():
        assert MeetingSession.query.one().host_started is True


def test_a_guest_joins_with_a_name_and_the_passcode(app, host, guest):
    bo = guest("  Bo   Diddley ")
    assert bo.last["state"] == "in"
    att = attendee(app, bo.identity)
    assert (att.name, att.role, att.user_id, att.status) == ("Bo Diddley", "attendee", None, "in")


def test_signed_in_only_meetings_turn_guests_away(post, meeting, guest):
    post(f"/meetings/{meeting['id']}", {"options": {"auth_only": True}})
    resp = guest(join=False).join("Bo", meeting["passcode"])
    assert resp.status_code == 403 and "signed in" in resp.get_json()["error"]


def test_without_join_before_host_guests_wait_for_the_host(app, post, meeting, guest):
    post(f"/meetings/{meeting['id']}", {"options": {"join_before_host": False}})
    bo = guest("Bo")
    assert bo.last == {"state": "wait_host", "topic": "Standup"}
    assert bo.get("lobby").get_json() == {"state": "ended"}


def test_the_first_guest_can_start_the_meeting_before_the_host(app, guest):
    bo = guest("Bo")
    assert bo.last["state"] == "in"
    with app.app_context():
        assert MeetingSession.query.one().host_started is False


def test_the_waiting_room(app, host, guest, lk):
    set_state(app, waiting_room=True, waiting_message="Back soon")
    bo = guest("Bo")
    assert bo.last == {"state": "waiting", "message": "Back soon", "topic": "Standup"}
    assert lk.sent("waiting")[-1][1] == [host.identity]
    assert bo.get("lobby").get_json() == {"state": "waiting", "message": "Back soon"}
    host.do("admit", target=attendee_by_name(app, "Bo"))
    answer = bo.get("lobby").get_json()
    assert answer["state"] == "in" and answer["token"]


def attendee_by_name(app, name) -> str:
    with app.app_context():
        return Attendee.query.filter_by(name=name).one().identity


def test_turned_away_from_the_waiting_room(app, host, guest):
    set_state(app, waiting_room=True)
    bo = guest("Bo")
    host.do("deny", target=attendee_by_name(app, "Bo"))
    assert bo.get("lobby").get_json() == {"state": "denied"}


def test_a_stranger_asking_the_lobby_is_turned_away(app, host):
    stranger = Person(app.test_client(), host.code)
    assert stranger.get("lobby").get_json() == {"state": "denied"}


def test_a_locked_meeting(app, host, guest, meeting):
    set_state(app, locked=True)
    resp = guest(join=False).join("Bo", meeting["passcode"])
    assert resp.status_code == 403 and "locked" in resp.get_json()["error"]


def test_a_full_meeting(app, host, guest, meeting):
    set_state(app, max_participants=1)
    resp = guest(join=False).join("Bo", meeting["passcode"])
    assert resp.status_code == 403 and resp.get_json() == {"error": "This meeting is full."}


def test_coming_back_after_a_reload_skips_the_waiting_room(app, host, guest, meeting):
    bo = guest("Bo")
    set_state(app, waiting_room=True, locked=True)
    again = bo.join("Bo again", meeting["passcode"])
    assert again.get_json()["state"] == "in"
    assert attendee(app, bo.identity).name == "Bo again"


def test_someone_removed_cannot_come_back(app, host, guest, meeting):
    bo = guest("Bo")
    host.do("remove", target=bo.identity)
    resp = bo.join("Bo", meeting["passcode"])
    assert resp.status_code == 403 and "removed" in resp.get_json()["error"]


def test_an_unreachable_media_server(app, guest, lk):
    lk.failing.add("CreateRoom")
    resp = guest(join=False).join("Bo", app_meeting_passcode(app))
    assert resp.status_code == 503 and "Try again" in resp.get_json()["error"]


def app_meeting_passcode(app) -> str:
    with app.app_context():
        from room.meeting_models import Meeting

        return Meeting.query.filter_by(kind="instant").one().passcode


def test_a_fresh_token(app, host):
    resp = host.get("token")
    assert resp.status_code == 200 and resp.get_json()["identity"] == host.identity


def test_calls_from_someone_not_in_the_meeting(app, host):
    stranger = Person(app.test_client(), host.code)
    resp = stranger.get("token")
    assert resp.status_code == 403 and resp.get_json() == {"error": "You are not in this meeting."}


def test_calls_after_the_meeting_ended(app, host):
    host.do("end")
    resp = host.get("token")
    assert resp.status_code == 410 and resp.get_json() == {"error": "This meeting has ended."}


def test_presence_counts_the_time_in_the_meeting(app, host):
    with app.app_context():
        att = Attendee.query.filter_by(identity=host.identity).one()
        from datetime import timedelta

        att.joined_at = att.joined_at - timedelta(minutes=3)
        db.session.commit()
    # A beacon: a form post, the token in a field.
    host.client.post(f"/api/m/{host.code}/presence", data={"here": "0", "_csrf": host.token})
    att = attendee(app, host.identity)
    assert att.status == "left" and 179 <= att.seconds <= 181 and att.left_at is not None
    # Back again: in, and the peak counted.
    host.api("presence", {"here": True})
    assert attendee(app, host.identity).status == "in"


def test_a_host_joining_from_a_second_browser_is_the_same_person(app, client, host):
    other = Person(app.test_client(), host.code)
    from .conftest_tokens import token_for

    other.client.post(
        "/login",
        data={"_csrf": token_for(other.client), "username": "admin@example.com", "password": "password1"},
    )
    other.token = token_for(other.client)
    assert other.join("Ada on the phone").get_json()["identity"] == host.identity
    assert attendee(app, host.identity).name == "Ada on the phone"
