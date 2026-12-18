"""The About section: the kit's, with Room's wordmark, its links and updates."""

import json

import pytest
from playwright.sync_api import expect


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
    expect(pane.locator(".about > .hint").nth(1)).to_have_text(
        "Free software under the GNU AGPL-3.0. Built by Hyprlab."
    )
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
    # Only what the kit's About has: no stack of tiles, no changelog.
    expect(pane.locator(".about")).to_have_count(1)
    expect(pane.locator("canvas, details, .tech-tile")).to_have_count(0)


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
    answer = pane.locator(".about-row #update-status")
    expect(answer).to_have_text("Look for a newer Room on GitHub.")
    # The answer sits beside the button, as the kit's About has it.
    assert answer.bounding_box()["x"] > button.bounding_box()["x"] + button.bounding_box()["width"]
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
