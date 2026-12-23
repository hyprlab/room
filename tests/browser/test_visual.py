"""The visual baseline: every page, and every settings section, on the
desktop and a phone. See visual.py for the comparison.

The data is fixed, dates included, so the pages look the same on every run.
Masked: the version, which changes with each release, and
any paragraph with <code> in it, which is drawn in the system's monospace
font. Run with tools/browser-tests.sh: the baselines hold the fonts of CI's
container, so anywhere else these tests are skipped.
"""

import sqlite3
from contextlib import closing

import pytest
from playwright.sync_api import expect

from .conftest import DESKTOP, PHONE, Api, Server
from .visual import compare, needs_ci_fonts
from .visual_data import FIXED, MEETINGS

# Between the breakpoints: 820px is past 1060 and 900, 640px past 700 too
# but not 560, so a media query applied out of order shows up here.
TABLET = {"width": 820, "height": 1000}
SMALL = {"width": 640, "height": 900}
# Masked: what changes with each release or each run (the version, also in
# About's What's new button, links that carry the test server's port, the
# schedule form's suggested passcode, the Add user form's suggested
# password), and paragraphs drawn in the system's monospace font. The
# browser's clock is fixed instead.
MASKS = [
    ".settings-nav-version",
    ".about-version",
    '.about-links a[href$="/releases"]',
    "p:has(code)",
    ".facts-link",
    "#sf-passcode",
    "#au-password",
    ".home-personal",
]
# A mask hides its box but not the box's size, and a release changes the
# version's width: pin it so a release looks alike.
STEADY = """
.about-version { width: 140px; }
.about-links a[href$="/releases"] { width: 220px; overflow: hidden; }
"""
SECTIONS = ["account", "meetings", "av", "shortcuts", "general", "users", "security", "email", "about"]


@pytest.fixture(scope="module")
def shots_server(tmp_path_factory):
    """One instance with fixed data for every shot in this module."""
    with Server(tmp_path_factory.mktemp("visual")) as server:
        admin = Api(server).setup()
        admin.post("/admin/users", {"username": "bob@example.com", "password": "password1", "name": "Bob"})
        for topic, start, recurrence, agenda in MEETINGS:
            admin.meeting(topic, start=start, timezone="UTC", recurrence=recurrence, agenda=agenda)
        admin.post("/meetings", {"topic": "Office hours", "anytime": True})
        admin.post("/meetings/personal")
        with closing(sqlite3.connect(server.data_dir / "room.db")) as db:
            for statement in FIXED:
                db.execute(statement)
            db.commit()
        bob = Api(server).login("bob@example.com", "password1")
        yield server, {"admin": admin, "bob": bob}


@pytest.fixture(scope="module")
def fresh_server(tmp_path_factory):
    with Server(tmp_path_factory.mktemp("fresh")) as server:
        yield server


SHOTS = {}


def shot(name, viewport=DESKTOP, user="admin", fresh=False):
    def register(scene):
        SHOTS[name] = (viewport, user, fresh, scene)
        return scene

    return register


def open_settings(page, section, phone=False):
    if phone:
        page.get_by_role("button", name="Open menu").click()
    page.locator(".sidebar-foot").get_by_role("button", name="Settings").click()
    if section:
        page.locator(f'.settings-navitem[data-section="{section}"]').click()
        expect(page.locator(f'.settings-pane[data-pane="{section}"]')).to_be_visible()


# ———— pages ————


@shot("login", user=None)
def _login(page):
    page.goto("/login")


@shot("register", user=None)
def _register(page):
    page.goto("/register")


@shot("setup-welcome", user=None, fresh=True)
def _setup(page):
    page.goto("/setup")


@shot("setup-account", user=None, fresh=True)
def _setup_account(page):
    page.goto("/setup")
    page.get_by_role("button", name="Get started").click()
    page.locator("#wiz-name").blur()


@shot("error-404")
def _error(page):
    page.goto("/no-such-page")


@shot("home")
def _home(page):
    page.goto("/")


@shot("home-empty", user="bob")
def _home_empty(page):
    page.goto("/")


@shot("meetings")
def _meetings(page):
    page.goto("/meetings")


@shot("meetings-anytime")
def _anytime(page):
    page.goto("/meetings?tab=anytime")


@shot("meetings-previous")
def _previous(page):
    page.goto("/meetings?tab=previous")


@shot("meetings-personal")
def _personal(page):
    page.goto("/meetings?tab=personal")


@shot("meeting")
def _meeting(page):
    page.goto("/meetings/1")


@shot("report")
def _report(page):
    page.goto("/reports/1")


@shot("recordings")
def _recordings(page):
    page.goto("/recordings")


@shot("dashboard")
def _dashboard(page):
    page.goto("/dashboard")


@shot("schedule-form")
def _schedule(page):
    page.goto("/")
    page.locator(".topbar").get_by_role("button", name="Schedule a meeting").click()
    page.fill("#sf-topic", "Quarterly review")


@shot("join-form")
def _join(page):
    page.goto("/")
    page.locator(".home-actions").get_by_role("button", name="Join", exact=True).click()


for _section in SECTIONS:

    @shot(f"settings-{_section}")
    def _settings(page, section=_section):
        page.goto("/")
        open_settings(page, section)


# ———— phones ————


@shot("phone-login", viewport=PHONE, user=None)
def _phone_login(page):
    page.goto("/login")


@shot("phone-home", viewport=PHONE)
def _phone_home(page):
    page.goto("/")


@shot("phone-meetings", viewport=PHONE)
def _phone_meetings(page):
    page.goto("/meetings")


@shot("phone-report", viewport=PHONE)
def _phone_report(page):
    page.goto("/reports/1")


@shot("phone-drawer", viewport=PHONE)
def _phone_drawer(page):
    page.goto("/")
    page.get_by_role("button", name="Open menu").click()


@shot("phone-schedule-form", viewport=PHONE)
def _phone_schedule(page):
    page.goto("/")
    page.locator(".topbar").get_by_role("button", name="Schedule a meeting").click()


@shot("phone-settings", viewport=PHONE)
def _phone_settings(page):
    page.goto("/")
    open_settings(page, None, phone=True)


for _section in SECTIONS:

    @shot(f"phone-settings-{_section}", viewport=PHONE)
    def _phone_section(page, section=_section):
        page.goto("/")
        open_settings(page, section, phone=True)


# ———— between the breakpoints ————

for _prefix, _viewport in (("tablet", TABLET), ("small", SMALL)):

    @shot(f"{_prefix}-home", viewport=_viewport)
    def _mid_home(page):
        page.goto("/")

    @shot(f"{_prefix}-meetings", viewport=_viewport)
    def _mid_meetings(page):
        page.goto("/meetings")

    @shot(f"{_prefix}-drawer", viewport=_viewport)
    def _mid_drawer(page):
        page.goto("/")
        page.get_by_role("button", name="Open menu").click()

    @shot(f"{_prefix}-settings-users", viewport=_viewport)
    def _mid_users(page):
        page.goto("/")
        open_settings(page, "users", phone=True)


@needs_ci_fonts
@pytest.mark.parametrize("name", list(SHOTS))
def test_looks_unchanged(browser, shots_server, fresh_server, name):
    viewport, user, fresh, scene = SHOTS[name]
    server, sessions = (fresh_server, {}) if fresh else shots_server
    context = browser.new_context(
        base_url=server.url,
        viewport=viewport,
        reduced_motion="reduce",
        locale="en-US",
        timezone_id="UTC",
    )
    context.set_default_timeout(5000)
    context.clock.set_fixed_time("2031-03-01T10:00:00Z")
    errors = []
    try:
        if user:
            context.add_cookies(sessions[user].cookies())
        page = context.new_page()
        page.on("pageerror", lambda err: errors.append(str(err)))
        scene(page)
        page.wait_for_load_state("networkidle")
        page.evaluate("document.fonts.ready")
        page.mouse.move(0, 0)
        png = page.screenshot(
            animations="disabled",
            caret="hide",
            mask=[page.locator(selector) for selector in MASKS],
            style=STEADY,
        )
    finally:
        context.close()
    assert not errors, errors
    compare(png, name)
