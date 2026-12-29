"""Static files reach the browser versioned, so a redeploy is never served
from a stale cache. The JavaScript modules import each other by relative
paths, which carry no version; the import map in base.html adds it."""

import json
import os
import re
from pathlib import Path

import pytest

JS = Path(__file__).resolve().parent.parent / "room" / "static" / "js"
# The specifier of every import "x", import ... from "x", export ... from "x",
# and dynamic import("x").
SPECIFIER = re.compile(
    r"""^\s*import\s*["']([^"']+)["']"""
    r"""|^\s*(?:import|export)\b[^;"']*?\bfrom\s*["']([^"']+)["']"""
    r"""|\bimport\(\s*["']([^"']+)["']""",
    re.M,
)


def page(client, path):
    html = client.get(path).data.decode()
    import_map = json.loads(re.search(r'<script type="importmap">(.*?)</script>', html, re.S).group(1))
    preloads = re.findall(r'<link rel="modulepreload" href="([^"]+)">', html)
    entries = re.findall(r'<script type="module" src="([^"]+)"></script>', html)
    return import_map["imports"], preloads, entries


def versioned(name: str) -> str:
    return f"/static/js/{name}?v={int(os.path.getmtime(JS / name))}"


def imports_of(name: str) -> list[str]:
    text = (JS / name).read_text(encoding="utf-8")
    return [next(g for g in groups if g) for groups in SPECIFIER.findall(text)]


def test_every_import_is_a_relative_path_to_a_module_here():
    """Or a vendored library, by the bare name the import map gives it."""
    from room.templating import VENDORED

    for module in JS.glob("*.js"):
        for spec in imports_of(module.name):
            if spec in VENDORED:
                continue
            assert re.fullmatch(r"\./[\w-]+\.js", spec), f"{module.name} imports {spec!r}"
            assert (JS / spec[2:]).exists(), f"{module.name} imports {spec}, which is missing"


@pytest.mark.parametrize("path", ["/setup", "/login"])
def test_every_module_is_mapped_to_its_versioned_url(client, csrf, path):
    if path == "/login":
        client.post(
            "/setup", json={"username": "a@example.com", "password": "password1"}, headers={"X-CSRF": csrf}
        )
        client.post("/logout", headers={"X-CSRF": csrf})
    from room.templating import VENDORED

    mapping, _, _ = page(client, path)
    vendored = {name: mapping.pop(name) for name in VENDORED}
    assert mapping == {f"/static/js/{m.name}": versioned(m.name) for m in JS.glob("*.js")}
    for name, path_ in VENDORED.items():
        assert vendored[name] == f"/static/{path_}?v={int(os.path.getmtime(JS.parent / path_))}"


def test_the_entry_and_its_modules_are_versioned_and_preloaded(client, csrf, admin):
    _, preloads, entries = page(client, "/")
    popover = JS.parent / "ui/js/popover.js"  # the UI kit's, for the sidebar's sign-out question
    assert entries == [f"/static/ui/js/popover.js?v={int(os.path.getmtime(popover))}", versioned("app.js")]
    reachable, queue = [], ["app.js"]
    while queue:
        name = queue.pop(0)
        if name not in reachable:
            reachable.append(name)
            queue += [spec[2:] for spec in imports_of(name) if spec.startswith("./")]
    assert sorted(preloads) == sorted(versioned(name) for name in reachable)
    assert "wizard.js" not in reachable


def test_the_wizard_page_loads_its_own_module(client):
    _, _, entries = page(client, "/setup")
    assert entries == [versioned("wizard.js"), versioned("app.js")]


def test_stylesheets_and_images_are_versioned(client, csrf, admin):
    html = client.get("/").data.decode()
    for url in re.findall(r'(?:href|src)="(/static/[^"]+)"', html):
        assert re.search(r"\?v=\d+$", url), url


@pytest.mark.parametrize("query", ["", "?v=1", "?v=nope", "CURRENT"])
def test_static_files_are_revalidated_on_every_use(client, query):
    url = versioned("api.js") if query == "CURRENT" else "/static/js/api.js" + query
    resp = client.get(url)
    assert resp.status_code == 200 and resp.headers["Cache-Control"] == "no-cache"


def test_a_missing_module_does_not_break_the_page(app, client, csrf, admin, monkeypatch):
    from room import templating

    real = templating.IMPORT_RE

    class WithAGhost:
        def findall(self, text):
            return real.findall(text) + ["ghost.js"]

    monkeypatch.setattr(templating, "IMPORT_RE", WithAGhost())
    templating._js_assets.cache_clear()
    assert client.get("/").status_code == 200
    templating._js_assets.cache_clear()


def test_the_emoji_picker_offers_the_same_emoji_on_the_web_as_in_the_app():
    root = JS.parent.parent.parent
    web = (root / "room" / "static" / "emoji.txt").read_text(encoding="utf-8")
    app = (root / "clients" / "desktop" / "assets" / "emoji.txt").read_text(encoding="utf-8")
    assert web == app, "run clients/desktop/dev/emoji-list.py, which writes both"


def test_the_app_draws_the_same_background_pictures_as_the_web():
    root = JS.parent.parent.parent
    for web in sorted((root / "room" / "static" / "img" / "backgrounds").glob("*.svg")):
        app = root / "clients" / "desktop" / "assets" / "img" / f"bg-{web.name}"
        assert app.read_bytes() == web.read_bytes(), f"copy {web.name} to {app}"
