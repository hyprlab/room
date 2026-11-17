"""The portal on a phone."""

import re

from playwright.sync_api import expect

from .conftest import PHONE


def test_the_phone_sidebar_is_a_drawer(new_page, api):
    page = new_page(api, viewport=PHONE)
    page.goto("/")
    sidebar, scrim = page.locator("#sidebar"), page.locator(".scrim")
    expect(scrim).to_be_hidden()
    page.get_by_role("button", name="Open menu").click()
    expect(sidebar).to_have_class(re.compile(r"\bis-open\b"))
    expect(scrim).to_be_visible()
    page.get_by_role("button", name="Close menu").click()
    expect(sidebar).not_to_have_class(re.compile(r"\bis-open\b"))
    expect(scrim).to_be_hidden()
    page.get_by_role("button", name="Open menu").click()
    scrim.click(position={"x": 370, "y": 400})
    expect(sidebar).not_to_have_class(re.compile(r"\bis-open\b"))
    # Opening a dialog from the drawer closes it.
    page.get_by_role("button", name="Open menu").click()
    page.locator(".sidebar-foot").get_by_role("button", name="Settings").click()
    expect(page.locator("#settings-modal")).to_be_visible()
    expect(sidebar).not_to_have_class(re.compile(r"\bis-open\b"))


def test_joining_by_id_from_the_drawer(new_page, api, server):
    page = new_page(api, viewport=PHONE)
    page.goto("/")
    page.get_by_role("button", name="Open menu").click()
    page.locator(".side-join input").fill("999 999 9999")
    page.locator(".side-join").get_by_role("button", name="Join").click()
    expect(page).to_have_url(server.url + "/j/9999999999")
