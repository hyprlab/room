"""After a meeting: its report and attendance; while meetings run: the
admin dashboard and Home's meetings in progress; and the background pass
that ends abandoned meetings."""

from datetime import timedelta

from room import worker
from room.meeting_models import Attendee, MeetingSession
from room.models import db, utcnow

from .test_chat import say, send_file


def ended_session(app, host, guest) -> int:
    bo = guest("Bo")
    say(bo, "hello all")
    say(bo, "whispered", to=host.identity)
    send_file(bo)
    poll = host.api("polls", {"title": "Lunch", "questions": [{"text": "Pizza?", "options": ["Yes", "No"]}]})
    poll_id = poll.get_json()["poll"]["id"]
    host.api(f"polls/{poll_id}/launch")
    bo.api(f"polls/{poll_id}/vote", {"answers": [[0]]})
    host.api("recording", {"on": True})
    host.api("recording", {"on": False})
    with app.app_context():
        for att in Attendee.query:
            att.joined_at = att.joined_at - timedelta(minutes=30)
        db.session.commit()
    host.do("end")
    with app.app_context():
        return MeetingSession.query.one().id


def test_the_report(app, client, host, guest):
    session_id = ended_session(app, host, guest)
    html = client.get(f"/reports/{session_id}").data.decode()
    assert "Standup" in html and "Attendance CSV" in html
    assert "Bo" in html and "Guest" in html and "30 min" in html
    # Chat and captions are end-to-end encrypted: the report has neither.
    assert "notes.txt" not in html and "end-to-end encrypted" in html
    assert "Pizza?" in html and 'style="width: 100%"' in html
    listed = client.get("/meetings?tab=previous").data.decode()
    assert f"/reports/{session_id}" in listed
    detail = client.get(f"/meetings/{meeting_id(app)}").data.decode()
    assert f"/reports/{session_id}" in detail


def meeting_id(app) -> int:
    with app.app_context():
        return MeetingSession.query.one().meeting_id


def test_the_attendance_csv(app, client, host, guest):
    session_id = ended_session(app, host, guest)
    resp = client.get(f"/reports/{session_id}/attendance.csv")
    lines = resp.data.decode().splitlines()
    assert resp.mimetype == "text/csv" and "attachment" in resp.headers["Content-Disposition"]
    assert lines[0] == "Name,Account,Role,First joined (UTC),Left (UTC),Minutes"
    assert lines[1].startswith("Ada,admin@example.com,host,") and lines[1].endswith(",30.0")
    assert lines[2].startswith("Bo,guest,attendee,")


def test_an_empty_report(app, client, host):
    host.do("end")
    with app.app_context():
        session_id = MeetingSession.query.one().id
    html = client.get(f"/reports/{session_id}").data.decode()
    assert "stays with the people who were there" in html


def test_reports_are_the_hosts(app, host, second_user):
    host.do("end")
    other, _ = second_user
    assert other.get("/reports/1").status_code == 404
    assert other.get("/reports/1/attendance.csv").status_code == 404
    assert "/reports/1" not in other.get("/meetings?tab=previous").data.decode()


def test_the_dashboard(app, client, csrf, host, guest):
    guest("Bo")
    html = client.get("/dashboard").data.decode()
    assert "Live now" in html and "Standup" in html and '<td data-label="People">2</td>' in html
    with app.app_context():
        session_id = MeetingSession.query.one().id
    end = client.post(f"/dashboard/sessions/{session_id}/end", headers={"X-CSRF": csrf})
    assert end.get_json() == {"ok": True}
    assert client.post(f"/dashboard/sessions/{session_id}/end", headers={"X-CSRF": csrf}).status_code == 200
    assert "No meetings running" in client.get("/dashboard").data.decode()
    assert client.post("/dashboard/sessions/99/end", headers={"X-CSRF": csrf}).status_code == 404


def test_the_apps_overview_is_the_dashboard(client, host, guest):
    guest("Bo")
    data = client.get("/api/v1/server").get_json()
    assert data["version"] and data["totals"]["users"] >= 1
    assert [(live["topic"], live["present"]) for live in data["live"]] == [("Standup", 2)]


def test_home_lists_every_meeting_in_progress(client, meeting, host, guest, second_user):
    guest("Bo")
    mine = client.get("/").data.decode()
    assert "In progress · 1" in mine and "Standup" in mine
    assert f"/j/{meeting['code']}?pwd={meeting['passcode']}" in mine
    # Anyone else's lists too, but its Join still asks for the passcode.
    other, _ = second_user
    theirs = other.get("/").data.decode()
    assert "Standup" in theirs and "2 people" in theirs
    assert f'/j/{meeting["code"]}"' in theirs and meeting["passcode"] not in theirs
    live = other.get("/api/v1/home").get_json()["live"]
    assert [(m["topic"], m["present"], m["passcode"], m["mine"]) for m in live] == [("Standup", 2, "", False)]
    assert client.get("/api/v1/home").get_json()["live"][0]["passcode"] == meeting["passcode"]


def test_home_says_when_nothing_is_in_progress(client, meeting):
    assert "No meetings in progress" in client.get("/").data.decode()


def test_the_dashboard_counts_storage(app, client, host):
    send_file(host, b"x" * 2048)
    assert "Shared files" in client.get("/dashboard").data.decode()


# ———— the background pass ————


def age(app, minutes, left=True):
    with app.app_context():
        live = MeetingSession.query.one()
        live.started_at = utcnow() - timedelta(minutes=minutes)
        for att in live.attendees:
            att.created_at = live.started_at
            if left:
                att.status, att.left_at = "left", live.started_at
        db.session.commit()


def ended(app) -> bool:
    with app.app_context():
        return MeetingSession.query.one().ended_at is not None


def test_an_abandoned_meeting_is_ended(app, host):
    age(app, 30)
    worker.run_once(app)
    assert ended(app)


def test_a_meeting_with_people_in_it_carries_on(app, host):
    age(app, 30, left=False)
    worker.run_once(app)
    assert not ended(app)


def test_a_new_or_recently_left_meeting_carries_on(app, host):
    age(app, 5)
    worker.run_once(app)
    assert not ended(app)
