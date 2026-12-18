"""The release notes link and Check for updates, in Settings > About.

GitHub is never called: requests.get is replaced by a stand-in.
"""

import pytest
import requests

import room
from room import updates


@pytest.fixture()
def github(monkeypatch):
    """Answer with these tags, or raise; returns the URLs asked for."""

    def answer(tags=(), status=200, error=None):
        asked = []

        def get(url, timeout):
            asked.append(url)
            if error:
                raise error
            resp = requests.Response()
            resp.status_code = status
            resp.json = lambda: [{"tag_name": tag} for tag in tags]
            return resp

        monkeypatch.setattr(updates.requests, "get", get)
        return asked

    return answer


@pytest.mark.parametrize(
    "current, tags, newer",
    [
        ("1.2.0", [], None),
        ("1.2.0", ["v1.2.0", "v1.1.9"], None),
        ("1.2.0", ["v1.9.0", "v1.10.0", "v1.2.0"], "1.10.0"),
        ("1.2.0", ["v1.3.0-beta.1"], None),
        ("1.2.0", ["nightly", "v2"], None),
        ("1.3.0-beta.2", ["v1.3.0-beta.10", "v1.3.0-beta.9"], "1.3.0-beta.10"),
        ("1.3.0-beta.2", ["v1.3.0", "v1.3.0-beta.3"], "1.3.0"),
        ("1.3.0-beta.2", ["v1.2.9"], None),
        ("1.3.0-1", ["v1.3.0-beta"], "1.3.0-beta"),
    ],
)
def test_which_release_is_newer(current, tags, newer):
    assert updates.newer_than(current, tags) == newer


@pytest.mark.parametrize(
    "source, releases",
    [
        ("https://github.com/o/r", "https://github.com/o/r/releases"),
        ("https://github.com/o/r.git", "https://github.com/o/r/releases"),
        ("https://github.com/o/my.app/", "https://github.com/o/my.app/releases"),
        ("https://git.example.com/o/r", None),
        ("", None),
    ],
)
def test_the_releases_page(app, source, releases):
    app.config["SOURCE_URL"] = source
    with app.app_context():
        assert updates.repo_page("releases") == releases


def test_checking(client, csrf, admin, github):
    asked = github(["v999.0.0"])
    assert client.get("/admin/updates").get_json() == {"newer": "999.0.0"}
    assert asked == ["https://api.github.com/repos/hyprlab/room/releases"]
    github([f"v{room.__version__}"])
    assert client.get("/admin/updates").get_json() == {"newer": None}


@pytest.mark.parametrize("failure", [{"error": requests.ConnectionError()}, {"status": 403}])
def test_github_not_answering_is_said_in_words(client, csrf, admin, github, failure):
    github(**failure)
    resp = client.get("/admin/updates")
    assert resp.status_code == 400
    assert resp.get_json()["error"] == "Couldn't get the list of releases from GitHub. Try again later."


def test_about_without_a_github_repository(app, client, csrf, admin, github):
    asked = github(["v999.0.0"])
    app.config["SOURCE_URL"] = "https://git.example.com/o/r"
    html = client.get("/").data.decode()
    assert "Source code" in html and "What's new in" not in html
    assert "Report an issue" not in html and "update-check" not in html
    assert client.get("/admin/updates").status_code == 404
    app.config["SOURCE_URL"] = ""
    assert "Source code" not in client.get("/").data.decode()
    assert asked == []
