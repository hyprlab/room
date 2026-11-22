"""The response headers every answer carries, and the health check."""

import pytest

SECURITY_HEADERS = {
    "X-Content-Type-Options": "nosniff",
    "X-Frame-Options": "DENY",
    "Referrer-Policy": "same-origin",
    "Permissions-Policy": "camera=(self), microphone=(self), display-capture=(self), fullscreen=(self), "
    "picture-in-picture=(self), geolocation=()",
}


@pytest.mark.parametrize("url", ["/setup", "/healthz", "/static/img/favicon.png"])
def test_every_response_carries_the_security_headers(client, url):
    resp = client.get(url)
    for name, value in SECURITY_HEADERS.items():
        assert resp.headers[name] == value


def test_only_html_is_no_store(client, csrf, admin):
    assert client.get("/").headers["Cache-Control"] == "no-store"
    assert client.get("/meetings").headers["Cache-Control"] == "no-store"
    assert "no-store" not in client.get("/healthz").headers.get("Cache-Control", "")
    meeting = client.get("/meetings/0.json", headers={"Accept": "application/json"})
    assert "no-store" not in meeting.headers.get("Cache-Control", "")
    assert "no-store" not in client.get("/static/img/favicon.png").headers.get("Cache-Control", "")


def test_health_reports_the_version(client):
    from room import __version__

    assert client.get("/healthz").get_json() == {"ok": True, "version": __version__}


def test_health_fails_when_the_database_does(client, monkeypatch):
    from room.models import db

    def broken(*a, **k):
        raise RuntimeError("database gone")

    monkeypatch.setattr(db.session, "execute", broken)
    resp = client.get("/healthz")
    assert resp.status_code == 503 and resp.get_json() == {"ok": False}
