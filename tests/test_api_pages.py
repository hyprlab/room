"""The apps' meeting page and report: what the web app's pages show."""


def test_a_meeting_page_lists_its_sessions(signed_in, host, lk):
    host.do("end")
    sessions = signed_in.get("/api/v1/meetings?tab=previous").get_json()["sessions"]
    data = signed_in.get(f"/api/v1/meetings/{sessions[0]['meetingId']}").get_json()
    assert data["meeting"]["topic"] == "Standup"
    assert data["past"][0]["id"] == sessions[0]["id"] and data["past"][0]["running"] is False


def test_a_report_has_the_attendance(signed_in, host, lk):
    host.do("end")
    session_id = signed_in.get("/api/v1/meetings?tab=previous").get_json()["sessions"][0]["id"]
    data = signed_in.get(f"/api/v1/sessions/{session_id}").get_json()
    assert data["session"]["topic"] == "Standup" and data["session"]["pretty"]
    assert data["people"][0]["role"] == "Host"
    assert data["csv"] == f"/reports/{session_id}/attendance.csv"
    assert data["polls"] == [] and data["recordings"] == []


def test_someone_elses_meeting_is_not_found(signed_in, app):
    assert signed_in.get("/api/v1/meetings/99999").status_code == 404
    assert signed_in.get("/api/v1/sessions/99999").status_code == 404


def test_the_sign_in_list_needs_no_account(app_client, signed_in):
    signed_in.post(
        "/meetings", {"topic": "Town hall", "start": "2099-01-01T09:00", "options": {"on_sign_in": True}}
    )
    signed_in.post("/api/v1/sign-out")
    assert signed_in.get("/api/v1/listed").get_json() == {"meetings": []}  # 2099 is beyond 14 days


def test_a_listed_meeting_shows(app, app_client, signed_in):
    from datetime import datetime, timedelta

    soon = (datetime.now() + timedelta(days=2)).strftime("%Y-%m-%dT%H:%M")
    signed_in.post("/meetings", {"topic": "Town hall", "start": soon, "options": {"on_sign_in": True}})
    found = app_client.get("/api/v1/listed").get_json()["meetings"]
    assert [m["topic"] for m in found] == ["Town hall"] and found[0]["live"] is False
