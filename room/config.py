"""Configuration.

Everything an operator can change is an environment variable with a working
default, so the app starts with no configuration at all. Values an admin
changes while the app runs live in the ``settings`` table instead (see
``models.get_setting``); the variables here are only the fresh-install
defaults for those.
"""

import hashlib
import os
import secrets
from pathlib import Path

BASE_DIR = Path(__file__).resolve().parent.parent


def _secret_key(data_dir: Path) -> str:
    """SECRET_KEY from the environment, otherwise a generated one kept in the
    data directory, so sessions survive a restart."""
    env = os.environ.get("SECRET_KEY")
    if env:
        return env
    keyfile = data_dir / ".secret_key"
    if keyfile.exists():
        return keyfile.read_text().strip()
    key = secrets.token_hex(32)
    keyfile.write_text(key)
    keyfile.chmod(0o600)
    return key


def _livekit_secret(data_dir: Path) -> str:
    """LIVEKIT_API_SECRET, or one generated once and kept beside the secret key."""
    env = os.environ.get("LIVEKIT_API_SECRET")
    if env:
        return env
    keyfile = data_dir / ".livekit_secret"
    if keyfile.exists():
        return keyfile.read_text().strip()
    key = secrets.token_urlsafe(32)
    keyfile.write_text(key)
    keyfile.chmod(0o600)
    return key


def _cookie_name(kind: str, key: str) -> str:
    """Named after the secret key, so each install has its own. Browsers share
    cookies between the ports of one host: under Flask's default names, any
    other app at the same address signed this one out when it set its own."""
    return f"room_{kind}_{hashlib.blake2b(key.encode(), digest_size=4).hexdigest()}"


def _flag(name: str, default: str) -> bool:
    return os.environ.get(name, default).strip().lower() not in ("0", "false", "no", "")


def _int(name: str, default: int) -> int:
    try:
        return int(os.environ.get(name, default))
    except ValueError:
        return default


def _media(data_dir: Path) -> type:
    """The settings for media: LiveKit, the addresses media is reached on,
    and uploads. A base class of Config."""

    class Media:
        # ——— Media (LiveKit) ———
        # Where the app reaches LiveKit's API, and the key pair it signs with.
        # Unset keys are generated once and kept in the data directory, and
        # written into the LiveKit config the app keeps there too.
        LIVEKIT_API_URL = os.environ.get("LIVEKIT_API_URL", "http://127.0.0.1:7880").rstrip("/")
        LIVEKIT_API_KEY = os.environ.get("LIVEKIT_API_KEY") or "room"
        LIVEKIT_API_SECRET = _livekit_secret(data_dir)
        # The port browsers reach LiveKit's signal on when the page is plain
        # HTTP (localhost). Over HTTPS they use the page's own origin, /rtc.
        LIVEKIT_SIGNAL_PORT = _int("LIVEKIT_SIGNAL_PORT", 7880)
        # Where LiveKit posts its webhooks back to the app.
        LIVEKIT_WEBHOOK_URL = os.environ.get(
            "LIVEKIT_WEBHOOK_URL", "http://127.0.0.1:8000/api/livekit/webhook"
        )
        # The address media is advertised on, and whether to find a public one.
        ROOM_HOST_IP = os.environ.get("ROOM_HOST_IP", "")
        ROOM_PUBLIC = _flag("ROOM_PUBLIC", "0")
        # Where uploads (chat files, recordings, avatars) are kept.
        DATA_DIR = data_dir
        MAX_CONTENT_LENGTH = _int("MAX_UPLOAD_MB", 2048) * 1024 * 1024

    return Media


def from_environment() -> type:
    """The configuration as the environment has it now. Config, below, is
    this read once at import; a test builds its own after setting variables."""
    # Runtime state (the SQLite file, the generated secret key) lives here. In
    # Docker it is the /data volume; locally it is ./var, which git ignores. The
    # repository's own data/ directory holds tracked assets and is a different thing.
    data_dir = Path(os.environ.get("DATA_DIR", BASE_DIR / "var"))
    data_dir.mkdir(parents=True, exist_ok=True)

    class Config(_media(data_dir)):
        APP_NAME = os.environ.get("APP_NAME", "Room")
        APP_TAGLINE = os.environ.get("APP_TAGLINE", "Self-hosted video meetings")
        # Where the About section's Source link points. Empty hides the link.
        SOURCE_URL = os.environ.get("SOURCE_URL", "https://github.com/hyprlab/room")

        SECRET_KEY = _secret_key(data_dir)
        SQLALCHEMY_DATABASE_URI = os.environ.get("DATABASE_URL", f"sqlite:///{data_dir / 'room.db'}")
        SQLALCHEMY_TRACK_MODIFICATIONS = False
        SQLALCHEMY_ENGINE_OPTIONS = {"pool_pre_ping": True}

        # The session cookie. SESSION_COOKIE_SECURE stays off by default because
        # the app is often reached over plain HTTP on a LAN; turn it on behind TLS.
        SESSION_COOKIE_NAME = _cookie_name("session", SECRET_KEY)
        REMEMBER_COOKIE_NAME = _cookie_name("remember", SECRET_KEY)
        SESSION_COOKIE_HTTPONLY = True
        SESSION_COOKIE_SAMESITE = "Lax"
        SESSION_COOKIE_SECURE = _flag("SESSION_COOKIE_SECURE", "0")
        REMEMBER_COOKIE_HTTPONLY = True
        REMEMBER_COOKIE_SAMESITE = "Lax"
        REMEMBER_COOKIE_SECURE = SESSION_COOKIE_SECURE

        # How many reverse proxies sit in front of the app (Cloudflare Tunnel,
        # Caddy, Traefik...). 0 trusts no X-Forwarded-* header at all. Setting it
        # higher than the real number lets a client spoof its own IP address.
        TRUST_PROXY = _int("TRUST_PROXY", 0)

        # Cloudflare Turnstile. Leave both unset to run without the challenge.
        TURNSTILE_SITE_KEY = os.environ.get("TURNSTILE_SITE_KEY", "")
        TURNSTILE_SECRET_KEY = os.environ.get("TURNSTILE_SECRET_KEY", "")

        # ——— Fresh-install defaults; an admin overrides these at runtime ———
        ALLOW_REGISTRATION = _flag("ALLOW_REGISTRATION", "1")
        # Background worker cadence, in minutes. 0 keeps the thread from starting.
        WORKER_MINUTES = _int("WORKER_MINUTES", 15)
        MAX_PARTICIPANTS = _int("MAX_PARTICIPANTS", 50)

    return Config


Config = from_environment()
