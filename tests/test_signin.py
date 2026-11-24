"""The sign-in page's meetings: only those their host chose to show there,
scheduled, still to come within two weeks, soonest first, never a passcode."""

from datetime import UTC, datetime, timedelta

from room.meetings import on_sign_in


def at(**delta) -> str:
    return (datetime.now(UTC) + timedelta(**delta)).strftime("%Y-%m-%dT%H:%M")


def schedule(post, topic, start, **options) -> dict:
    body = {"topic": topic, "start": start, "timezone": "UTC", "options": options}
    return post("/meetings", body).get_json()["meeting"]


def test_only_the_meetings_shown_there_are_listed(app, post, admin):
    shown = schedule(post, "Town hall", at(hours=3), on_sign_in=True)
    schedule(post, "Private sync", at(hours=2))
    schedule(post, "Far off", at(days=20), on_sign_in=True)
    gone = schedule(post, "Cancelled", at(hours=4), on_sign_in=True)
    post("/meetings", {"topic": "Drop-in", "anytime": True, "options": {"on_sign_in": True}})
    post(f"/meetings/{gone['id']}/delete")

    page = app.test_client().get("/login").data.decode()
    assert "Town hall" in page and f'href="/j/{shown["code"]}"' in page
    assert shown["passcode"] not in page
    for hidden in ("Private sync", "Far off", "Cancelled", "Drop-in"):
        assert hidden not in page
    assert "Town hall" in app.test_client().get("/register").data.decode()


def test_soonest_first_and_six_at_most(app, post, admin):
    for i in range(8):
        schedule(post, f"Meeting {i}", at(hours=8 - i), on_sign_in=True)
    with app.test_request_context():
        assert [m.topic for m, _ in on_sign_in()] == [f"Meeting {i}" for i in (7, 6, 5, 4, 3, 2)]


def test_with_none_shown_the_panel_says_so(app, post, admin):
    schedule(post, "Private sync", at(hours=2))
    page = app.test_client().get("/login").data.decode()
    assert "Nothing to show here yet." in page and "Private sync" not in page


def test_the_host_chooses_it_when_scheduling(client, post, admin):
    assert "Show on the sign-in page" in client.get("/").data.decode()
    m = schedule(post, "Town hall", at(hours=3), on_sign_in=True)
    assert m["options"]["on_sign_in"] is True
    m = post(f"/meetings/{m['id']}", {**m, "options": {"on_sign_in": False}}).get_json()["meeting"]
    assert m["options"]["on_sign_in"] is False
