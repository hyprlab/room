"""The app factory's helpers: template globals and filters, configuration,
the SQLite connection, and the model helpers."""

import importlib
import os
import stat
from datetime import timedelta

import pytest
from flask import render_template_string

import room
from room.meeting_models import Meeting
from room.models import Setting, User, db, dumps, get_setting, int_setting, loads, set_setting, utcnow

# ———— template globals and filters ————


def test_static_url_carries_the_file_time(app):
    path = os.path.join(app.static_folder, "img", "favicon.png")
    with app.test_request_context():
        url = app.jinja_env.globals["static_url"]("img/favicon.png")
        missing = app.jinja_env.globals["static_url"]("img/none.svg")
    assert url == f"/static/img/favicon.png?v={int(os.path.getmtime(path))}"
    assert missing == "/static/img/none.svg?v=0"


@pytest.mark.parametrize(
    "age, label",
    [
        (timedelta(seconds=0), "now"),
        (timedelta(seconds=59), "now"),
        (timedelta(minutes=1), "1m ago"),
        (timedelta(minutes=59), "59m ago"),
        (timedelta(hours=1), "1h ago"),
        (timedelta(hours=23), "23h ago"),
        (timedelta(days=1), "1d ago"),
        (timedelta(days=6), "6d ago"),
    ],
)
def test_ago_relative(app, age, label):
    assert app.jinja_env.filters["ago"](utcnow() - age) == label


@pytest.mark.parametrize(
    "days, fmt", [(7, "%b %-d"), (364, "%b %-d"), (365, "%b %-d, %Y"), (900, "%b %-d, %Y")]
)
def test_ago_dates(app, days, fmt):
    when = utcnow() - timedelta(days=days)
    assert app.jinja_env.filters["ago"](when) == when.strftime(fmt)


def test_the_globals_every_template_reads(app):
    with app.test_request_context():
        out = render_template_string(
            "{{ app_name }}|{{ app_tagline }}|{{ app_version }}|{{ app_package }}|{{ source_url }}|"
            "{{ allow_registration }}|{{ turnstile_site_key }}|{{ csrf_token()|length }}|"
            # Before the first stable, main's changelog has no release section.
            "{{ app_changelog()[0].version if app_changelog() else app_version }}"
        )
    assert out == (
        f"Room|Self-hosted video meetings|{room.__version__}|room|"
        f"https://github.com/hyprlab/room|True||32|{room.__version__}"
    )


def test_the_csrf_token_is_stable_for_the_session(client, csrf, admin):
    html = client.get("/").data.decode()
    assert f'<meta name="csrf" content="{csrf}">' in html
    assert html.count(f'name="_csrf" value="{csrf}"') == 1  # the sign-out form


# ———— configuration ————


@pytest.fixture()
def config(monkeypatch, tmp_path):
    """Reload room.config under a given environment."""

    def load(**env):
        for key in (
            "SESSION_COOKIE_SECURE",
            "TRUST_PROXY",
            "ALLOW_REGISTRATION",
            "WORKER_MINUTES",
            "MAX_PARTICIPANTS",
            "SECRET_KEY",
            "LIVEKIT_API_SECRET",
            "LIVEKIT_API_KEY",
            "LIVEKIT_API_URL",
            "ROOM_HOST_IP",
            "ROOM_PUBLIC",
            "APP_NAME",
            "DATABASE_URL",
            "SOURCE_URL",
        ):
            monkeypatch.delenv(key, raising=False)
        monkeypatch.setenv("DATA_DIR", str(tmp_path / "data"))
        for key, value in env.items():
            monkeypatch.setenv(key, value)
        return importlib.reload(room.config)

    yield load
    importlib.reload(room.config)


@pytest.mark.parametrize(
    "raw, on",
    [
        ("0", False),
        ("false", False),
        ("No", False),
        ("", False),
        ("  FALSE ", False),
        ("1", True),
        ("yes", True),
        ("true", True),
        ("on", True),
    ],
)
def test_flags(config, raw, on):
    cfg = config(SESSION_COOKIE_SECURE=raw, ALLOW_REGISTRATION=raw).Config
    assert cfg.SESSION_COOKIE_SECURE is on and cfg.REMEMBER_COOKIE_SECURE is on
    assert cfg.ALLOW_REGISTRATION is on


def test_defaults(config, tmp_path):
    module = config()
    cfg = module.Config
    assert (cfg.APP_NAME, cfg.APP_TAGLINE) == ("Room", "Self-hosted video meetings")
    assert cfg.SOURCE_URL == "https://github.com/hyprlab/room"
    assert (cfg.TRUST_PROXY, cfg.WORKER_MINUTES, cfg.MAX_PARTICIPANTS) == (0, 15, 50)
    assert (cfg.LIVEKIT_API_URL, cfg.LIVEKIT_API_KEY, cfg.LIVEKIT_SIGNAL_PORT) == (
        "http://127.0.0.1:7880",
        "room",
        7880,
    )
    assert (cfg.ROOM_HOST_IP, cfg.ROOM_PUBLIC) == ("", False)
    assert cfg.ALLOW_REGISTRATION is True and cfg.SESSION_COOKIE_SECURE is False
    assert cfg.SQLALCHEMY_DATABASE_URI == f"sqlite:///{tmp_path / 'data' / 'room.db'}"
    assert (cfg.SESSION_COOKIE_HTTPONLY, cfg.SESSION_COOKIE_SAMESITE) == (True, "Lax")
    assert (cfg.REMEMBER_COOKIE_HTTPONLY, cfg.REMEMBER_COOKIE_SAMESITE) == (True, "Lax")
    assert cfg.SQLALCHEMY_ENGINE_OPTIONS == {"pool_pre_ping": True}
    assert (tmp_path / "data").is_dir()


def test_numbers_fall_back_when_garbled(config):
    cfg = config(TRUST_PROXY="two", WORKER_MINUTES="", MAX_PARTICIPANTS="25").Config
    assert (cfg.TRUST_PROXY, cfg.WORKER_MINUTES, cfg.MAX_PARTICIPANTS) == (0, 15, 25)


def test_a_secret_key_is_generated_once_and_kept(config, tmp_path):
    first = config().Config.SECRET_KEY
    keyfile = tmp_path / "data" / ".secret_key"
    assert len(first) == 64 and keyfile.read_text() == first
    assert stat.S_IMODE(keyfile.stat().st_mode) == 0o600
    assert config().Config.SECRET_KEY == first
    assert config(SECRET_KEY="from-env").Config.SECRET_KEY == "from-env"


def test_a_livekit_secret_is_generated_once_and_kept(config, tmp_path):
    first = config().Config.LIVEKIT_API_SECRET
    keyfile = tmp_path / "data" / ".livekit_secret"
    assert len(first) >= 40 and keyfile.read_text() == first
    assert stat.S_IMODE(keyfile.stat().st_mode) == 0o600
    assert config().Config.LIVEKIT_API_SECRET == first
    assert config(LIVEKIT_API_SECRET="env-secret").Config.LIVEKIT_API_SECRET == "env-secret"


def test_database_url_wins(config):
    assert config(DATABASE_URL="sqlite:////tmp/x.db").Config.SQLALCHEMY_DATABASE_URI == "sqlite:////tmp/x.db"


# ———— SQLite ————


def test_the_connection_pragmas(app):
    with app.app_context():

        def pragma(name):
            return db.session.execute(db.text(f"PRAGMA {name}")).scalar()

        assert pragma("journal_mode") == "wal"
        assert pragma("synchronous") == 1
        assert pragma("busy_timeout") == 5000
        assert pragma("foreign_keys") == 1


def test_foreign_keys_cascade_in_the_database(app, admin):
    with app.app_context():
        owner = User.query.one()
        db.session.add(Meeting(code="1234567890", host_id=owner.id, topic="x"))
        db.session.commit()
        db.session.execute(db.text("DELETE FROM users"))
        db.session.commit()
        assert db.session.execute(db.text("SELECT COUNT(*) FROM meetings")).scalar() == 0


# ———— models ————


def test_display_name_and_password_stamp(app):
    with app.app_context():
        user = User(username="a@example.com")
        user.set_password("password1")
        assert user.display_name == "a@example.com"
        user.name = "Ada"
        assert user.display_name == "Ada"
        stamp = user.password_stamp
        assert len(stamp) == 12 and user.check_password("password1")
        user.set_password("password2")
        assert user.password_stamp != stamp and not user.check_password("password1")
        db.session.add(user)
        db.session.commit()
        assert user.get_id() == f"{user.id}.{user.password_stamp}"


@pytest.mark.parametrize("text, value", [('{"a": 1}', {"a": 1}), ("[1]", {}), ("nope", {}), (None, {})])
def test_json_columns_read_as_objects(text, value):
    assert loads(text) == value


def test_json_columns_write_compactly():
    assert dumps({"a": [1, 2]}) == '{"a":[1,2]}'


def test_preferences_and_defaults_read_from_their_columns():
    user = User(username="a@example.com", prefs_json='{"hd": true}', defaults_json="not json")
    assert user.prefs == {"hd": True} and user.meeting_defaults == {}


def test_settings_helpers(app):
    with app.app_context():
        assert get_setting("k") is None and int_setting("k", 7) == 7
        set_setting("k", "12")
        assert get_setting("k") == "12" and int_setting("k", 7) == 12
        set_setting("k", "garbage")
        assert int_setting("k", 7) == 7
        assert db.session.query(Setting).filter_by(key="k").count() == 1


def test_utcnow_is_naive_utc():
    now = utcnow()
    assert now.tzinfo is None
