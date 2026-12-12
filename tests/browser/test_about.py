"""The About section: the app, its stack, its links, updates and the changelog."""

import json
import re
from pathlib import Path

import pytest
from playwright.sync_api import expect

ROOT = Path(__file__).resolve().parent.parent.parent


def about(page):
    page.get_by_role("button", name="Settings").click()
    page.locator('.settings-navitem[data-section="about"]').click()
    pane = page.locator('.settings-pane[data-pane="about"]')
    expect(pane).to_be_visible()
    return pane


def test_the_about_section(page):
    from room import __version__

    pane = about(page)
    expect(pane.get_by_role("img", name="Room")).to_be_visible()
    expect(pane.locator(".about-version")).to_have_text(f"Version {__version__}")
    expect(pane.locator(".about-tagline")).to_have_text("Self-hosted video meetings")
    repo = "https://github.com/hyprlab/room"
    for name, href in {
        "GNU AGPL-3.0": "https://www.gnu.org/licenses/agpl-3.0.html",
        "Hyprlab": "https://hyprlab.co",
        f"What's new in {__version__}": f"{repo}/releases",
        "Source code": repo,
        "Report an issue": f"{repo}/issues",
    }.items():
        link = pane.get_by_role("link", name=name, exact=True)
        expect(link).to_have_attribute("href", href)
        expect(link).to_have_attribute("target", "_blank")
    expect(pane.locator(".tech-tile")).to_have_count(9)
    expect(pane.locator(".tech-tile-name").first).to_have_text("Python")
    icon = pane.locator(".tech-icon").first.evaluate("e => getComputedStyle(e).maskImage")
    assert re.search(r"/static/img/tech/python\.svg\?v=\d+", icon)


def test_the_changelog_renders(page):
    from room import about_docs

    entries = about_docs.changelog()
    pane = about(page)
    releases = pane.locator(".release-list > li")
    expect(releases).to_have_count(len(entries))
    expect(releases.first.locator(".rel-version")).to_have_text(
        re.compile(rf"^{re.escape(entries[0].version)}\s+latest$")
    )
    expect(releases.first.locator(".rel-meta")).to_have_text(entries[0].date_label)
    expect(releases.first.locator(".rel-body li").first).to_be_visible()
    expect(pane.locator(".about-details")).to_have_attribute("open", "")
    pane.locator(".about-summary").click()
    expect(releases.first).to_be_hidden()


def test_the_hero_animates_only_with_motion(new_page, api):
    page = new_page(api)
    page.goto("/")
    pane = about(page)
    assert pane.locator(".about-hero-bg").evaluate("c => c.width") == 200
    page.wait_for_function(
        "document.querySelector('.about-hero-bg').getContext('2d')"
        ".getImageData(100, 60, 1, 1).data[3] === 255"
    )
    still = new_page(api, reduced_motion="reduce")
    still.goto("/")
    about(still)
    still.wait_for_timeout(300)
    assert still.locator(".about-hero-bg").evaluate("c => c.width") == 300


@pytest.mark.parametrize(
    "status, body, says, how",
    [
        (200, {"newer": None}, "Room is up to date.", False),
        (200, {"newer": "9.0.0"}, "Room 9.0.0 is available.", True),
        (400, {"error": "Couldn't get the list."}, "Couldn't get the list.", False),
    ],
)
def test_checking_for_updates(page, status, body, says, how):
    page.route(
        "**/admin/updates",
        lambda route: route.fulfill(status=status, content_type="application/json", body=json.dumps(body)),
    )
    pane = about(page)
    button = pane.get_by_role("button", name="Check for updates")
    expect(pane.locator("#update-status")).to_have_text("Look for a newer Room on GitHub.")
    before = button.bounding_box()
    button.click()
    expect(pane.locator("#update-status")).to_have_text(says)
    expect(pane.locator("#update-how")).to_be_visible(visible=how)
    expect(button).to_be_enabled()
    assert button.bounding_box() == before


def test_only_admins_check_for_updates(new_page, api, server):
    from .conftest import Api

    api.post("/admin/users", {"username": "bob@example.com", "password": "password1"})
    page = new_page(Api(server).login("bob@example.com", "password1"))
    page.goto("/")
    pane = about(page)
    expect(pane.get_by_role("link", name="What's new in")).to_be_visible()
    expect(pane.locator("#update-check")).to_have_count(0)
