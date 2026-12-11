"""Home's list beside the tiles: the meetings in progress first, the
scheduled ones a click away on the switch over them."""

from playwright.sync_api import expect


def test_home_opens_on_meetings_in_progress(page):
    live, scheduled = page.locator('[data-agenda="live"]'), page.locator('[data-agenda="scheduled"]')
    expect(live).to_contain_text("No meetings in progress")
    expect(scheduled).to_be_hidden()
    page.locator(".agenda-switch").get_by_text("Scheduled").click()
    expect(scheduled).to_contain_text("Next 7 days")
    expect(live).to_be_hidden()
