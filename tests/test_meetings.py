"""Meetings as a host keeps them: scheduling, editing, deleting with Undo,
the personal room, joining by ID, and the invitation."""

from datetime import datetime, timedelta

import pytest

from room.meeting_models import Meeting
from room.meetings import next_start
from room.models import utcnow

from .fakes import Person

SOON = (datetime.now() + timedelta(days=2)).strftime("%Y-%m-%dT%H:%M")


def schedule(post, **fields):
    return post("/meetings", {"topic": "Review", "start": SOON, "timezone": "UTC", **fields})


def test_scheduling(client, post, admin):
    m = schedule(
        post, agenda="Numbers", duration="45", recurrence="weekly", altHosts=" B@x.io , "
    ).get_json()["meeting"]
    assert (m["topic"], m["agenda"], m["duration"], m["recurrence"], m["kind"]) == (
        "Review",
        "Numbers",
        45,
        "weekly",
        "scheduled",
    )
    assert len(m["code"]) == 10 and len(m["passcode"]) == 8 and m["altHosts"] == "b@x.io"
    assert m["url"].endswith(f"/j/{m['code']}?pwd={m['passcode']}") and m["live"] is False
    assert m["start"].startswith(SOON.replace("T", "T")[:13])
    assert client.get(f"/meetings/{m['id']}.json").get_json()["meeting"]["id"] == m["id"]
    home = client.get("/").data.decode()
    assert "Review" in home and "Weekly" in home


def test_a_start_in_another_timezone_is_kept_in_utc(post, admin):
    m = schedule(post, start="2030-06-01T09:00", timezone="America/New_York").get_json()["meeting"]
    assert m["start"] == "2030-06-01T13:00:00Z" and m["timezone"] == "America/New_York"
    m = schedule(post, start="2030-06-01T09:00+02:00", timezone="Nowhere/Land").get_json()["meeting"]
    assert m["start"] == "2030-06-01T07:00:00Z" and m["timezone"] == "UTC"


@pytest.mark.parametrize(
    "fields, error",
    [
        ({"start": ""}, "Choose when the meeting starts."),
        ({"start": "tomorrow"}, "Enter the start as a date and time."),
        ({"duration": "long"}, "The duration must be a number of minutes."),
        ({"passcode": "has space"}, "Passcodes are up to 10 letters and digits."),
        ({"passcode": "x" * 11}, "Passcodes are up to 10 letters and digits."),
        ({"options": {"chat": "loud"}}, "Chat can't be 'loud'."),
    ],
)
def test_scheduling_is_checked(post, admin, fields, error):
    resp = schedule(post, **fields)
    assert resp.status_code == 400 and resp.get_json() == {"error": error}


def test_defaults_and_bounds(post, admin):
    m = schedule(
        post, topic="  ", duration=1, passcode="", options={"waiting_room": True, "locked": True}
    ).get_json()["meeting"]
    assert m["topic"] == "Ada's Meeting" and m["duration"] == 5 and m["passcode"] == ""
    assert m["options"]["waiting_room"] is True and m["options"]["locked"] is False
    assert m["url"].endswith(f"/j/{m['code']}")
    assert schedule(post, duration=99999).get_json()["meeting"]["duration"] == 1440


def test_editing_and_deleting_with_undo(client, post, admin):
    m = schedule(post).get_json()["meeting"]
    edited = post(f"/meetings/{m['id']}", {"topic": "Retro", "recurrence": "never"}).get_json()["meeting"]
    assert edited["topic"] == "Retro" and edited["recurrence"] == "none"
    assert post(f"/meetings/{m['id']}/delete").get_json() == {"ok": True}
    assert client.get(f"/meetings/{m['id']}.json").status_code == 404
    assert "Retro" not in client.get("/meetings").data.decode()
    assert post(f"/meetings/{m['id']}/restore").get_json() == {"ok": True}
    assert "Retro" in client.get("/meetings").data.decode()


def test_someone_elses_meeting_cannot_be_restored(app, post, admin, second_user):
    m = schedule(post).get_json()["meeting"]
    other, token = second_user
    assert other.post(f"/meetings/{m['id']}/restore", headers={"X-CSRF": token}).status_code == 404
    assert post("/meetings/999/restore").status_code == 404


def test_an_admin_sees_every_meeting(post, admin, second_user):
    other, token = second_user
    theirs = other.post("/meetings", json={"instant": True}, headers={"X-CSRF": token}).get_json()["meeting"]
    assert post(f"/meetings/{theirs['id']}", {"topic": "Moderated"}).status_code == 200


def test_an_alternative_host_sees_and_starts_the_meeting(app, post, admin, second_user):
    m = schedule(post, altHosts="other@example.com").get_json()["meeting"]
    other, token = second_user
    assert "Review" in other.get("/meetings").data.decode()
    assert other.get(f"/meetings/{m['id']}.json").status_code == 200
    joined = other.post(f"/api/m/{m['code']}/join", json={"name": "Bo", "e2ee": 1}, headers={"X-CSRF": token})
    assert joined.get_json()["state"] == "in"


def test_the_personal_room(client, post, admin):
    first = post("/meetings/personal").get_json()["meeting"]
    assert (
        first["kind"] == "personal" and post("/meetings/personal").get_json()["meeting"]["id"] == first["id"]
    )
    assert post(f"/meetings/{first['id']}/delete").get_json() == {
        "error": "The personal room can't be deleted."
    }
    page = client.get("/meetings?tab=personal").data.decode()
    assert "Personal Meeting Room" in page and "Host key" in page


@pytest.mark.parametrize(
    "code, location",
    [
        ("123 456 7890", "/j/1234567890"),
        ("https://meet.example/j/1234567890?pwd=abc", "/j/1234567890?pwd=abc"),
        ("nothing", "/"),
    ],
)
def test_joining_by_id_or_link(client, admin, code, location):
    resp = client.get("/join", query_string={"code": code})
    assert resp.status_code == 302 and resp.headers["Location"] == location


def test_the_join_form_keeps_a_separate_passcode(client, admin):
    resp = client.get("/join?code=1234567890&pwd=x1")
    assert resp.headers["Location"] == "/j/1234567890?pwd=x1"


# ———— repeating meetings ————


def at(meeting_start, recurrence, duration=60) -> Meeting:
    return Meeting(start_at=meeting_start, recurrence=recurrence, duration=duration)


def test_the_next_time_a_meeting_starts():
    now = datetime(2030, 3, 10, 12, 0)
    assert next_start(at(None, "daily"), now) is None
    assert next_start(at(datetime(2030, 1, 1, 9), "none"), now) == datetime(2030, 1, 1, 9)
    assert next_start(at(datetime(2030, 3, 1, 9), "daily"), now) == datetime(2030, 3, 11, 9)
    assert next_start(at(datetime(2030, 3, 1, 11, 30), "daily"), now) == datetime(2030, 3, 10, 11, 30)
    assert next_start(at(datetime(2030, 3, 2, 9), "weekly"), now) == datetime(2030, 3, 16, 9)
    assert next_start(at(datetime(2030, 1, 31, 9), "monthly"), now) == datetime(2030, 3, 31, 9)
    assert next_start(at(datetime(2030, 1, 31, 9), "monthly"), datetime(2030, 2, 10)) == datetime(
        2030, 2, 28, 9
    )
    assert next_start(at(datetime(2029, 11, 15, 9), "monthly"), now) == datetime(2030, 3, 15, 9)


def test_past_meetings_leave_the_upcoming_list(app, client, post, admin):
    m = schedule(post).get_json()["meeting"]
    with app.app_context():
        from room.models import db

        row = db.session.get(Meeting, m["id"])
        row.start_at = utcnow() - timedelta(days=1)
        db.session.commit()
    assert "Review" not in client.get("/meetings").data.decode()


def test_home_shows_the_next_week_only(client, post, admin):
    schedule(post, topic="Far off", start=(datetime.now() + timedelta(days=20)).strftime("%Y-%m-%dT%H:%M"))
    assert "Far off" not in client.get("/").data.decode()
    assert "Far off" in client.get("/meetings?tab=nonsense").data.decode()
    assert "No meetings scheduled" in client.get("/").data.decode()


# ———— the invitation ————


def test_the_invitation_text(client, post, admin):
    m = schedule(post, start="2030-06-01T09:00", timezone="Europe/Paris", recurrence="daily").get_json()[
        "meeting"
    ]
    text = client.get(f"/meetings/{m['id']}/invitation").data.decode()
    assert text.startswith("Ada is inviting you to a Room meeting.")
    assert "Time: Jun 1, 2030 9:00 AM Europe/Paris" in text and "Repeats: daily" in text
    assert m["url"] in text and f"Passcode: {m['passcode']}" in text


def test_the_calendar_file(client, post, admin):
    m = schedule(post, topic="Plan; review, all", start="2030-06-01T09:00", recurrence="monthly").get_json()[
        "meeting"
    ]
    resp = client.get(f"/meetings/{m['id']}/calendar.ics")
    text = resp.data.decode()
    assert resp.mimetype == "text/calendar" and "attachment" in resp.headers["Content-Disposition"]
    assert "DTSTART:20300601T090000Z\r\nDTEND:20300601T100000Z" in text
    assert "SUMMARY:Plan\\; review\\, all" in text and "RRULE:FREQ=MONTHLY" in text


def test_an_instant_meeting_invitation(client, post, admin):
    m = post("/meetings", {"instant": True}).get_json()["meeting"]
    text = client.get(f"/meetings/{m['id']}/invitation").data.decode()
    assert "Time:" not in text and f"Meeting ID: {m['pretty']}" in text
    ics = client.get(f"/meetings/{m['id']}/calendar.ics").data.decode()
    assert "RRULE" not in ics and "DTSTART:" in ics


def test_the_meeting_page(client, post, admin):
    m = schedule(post, agenda="Bring numbers").get_json()["meeting"]
    html = client.get(f"/meetings/{m['id']}").data.decode()
    assert "Bring numbers" in html and "Add to calendar" in html and 'id="polls-editor"' in html
    assert client.get("/meetings/999").status_code == 404


def test_an_invitation_without_a_passcode_or_repeats(client, post, admin):
    m = schedule(post, passcode="").get_json()["meeting"]
    text = client.get(f"/meetings/{m['id']}/invitation").data.decode()
    assert "Passcode" not in text and "Repeats" not in text and "Time:" in text


def test_a_meeting_with_no_set_time(client, post, admin):
    body = {"topic": "Office hours", "anytime": True, "start": SOON, "recurrence": "weekly"}
    m = post("/meetings", body).get_json()["meeting"]
    assert (m["kind"], m["start"], m["recurrence"]) == ("anytime", None, "none")
    for page in ("/", "/meetings?tab=anytime", f"/meetings/{m['id']}"):
        assert "Office hours" in client.get(page).data.decode()
    assert "Office hours" not in client.get("/meetings").data.decode()
    assert post(f"/meetings/{m['id']}", {"start": SOON}).get_json()["meeting"]["start"] is None
    refused = post(f"/meetings/{m['id']}", {"anytime": False})
    assert refused.get_json() == {"error": "Choose when the meeting starts."}
    timed = post(f"/meetings/{m['id']}", {"anytime": False, "start": SOON}).get_json()["meeting"]
    assert timed["kind"] == "scheduled" and timed["start"]


def test_the_personal_room_takes_no_time(post, admin):
    room = post("/meetings/personal").get_json()["meeting"]
    m = post(f"/meetings/{room['id']}", {"start": SOON, "anytime": True}).get_json()["meeting"]
    assert (m["kind"], m["start"]) == ("personal", None)


def test_a_meeting_in_progress_offers_join(client, post, admin):
    m = schedule(post).get_json()["meeting"]
    start = f'href="/j/{m["code"]}">'
    assert start + "Start</a>" in client.get("/").data.decode()
    assert Person(client, m["code"]).join("Ada").status_code == 200
    assert start + "Join</a>" in client.get("/").data.decode()
