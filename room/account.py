"""The signed-in person's own settings: profile, picture, timezone, host key,
password, the defaults for new meetings, and their meeting preferences."""

import secrets
from functools import lru_cache
from pathlib import Path
from zoneinfo import available_timezones

from flask import Blueprint, abort, current_app, jsonify, request, send_from_directory, session
from flask_login import current_user, login_required, login_user

from .models import db, dumps, new_host_key
from .options import PREFS, clean, prefs_with_defaults, saved_options, with_defaults
from .validation import check, clean_name, json_body, password_problem, refuse

bp = Blueprint("account", __name__)

THEMES = ("system", "light", "dark")
AVATAR_TYPES = {"image/png": "png", "image/jpeg": "jpg", "image/webp": "webp"}
MAX_AVATAR = 4 * 1024 * 1024

#: How the Meetings section names each default; the order it shows them in.
OPTION_LABELS = {
    "waiting_room": "Waiting room",
    "join_before_host": "Let people join before the host",
    "mute_on_entry": "Mute people when they join",
    "host_video": "Host video on when the meeting starts",
    "participant_video": "Participant video on when they join",
    "allow_unmute": "Let people unmute themselves",
    "allow_video": "Let people start their video",
    "allow_rename": "Let people rename themselves",
    "multi_share": "Let more than one person share at once",
    "file_transfer": "Sending files in chat",
    "reactions": "Reactions and feedback",
    "whiteboard": "Whiteboard",
    "annotation": "Annotation on shared screens",
    "polls": "Polls",
    "captions": "Captions",
    "breakout_rooms": "Breakout rooms",
    "auth_only": "Only people signed in to this server can join",
    "focus_mode": "Focus mode: only hosts see everyone's video",
    "show_count": "Show the number of participants",
    "sound_on_join": "Play a sound when someone joins or leaves",
    "on_sign_in": "Show on the sign-in page",
}

#: How the Audio & video section names each preference.
PREF_LABELS = {
    "always_preview": "Show the preview before joining",
    "join_audio": "Join with computer audio",
    "mute_on_join": "Mute my microphone when joining",
    "video_off_on_join": "Turn off my video when joining",
    "mirror": "Mirror my video",
    "hd": "HD video",
    "low_light": "Adjust for low light",
    "show_names": "Show names on video",
    "hide_self": "Hide my own video",
    "hide_non_video": "Hide participants without video",
    "noise_suppression": "Suppress background noise",
    "echo_cancellation": "Echo cancellation",
    "auto_gain": "Adjust microphone volume automatically",
    "push_to_talk": "Hold Space to talk while muted",
    "captions": "Show captions by default",
    "chat_sound": "Play a sound for new chat messages",
    "confirm_leave": "Ask before leaving a meeting",
}


@lru_cache(maxsize=1)
def timezones() -> frozenset[str]:
    """Every timezone the server knows. The page lists the browser's own
    (static/js/timezones.js), which are the same names."""
    return frozenset(available_timezones()) | {"UTC"}


def pane_context() -> dict:
    """What the Account, Meetings and Audio & video sections need."""
    return {
        "option_labels": OPTION_LABELS,
        "pref_labels": PREF_LABELS,
        "my_defaults": with_defaults(current_user.meeting_defaults),
        "my_prefs": prefs_with_defaults(current_user.prefs),
    }


def _merge(column: str, current: dict, changes: dict) -> None:
    setattr(current_user, column, dumps({**current, **changes}))


@bp.post("/settings")
@login_required
def settings():
    data = json_body()
    if "name" in data:
        current_user.name = clean_name(data.get("name"))
    if data.get("theme") in THEMES:
        current_user.theme = data["theme"]
    if "timezone" in data:
        if data["timezone"] not in timezones():
            refuse("Choose a timezone from the list.")
        current_user.timezone = data["timezone"]
    if isinstance(data.get("prefs"), dict):
        _merge("prefs_json", current_user.prefs, clean(PREFS, data["prefs"]))
    if isinstance(data.get("defaults"), dict):
        _merge("defaults_json", current_user.meeting_defaults, saved_options(data["defaults"]))
    db.session.commit()
    return jsonify(ok=True)


@bp.post("/account/password")
@login_required
def change_password():
    data = json_body()
    if not current_user.check_password(data.get("current", "")):
        refuse("Current password is wrong.", 403)
    new = data.get("new", "")
    check(password_problem(new, "New passwords"))
    user = current_user._get_current_object()
    user.set_password(new)
    db.session.commit()
    # Every other session of this account ends with the old password; this
    # one carries on under the new one.
    csrf = session.get("_csrf")
    login_user(user, remember=bool(request.cookies.get("remember_token")))
    if csrf:
        session["_csrf"] = csrf
    return jsonify(ok=True)


@bp.post("/account/host-key")
@login_required
def regenerate_host_key():
    current_user.host_key = new_host_key()
    db.session.commit()
    return jsonify(ok=True, host_key=current_user.host_key)


# ———— the profile picture ————


def avatar_dir() -> Path:
    path = Path(current_app.config["DATA_DIR"]) / "avatars"
    path.mkdir(parents=True, exist_ok=True)
    return path


def _drop_avatar() -> None:
    if current_user.avatar:
        (avatar_dir() / current_user.avatar).unlink(missing_ok=True)
        current_user.avatar = None


@bp.post("/account/avatar")
@login_required
def upload_avatar():
    sent = request.files.get("avatar")
    if sent is None or sent.mimetype not in AVATAR_TYPES:
        refuse("Choose a PNG, JPEG or WebP picture.")
    data = sent.read(MAX_AVATAR + 1)
    if len(data) > MAX_AVATAR:
        refuse("Pictures are limited to 4 MB.")
    _drop_avatar()
    name = f"{current_user.id}-{secrets.token_hex(6)}.{AVATAR_TYPES[sent.mimetype]}"
    (avatar_dir() / name).write_bytes(data)
    current_user.avatar = name
    db.session.commit()
    return jsonify(ok=True, url=f"/avatars/{name}")


@bp.post("/account/avatar/delete")
@login_required
def delete_avatar():
    _drop_avatar()
    db.session.commit()
    return jsonify(ok=True)


@bp.get("/avatars/<name>")
def avatar_file(name):
    """Profile pictures: public, since guests in a meeting see them too."""
    if "/" in name or name.startswith("."):
        abort(404)
    return send_from_directory(avatar_dir(), name, max_age=86400)
