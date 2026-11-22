"""Meeting options and preferences: defaults, and what each may be set to;
and the few model helpers the meeting code leans on."""

import pytest

from room import meeting_models, options
from room.main import local, minutes
from room.meeting_models import pretty_code
from room.validation import Refused


def test_every_option_has_a_default():
    filled = options.with_defaults({"chat": "public", "unknown": 1})
    assert filled["chat"] == "public" and "unknown" not in filled
    assert set(filled) == set(options.OPTIONS)
    assert options.prefs_with_defaults({})["gallery_size"] == 25


@pytest.mark.parametrize("value, stored", [(1, 2), (40, 40), ("12", 12), (9000, 500)])
def test_numbers_are_bounded(value, stored):
    assert options.clean(options.OPTIONS, {"max_participants": value}) == {"max_participants": stored}


def test_a_number_must_be_one():
    with pytest.raises(Refused, match="Max participants must be a number."):
        options.clean(options.OPTIONS, {"max_participants": "many"})


def test_text_is_kept_short():
    cleaned = options.clean(options.OPTIONS, {"waiting_message": "x" * 400})
    assert cleaned == {"waiting_message": "x" * 300}
    assert options.clean(options.OPTIONS, {"waiting_message": None}) == {"waiting_message": ""}


def test_live_only_options_are_never_saved():
    assert options.saved_options({"locked": True, "suspended": True, "polls": 0}) == {"polls": False}


def test_meeting_ids_never_repeat(app, meeting, monkeypatch):
    taken = int(meeting["code"]) - 10**9
    draws = iter([taken, 5])
    monkeypatch.setattr(meeting_models.secrets, "randbelow", lambda n: next(draws))
    with app.app_context():
        assert meeting_models.new_code() == str(10**9 + 5)


def test_ids_read_aloud():
    assert pretty_code("1234567890") == "123 456 7890" and pretty_code("12345") == "12345"


def test_times_in_the_accounts_timezone(app, client, post, admin):
    from datetime import datetime

    post("/settings", {"timezone": "Asia/Tokyo"})
    with app.test_request_context():
        assert local(None) == ""
        assert local(datetime(2030, 1, 1, 0, 0), "%H:%M") == "00:00"  # signed out: UTC
    assert minutes(59 * 60) == "59 min" and minutes(125 * 60) == "2 h 5 min" and minutes(None) == "0 min"
    assert minutes(120 * 60) == "2 h"
