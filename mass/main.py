"""The host portal's pages. Rebuilt by the portal work; for now the home
page only, so the app starts."""

from flask import Blueprint, render_template
from flask_login import current_user, login_required

from . import admin

bp = Blueprint("main", __name__)


@bp.route("/")
@login_required
def index():
    return render_template("home.html", **admin.pane_context())


__all__ = ["bp", "current_user"]
