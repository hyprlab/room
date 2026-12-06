"""A theater: a meeting for watching something together. It is made from
Home or the schedule form, starts as an audience (muted, cameras off, only
hosts show something), and its sessions carry "theater" to every browser."""

import json
from datetime import datetime, timedelta

from room.meeting_models import Meeting
from room.models import db
from room.sessions import metadata, start

SOON = (datetime.now() + timedelta(days=2)).strftime("%Y-%m-%dT%H:%M")


def test_a_new_theater_starts_as_an_audience(client, post, admin):
    m = post("/meetings", {"instant": True, "theater": True}).get_json()["meeting"]
    assert m["theater"] is True and m["topic"] == "Ada's Theater" and m["kind"] == "instant"
    options = m["options"]
    assert (options["mute_on_entry"], options["participant_video"], options["share"]) == (True, False, "host")
    page = client.get(f"/j/{m['code']}").data.decode()
    assert "Theater · Meeting ID" in page and "Open the theater" in page
    config = json.loads(page.split('id="meeting-config">')[1].split("</script>")[0])
    assert config["theater"] is True


def test_a_meeting_is_not_a_theater(client, post, admin):
    m = post("/meetings", {"instant": True}).get_json()["meeting"]
    assert m["theater"] is False and m["topic"] == "Ada's Meeting"
    assert "Start meeting" in client.get(f"/j/{m['code']}").data.decode()


def test_the_schedule_form_makes_one_and_names_it(client, post, admin):
    m = post(
        "/meetings", {"topic": "", "start": SOON, "timezone": "UTC", "options": {"theater": True}}
    ).get_json()["meeting"]
    assert m["theater"] is True and m["topic"] == "Ada's Theater"
    listed = client.get("/meetings").data.decode()
    assert "Theater" in listed
    detail = client.get(f"/meetings/{m['id']}").data.decode()
    assert "Scheduled theater" in detail


def test_home_offers_one(client, admin):
    home = client.get("/").data.decode()
    assert "New theater" in home and 'data-new-meeting="theater"' in home and "data-schedule-theater" in home


def test_an_account_never_makes_every_meeting_a_theater(client, post, admin):
    assert post("/settings", {"defaults": {"theater": True, "mute_on_entry": True}}).status_code == 200
    m = post("/meetings", {"instant": True}).get_json()["meeting"]
    assert m["theater"] is False and m["options"]["mute_on_entry"] is True


def test_its_sessions_tell_every_browser(app, post, admin):
    m = post("/meetings", {"instant": True, "theater": True}).get_json()["meeting"]
    with app.app_context():
        live = start(db.session.get(Meeting, m["id"]), by_host=True)
        assert metadata(live)["state"]["theater"] is True
