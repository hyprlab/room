"""Meeting options and in-meeting preferences: every key, its default, and
what it may be set to.

A meeting's options are the settings a host picks when scheduling (and an
account's defaults for new meetings). When a session starts they are copied
into its state, where the host changes them in the meeting without changing
the meeting. Preferences are a person's own: how their meeting window looks
and behaves, kept on the account and, for guests, in the browser.
"""

from .validation import refuse

CHAT = ("none", "host", "public", "all")
WHO = ("host", "all")

#: key: (default, allowed values or a type)
OPTIONS = {
    "waiting_room": (False, bool),
    "join_before_host": (True, bool),
    "mute_on_entry": (False, bool),
    "host_video": (True, bool),
    "participant_video": (True, bool),
    "allow_unmute": (True, bool),
    "allow_video": (True, bool),
    "allow_rename": (True, bool),
    "share": ("all", WHO),
    "multi_share": (False, bool),
    "chat": ("all", CHAT),
    "file_transfer": (True, bool),
    "reactions": (True, bool),
    "whiteboard": (True, bool),
    "annotation": (True, bool),
    "polls": (True, bool),
    "captions": (True, bool),
    "breakout_rooms": (True, bool),
    "record": ("host", WHO),
    "auth_only": (False, bool),
    "focus_mode": (False, bool),
    "locked": (False, bool),
    "suspended": (False, bool),
    "show_count": (True, bool),
    "sound_on_join": (False, bool),
    "max_participants": (50, int),
    "waiting_message": ("", str),
    "on_sign_in": (False, bool),
    "theater": (False, bool),
}

#: The options that only exist while a session runs; never saved on a meeting.
LIVE_ONLY = ("locked", "suspended")

#: What a meeting is rather than how it runs: never an account's default.
PER_MEETING = ("theater",)

#: A theater starts as an audience: muted, cameras off, and only hosts show
#: something on the screen. The host can change each, there and in the room.
THEATER = {"theater": True, "mute_on_entry": True, "participant_video": False, "share": "host"}

#: In-meeting preferences: key: (default, allowed)
PREFS = {
    "mirror": (True, bool),
    "hd": (False, bool),
    "mute_on_join": (False, bool),
    "video_off_on_join": (False, bool),
    "show_names": (True, bool),
    "hide_self": (False, bool),
    "hide_non_video": (False, bool),
    "gallery_size": (25, (9, 16, 25, 49)),
    "always_preview": (True, bool),
    "noise_suppression": (True, bool),
    "echo_cancellation": (True, bool),
    "auto_gain": (True, bool),
    "push_to_talk": (True, bool),
    "join_audio": (True, bool),
    "captions": (False, bool),
    "chat_sound": (True, bool),
    "confirm_leave": (True, bool),
    "low_light": (False, bool),
    "background": ("none", str),
    "reaction_tone": ("", ("", "1f3fb", "1f3fc", "1f3fd", "1f3fe", "1f3ff")),
}


def _clean(table: dict, key: str, value):
    default, allowed = table[key]
    if allowed is bool:
        return bool(value)
    if allowed is int:
        try:
            return max(2, min(int(value), 500))
        except (TypeError, ValueError):
            refuse(f"{key.replace('_', ' ').capitalize()} must be a number.")
    if allowed is str:
        return str(value or "")[:300]
    if value not in allowed:
        refuse(f"{key.replace('_', ' ').capitalize()} can't be {value!r}.")
    return value


def clean(table: dict, data: dict) -> dict:
    """The known keys of data, each checked; unknown keys are dropped."""
    return {key: _clean(table, key, value) for key, value in data.items() if key in table}


def _filled(table: dict, stored: dict) -> dict:
    values = {key: default for key, (default, _) in table.items()}
    values.update({k: v for k, v in stored.items() if k in table})
    return values


def with_defaults(stored: dict) -> dict:
    return _filled(OPTIONS, stored)


def prefs_with_defaults(stored: dict) -> dict:
    return _filled(PREFS, stored)


def saved_options(data: dict) -> dict:
    """Options as a meeting keeps them: checked, live-only dropped."""
    return {k: v for k, v in clean(OPTIONS, data).items() if k not in LIVE_ONLY}


def default_options(data: dict) -> dict:
    """Options as an account keeps them for new meetings."""
    return {k: v for k, v in saved_options(data).items() if k not in PER_MEETING}
