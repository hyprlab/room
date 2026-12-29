"""The setup wizard, signing in and out, and registration, in the browser."""

from playwright.sync_api import expect

from .conftest import ADMIN, Api


def wizard_account(page):
    step = page.locator('.wiz-step[data-step="1"]')
    expect(step).to_have_class("wiz-step is-active")
    expect(page.locator("#wiz-name")).to_be_focused()
    page.fill("#wiz-email", "not-an-email")
    step.get_by_role("button", name="Continue").click()
    expect(page.locator("#wiz-error-1")).to_have_text("Enter a valid email address.")
    page.fill("#wiz-email", "admin@example.com")
    page.fill("#wiz-password", "short")
    step.get_by_role("button", name="Continue").click()
    expect(page.locator("#wiz-error-1")).to_have_text("Passwords need at least 8 characters.")
    page.fill("#wiz-password", "password1")
    page.fill("#wiz-confirm", "password2")
    step.get_by_role("button", name="Continue").click()
    expect(page.locator("#wiz-error-1")).to_have_text("Passwords don't match.")
    page.fill("#wiz-confirm", "password1")
    page.fill("#wiz-name", "Ada")
    step.get_by_role("button", name="Continue").click()
    expect(page.locator("#wiz-error-1")).to_be_hidden()
    expect(page.locator(".wiz-dot.is-active")).to_have_count(3)


def wizard_instance(page):
    step = page.locator('.wiz-step[data-step="2"]')
    step.get_by_role("button", name="Back").click()
    expect(page.locator('.wiz-step[data-step="1"]')).to_have_class("wiz-step is-active")
    page.locator('.wiz-step[data-step="1"]').get_by_role("button", name="Continue").click()
    page.uncheck("#wiz-registration")
    page.fill("#wiz-max", "500")
    step.get_by_role("button", name="Create the instance").click()
    expect(page.locator("#wiz-error-2")).to_have_text("The participant limit must be between 2 and 100.")
    page.fill("#wiz-max", "25")
    step.get_by_role("button", name="Create the instance").click()


def wizard_ready(page):
    step = page.locator('.wiz-step[data-step="3"]')
    expect(step).to_have_class("wiz-step is-active")
    expect(step.get_by_role("button", name="Start a test meeting")).to_be_visible()
    page.get_by_role("button", name="Open Room").click()


def test_the_setup_wizard(new_page, server):
    page = new_page()
    page.goto("/")
    expect(page).to_have_url(server.url + "/setup")
    expect(page.locator(".wiz-step.is-active .wiz-title")).to_have_text("Welcome")
    page.get_by_role("button", name="Get started").click()
    wizard_account(page)
    wizard_instance(page)
    wizard_ready(page)

    expect(page).to_have_url(server.url + "/")
    expect(page.locator(".context-title")).to_have_text("Home")
    expect(page.locator("#user-name")).to_have_text("Ada")
    page.get_by_role("button", name="Settings").click()
    page.locator('.settings-navitem[data-section="general"]').click()
    expect(page.locator("#reg-open")).not_to_be_checked()
    expect(page.locator("#inst-max")).to_have_value("25")


def test_signing_in_and_out(new_page, server):
    Api(server).setup()
    page = new_page()
    page.goto("/")
    expect(page).to_have_url(server.url + "/login?next=/")
    expect(page.locator('input[name="username"]')).to_be_focused()
    page.fill('input[name="username"]', ADMIN["username"])
    page.fill('input[name="password"]', "wrong-password")
    page.get_by_role("button", name="Sign in").click()
    expect(page.locator(".flash--error")).to_have_text("Wrong email or password.")
    expect(page.locator('input[name="username"]')).to_have_value(ADMIN["username"])

    page.fill('input[name="password"]', ADMIN["password"])
    page.get_by_role("button", name="Sign in").click()
    expect(page).to_have_url(server.url + "/")
    expect(page.locator(".context-title")).to_have_text("Home")

    page.get_by_role("button", name="Sign out").click()
    ask = page.get_by_role("dialog", name="Sign out of Room?")
    ask.get_by_role("button", name="Sign out").click()
    expect(page).to_have_url(server.url + "/login")
    page.goto("/meetings?tab=previous")
    expect(page).to_have_url(server.url + "/login?next=/meetings?tab%3Dprevious")
    page.fill('input[name="username"]', ADMIN["username"])
    page.fill('input[name="password"]', ADMIN["password"])
    page.get_by_role("button", name="Sign in").click()
    expect(page).to_have_url(server.url + "/meetings?tab=previous")


def test_signing_in_goes_straight_in(new_page, server):
    Api(server).setup()
    page = new_page()
    page.goto("/login")
    page.fill('input[name="username"]', ADMIN["username"])
    page.fill('input[name="password"]', ADMIN["password"])
    page.get_by_role("button", name="Sign in").click()
    expect(page).to_have_url(server.url + "/")
    expect(page.locator("html")).not_to_have_class("is-arriving")
    expect(page.locator(".context-title")).to_have_text("Home")


def test_with_reduced_motion_it_signs_in_plainly(new_page, server):
    Api(server).setup()
    page = new_page(reduced_motion="reduce")
    page.goto("/login")
    page.fill('input[name="username"]', ADMIN["username"])
    page.fill('input[name="password"]', ADMIN["password"])
    with page.expect_navigation():
        page.get_by_role("button", name="Sign in").click()
    expect(page).to_have_url(server.url + "/")
    expect(page.locator("html")).not_to_have_class("is-arriving")


def test_registration_open(new_page, server):
    Api(server).setup()
    page = new_page()
    page.goto("/login")
    page.get_by_role("link", name="Create an account").click()
    expect(page).to_have_url(server.url + "/register")
    page.fill('input[name="name"]', "Grace")
    page.fill('input[name="username"]', "grace@example.com")
    page.fill('input[name="password"]', "password1")
    page.fill('input[name="confirm"]', "password2")
    page.get_by_role("button", name="Create account").click()
    expect(page.locator(".flash--error")).to_have_text("Passwords don't match.")
    expect(page.locator('input[name="name"]')).to_have_value("Grace")
    page.fill('input[name="password"]', "password1")
    page.fill('input[name="confirm"]', "password1")
    page.get_by_role("button", name="Create account").click()
    expect(page).to_have_url(server.url + "/")
    expect(page.locator("#user-name")).to_have_text("Grace")
    page.get_by_role("button", name="Settings").click()
    expect(page.locator(".settings-navitem")).to_have_count(5)


def test_registration_closed(new_page, server):
    Api(server).setup(registration_open=False)
    page = new_page()
    page.goto("/login")
    expect(page.get_by_role("link", name="Create an account")).to_have_count(0)
    page.goto("/register")
    expect(page).to_have_url(server.url + "/login")
    expect(page.locator(".flash--error")).to_have_text("Registration is closed on this server.")
