"""Dialogs: closing from the backdrop, and coming back after a reload."""

import json
from datetime import datetime, timedelta

from playwright.sync_api import expect

from .conftest import SHORT, scroll_partway, wait_for_reload

SOON = (datetime.now() + timedelta(days=1)).strftime("%Y-%m-%dT%H:%M")


def open_form(page):
    page.locator(".topbar").get_by_role("button", name="Schedule a meeting").click()
    expect(page.locator("#schedule-modal")).to_be_visible()


def test_a_backdrop_click_closes_a_modal(page):
    open_form(page)
    page.mouse.click(15, 15)
    expect(page.locator("#schedule-modal")).to_be_hidden()


def test_a_click_inside_does_not(page):
    open_form(page)
    page.locator("#schedule-modal .modal-head h3").click()
    box = page.locator("#schedule-modal").bounding_box()
    page.mouse.click(box["x"] + 3, box["y"] + box["height"] - 3)
    expect(page.locator("#schedule-modal")).to_be_visible()


def test_a_drag_from_inside_to_outside_does_not(page):
    open_form(page)
    box = page.locator("#sf-topic").bounding_box()
    page.mouse.move(box["x"] + 5, box["y"] + 5)
    page.mouse.down()
    page.mouse.move(10, 10, steps=5)
    page.mouse.up()
    expect(page.locator("#schedule-modal")).to_be_visible()


def test_a_drag_from_outside_to_inside_does_not(page):
    open_form(page)
    box = page.locator("#sf-topic").bounding_box()
    page.mouse.move(10, 10)
    page.mouse.down()
    page.mouse.move(box["x"] + 5, box["y"] + 5, steps=5)
    page.mouse.up()
    expect(page.locator("#schedule-modal")).to_be_visible()


def test_the_page_behind_a_dialog_does_not_scroll(page, api):
    for n in range(30):
        api.meeting(f"Meeting {n}", start=SOON, timezone="UTC")
    page.goto("/meetings")
    page.mouse.wheel(0, 300)
    page.wait_for_function("window.scrollY >= 300")
    open_form(page)
    page.mouse.move(15, 400)
    page.mouse.wheel(0, 600)
    page.wait_for_timeout(200)
    assert page.evaluate("window.scrollY") == 300
    page.keyboard.press("Escape")
    assert page.evaluate("window.scrollY") == 300


# ———— coming back after a reload ————


def test_settings_come_back_with_their_section_and_scroll(new_page, api):
    page = new_page(api, viewport=SHORT)
    page.goto("/")
    page.locator(".sidebar-foot").get_by_role("button", name="Settings").click()
    page.locator('.settings-navitem[data-section="av"]').click()
    scrolled = scroll_partway(page.locator('.settings-pane[data-pane="av"]'))
    page.reload()
    expect(page.locator("#settings-modal")).to_be_visible()
    expect(page.locator("#settings-section-title")).to_have_text("Audio & video")
    page.wait_for_function(f"document.querySelector('.settings-pane.is-active').scrollTop === {scrolled}")


def test_a_draft_comes_back(page):
    open_form(page)
    page.fill("#sf-topic", "Half written")
    page.fill("#sf-agenda", "Some notes")
    page.fill("#sf-start", "2031-02-03T10:30")
    page.reload()
    expect(page.locator("#schedule-modal")).to_be_visible()
    expect(page.locator("#schedule-title")).to_have_text("Schedule a meeting")
    expect(page.locator("#sf-topic")).to_have_value("Half written")
    expect(page.locator("#sf-agenda")).to_have_value("Some notes")
    expect(page.locator("#sf-start")).to_have_value("2031-02-03T10:30")


def test_an_edit_in_progress_comes_back_and_saves(page, api):
    meeting = api.meeting("Original", start=SOON, timezone="UTC")
    page.goto("/meetings")
    page.locator(f'[data-edit-meeting="{meeting["id"]}"]').first.click()
    expect(page.locator("#schedule-title")).to_have_text("Edit meeting")
    expect(page.locator("#sf-topic")).to_have_value("Original")
    page.fill("#sf-topic", "Changed")
    page.reload()
    expect(page.locator("#schedule-title")).to_have_text("Edit meeting")
    expect(page.locator("#sf-topic")).to_have_value("Changed")
    expect(page.locator("#sf-id")).to_have_value(str(meeting["id"]))
    wait_for_reload(page, lambda: page.locator("#schedule-modal").get_by_role("button", name="Save").click())
    expect(page.locator(".mrow-title")).to_have_text(["Changed"])
    expect(page.locator("#schedule-modal")).to_be_hidden()


def test_only_a_reload_brings_a_dialog_back(page, server):
    page.locator(".sidebar-foot").get_by_role("button", name="Settings").click()
    expect(page.locator("#settings-modal")).to_be_visible()
    page.goto(server.url + "/")
    page.wait_for_timeout(300)
    expect(page.locator("#settings-modal")).to_be_hidden()


def test_a_closed_dialog_does_not_come_back(page):
    open_form(page)
    page.keyboard.press("Escape")
    page.reload()
    page.wait_for_timeout(300)
    expect(page.locator("#schedule-modal")).to_be_hidden()


def test_a_scheduled_meeting_closes_its_form_before_the_reload(page):
    open_form(page)
    page.fill("#sf-topic", "Saved")
    wait_for_reload(page, lambda: page.locator("#schedule-modal").get_by_role("button", name="Save").click())
    page.wait_for_timeout(300)
    expect(page.locator("#schedule-modal")).to_be_hidden()
    expect(page.locator("#toast")).to_have_text("Meeting scheduled")
    expect(page.locator(".mrow-title")).to_have_text(["Saved"])


EXTRA_DIALOG = """
new MutationObserver(function (records, observer) {
  if (!document.body) return;
  observer.disconnect();
  var d = document.createElement("dialog");
  d.id = "extra-dialog";
  d.className = "modal";
  d.innerHTML = '<p>Nothing to remember</p>';
  document.body.appendChild(d);
}).observe(document, { childList: true, subtree: true });
"""


def test_a_dialog_with_nothing_to_remember_comes_back(page):
    page.add_init_script(EXTRA_DIALOG)
    page.reload()
    page.evaluate("document.getElementById('extra-dialog').showModal()")
    page.reload()
    expect(page.locator("#extra-dialog")).to_be_visible()


def test_restore_off_keeps_a_dialog_from_coming_back(page):
    page.evaluate("document.getElementById('join-modal').setAttribute('data-restore', 'off')")
    page.locator(".home-actions").get_by_role("button", name="Join", exact=True).click()
    page.locator("#join-modal input").fill("123")
    page.reload()
    page.wait_for_timeout(300)
    expect(page.locator("#join-modal")).to_be_hidden()


PLANT = """
(function () {
  var planted = sessionStorage.getItem("test-plant");
  if (planted) {
    sessionStorage.removeItem("test-plant");
    sessionStorage.setItem("app-dialog", planted);
  }
})();
"""
MARK_OFF = """
new MutationObserver(function () {
  var d = document.getElementById("join-modal");
  if (d) d.setAttribute("data-restore", "off");
}).observe(document, { childList: true, subtree: true });
"""


def test_restore_off_is_honored_on_the_way_back_too(page):
    """A remembered dialog marked data-restore="off" by the time the page
    loads stays closed."""
    remembered = json.dumps({"id": "join-modal", "path": "/", "state": None})
    page.add_init_script(PLANT)
    page.evaluate("s => sessionStorage.setItem('test-plant', s)", remembered)
    page.reload()
    expect(page.locator("#join-modal")).to_be_visible()  # the control: it does come back
    page.keyboard.press("Escape")
    page.add_init_script(MARK_OFF)
    page.evaluate("s => sessionStorage.setItem('test-plant', s)", remembered)
    page.reload()
    page.wait_for_timeout(300)
    expect(page.locator("#join-modal")).to_be_hidden()


def test_a_meeting_with_no_set_time_is_created_without_one(page):
    page.goto("/")
    page.locator("[data-create-meeting]").click()
    expect(page.locator("#schedule-title")).to_have_text("Create a meeting")
    expect(page.locator("#sf-anytime")).to_be_checked()
    expect(page.locator("#sf-start")).to_be_hidden()
    page.locator("#sf-anytime").uncheck()
    expect(page.locator("#schedule-title")).to_have_text("Schedule a meeting")
    expect(page.locator("#sf-start")).to_be_visible()
    page.locator("#sf-anytime").check()
    page.fill("#sf-topic", "Office hours")
    wait_for_reload(page, lambda: page.locator("#schedule-modal").get_by_role("button", name="Save").click())
    expect(page.locator(".home-agenda .mrow-title")).to_have_text(["Office hours"])
    expect(page.locator(".home-agenda .mrow-time")).to_have_text(["Any time"])
