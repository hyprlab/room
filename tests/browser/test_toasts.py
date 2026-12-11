"""Toasts: confirmations, errors, and where they appear."""

import json
import re
from datetime import datetime, timedelta

from playwright.sync_api import expect


def section(page, name):
    page.get_by_role("button", name="Settings").click()
    page.locator(f'.settings-navitem[data-section="{name}"]').click()


def toggle_hd(page):
    section(page, "av")
    page.locator('[data-pref="hd"]').click()


def test_a_confirmation_appears_and_leaves(page):
    toggle_hd(page)
    toast = page.locator("#toast")
    expect(toast).to_have_text("Preference saved")
    expect(toast).to_have_attribute("role", "status")
    expect(toast).not_to_have_class(re.compile(r"toast--error"))
    expect(toast).to_be_hidden(timeout=4000)


def test_a_toast_raised_in_a_dialog_shows_inside_it(page):
    toggle_hd(page)
    expect(page.locator("#toast")).to_be_visible()
    assert page.evaluate("document.getElementById('toast').parentNode.id") == "settings-modal"


def test_a_toast_outside_dialogs_lives_in_the_body(page, api):
    soon = (datetime.now() + timedelta(days=1)).strftime("%Y-%m-%dT%H:%M")
    meeting = api.meeting("Doomed", start=soon, timezone="UTC")
    page.reload()
    page.route(
        f"**/meetings/{meeting['id']}/delete",
        lambda route: route.fulfill(
            status=400, content_type="application/json", body=json.dumps({"error": "Refused."})
        ),
    )
    page.locator(".agenda-switch").get_by_text("Scheduled").click()
    page.locator(f'[data-delete-meeting="{meeting["id"]}"]').click()
    expect(page.locator("#toast")).to_have_text("Refused.")
    assert page.evaluate("document.getElementById('toast').parentNode.tagName") == "BODY"


def test_an_error_is_red_and_says_what_happened(page):
    page.route(
        "**/settings",
        lambda route: route.fulfill(
            status=500,
            content_type="application/json",
            body=json.dumps({"error": "Something went wrong on the server."}),
        ),
    )
    toggle_hd(page)
    toast = page.locator("#toast")
    expect(toast).to_have_text("Something went wrong on the server.")
    expect(toast).to_have_class(re.compile(r"\btoast--error\b"))


def test_an_error_without_a_body_still_says_something(page):
    page.route("**/settings", lambda route: route.fulfill(status=502, body="Bad gateway"))
    toggle_hd(page)
    expect(page.locator("#toast")).to_have_text("Something went wrong.")


def test_a_new_toast_replaces_the_last(page):
    toggle_hd(page)
    expect(page.locator("#toast")).to_have_text("Preference saved")
    page.locator('.settings-navitem[data-section="account"]').click()
    page.get_by_role("button", name="New key").click()
    expect(page.locator("#toast")).to_have_text("New host key made")
    expect(page.locator(".toast")).to_have_count(1)


def test_a_toast_survives_the_reload_it_asked_for(page):
    page.locator(".topbar").get_by_role("button", name="Schedule a meeting").click()
    page.fill("#sf-topic", "Made")
    with page.expect_navigation(wait_until="load"):
        page.locator("#schedule-modal").get_by_role("button", name="Save").click()
    expect(page.locator("#toast")).to_have_text("Meeting scheduled")
    page.reload()
    page.wait_for_timeout(400)
    expect(page.locator("#toast")).to_be_hidden()
