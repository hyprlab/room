"""The app on GitHub: links to its releases and issues, and whether a release
is newer.

GitHub is asked only when an admin presses Check for updates in Settings >
About, never in the background. The repository is the one SOURCE_URL names;
with none, or one that isn't on GitHub, About shows none of this.
"""

import re

import requests
from flask import Blueprint, abort, current_app, jsonify

from .security import admin_required
from .validation import refuse

bp = Blueprint("updates", __name__)

_REPO = re.compile(r"https://github\.com/([\w.-]+/[\w.-]+?)(?:\.git)?/?")
_SEMVER = re.compile(r"v?(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?")


def _repo() -> str | None:
    """SOURCE_URL's "owner/name", if it is a GitHub repository."""
    match = _REPO.fullmatch(current_app.config["SOURCE_URL"])
    return match.group(1) if match else None


def repo_page(page: str) -> str | None:
    """The repository's "releases" or "issues" page. Releases are linked as the
    list rather than one version's page, which is missing for a version not
    released yet and for a beta once the next one replaces it."""
    repo = _repo()
    return f"https://github.com/{repo}/{page}" if repo else None


def _rank(version: str) -> tuple | None:
    """A sort key in SemVer's order, or None for a tag that isn't a version."""
    match = _SEMVER.fullmatch(version)
    if not match:
        return None
    *numbers, pre = match.groups()
    # A prerelease comes before its release; numbers in it before words.
    parts = [(0, int(p), "") if p.isdigit() else (1, 0, p) for p in pre.split(".")] if pre else []
    return (*map(int, numbers), not pre, parts)


def newer_than(current: str, tags: list[str]) -> str | None:
    """The newest of the tags, if it is newer than the current version. A beta
    follows betas and stable releases; a stable version only stable ones."""
    ranked = [(rank, tag) for tag in tags if (rank := _rank(tag)) and ("-" in current or "-" not in tag)]
    if not ranked:
        return None
    rank, tag = max(ranked)
    return tag.removeprefix("v") if rank > _rank(current) else None


@bp.get("/admin/updates")
@admin_required
def check():
    from . import __version__

    repo = _repo()
    if not repo:
        abort(404)
    try:
        resp = requests.get(f"https://api.github.com/repos/{repo}/releases", timeout=10)
        resp.raise_for_status()
        tags = [release["tag_name"] for release in resp.json()]
    except (requests.RequestException, ValueError):
        refuse("Couldn't get the list of releases from GitHub. Try again later.")
    return jsonify(newer=newer_than(__version__, tags))
