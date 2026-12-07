"""Database models.

Schema changes go through ``migrate()`` in ``migrations.py``: ``ALTER TABLE``
guarded by a column check, no migration framework. SQLite in one volume is the
whole storage story (see docs/ARCHITECTURE.md).
"""

import hashlib
import json
import secrets
from datetime import UTC, datetime

from flask_login import UserMixin
from flask_sqlalchemy import SQLAlchemy
from sqlalchemy import func
from werkzeug.security import check_password_hash, generate_password_hash

from . import database  # noqa: F401  (its SQLite connection listeners register on import)

db = SQLAlchemy()


def utcnow() -> datetime:
    """Naive UTC. SQLite has no timezone type, so everything stored is UTC and
    every comparison goes through this."""
    return datetime.now(UTC).replace(tzinfo=None)


class User(UserMixin, db.Model):
    __tablename__ = "users"

    id = db.Column(db.Integer, primary_key=True)
    username = db.Column(db.String(80), unique=True, nullable=False, index=True)  # an email address
    name = db.Column(db.String(120))
    password_hash = db.Column(db.String(256), nullable=False)
    is_admin = db.Column(db.Boolean, default=False, nullable=False)
    # Unused since Room became dark only (1.2); kept, as columns are never dropped.
    theme = db.Column(db.String(10), default="dark", nullable=False)
    # Preferences live on the account, not in localStorage, so they follow the
    # user to another browser.
    # The Personal Meeting ID and the host key that claims host in a meeting.
    pmi = db.Column(db.String(12), unique=True, index=True)
    host_key = db.Column(db.String(6))
    timezone = db.Column(db.String(64), default="UTC", nullable=False)
    avatar = db.Column(db.String(80))  # a file name under DATA_DIR/avatars
    # In-meeting preferences (prefs.py) and the defaults for new meetings
    # (meeting options), as JSON objects; missing keys take the defaults.
    prefs_json = db.Column(db.Text, default="{}", nullable=False)
    defaults_json = db.Column(db.Text, default="{}", nullable=False)
    created_at = db.Column(db.DateTime, default=utcnow, nullable=False)
    # Set by an admin who chose "Temporary" when adding the account: its user
    # chooses their own password before anything else (security.py).
    temporary_password = db.Column(db.Boolean, default=False, nullable=False)

    @classmethod
    def find(cls, username: str) -> "User | None":
        """The account with this email, whatever its case."""
        return cls.query.filter(func.lower(cls.username) == username.strip().lower()).first()

    @classmethod
    def create(
        cls,
        username: str,
        password: str,
        name: str | None = None,
        is_admin: bool = False,
        temporary: bool = False,
    ) -> "User":
        user = cls(username=username, name=name, is_admin=is_admin, host_key=new_host_key())
        user.set_password(password, temporary)
        db.session.add(user)
        db.session.commit()
        return user

    @property
    def display_name(self) -> str:
        return self.name or self.username

    @property
    def prefs(self) -> dict:
        return loads(self.prefs_json)

    @property
    def meeting_defaults(self) -> dict:
        return loads(self.defaults_json)

    def get_id(self) -> str:
        """What the session and the remember-me cookie hold: the id and a
        stamp of the password. A new password changes the stamp, so every
        other session and remember-me cookie of the account ends."""
        return f"{self.id}.{self.password_stamp}"

    @property
    def password_stamp(self) -> str:
        return hashlib.sha256(self.password_hash.encode()).hexdigest()[:12]

    def set_password(self, password: str, temporary: bool = False) -> None:
        """A temporary password is one an admin chose; any other is the
        account's own, so setting one ends the temporary one."""
        self.password_hash = generate_password_hash(password)
        self.temporary_password = temporary

    def check_password(self, password: str) -> bool:
        return check_password_hash(self.password_hash, password)


def loads(text: str | None) -> dict:
    """A JSON object column, or an empty one for anything else."""
    try:
        value = json.loads(text or "{}")
    except ValueError:
        return {}
    return value if isinstance(value, dict) else {}


def dumps(value: dict) -> str:
    return json.dumps(value, separators=(",", ":"))


def new_host_key() -> str:
    return f"{secrets.randbelow(10**6):06d}"


# No 0 or O, no 1, i, l or I: a password read off a screen is typed right.
PASSWORD_LETTERS = "abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789"


def new_password() -> str:
    """A strong password for an admin to hand over: 16 characters from 55,
    about 92 bits, in groups of four to read off and type."""
    return "-".join("".join(secrets.choice(PASSWORD_LETTERS) for _ in range(4)) for _ in range(4))


class Setting(db.Model):
    """Instance-wide key/value settings an admin edits at runtime.

    A stored value always wins over the matching environment variable, which
    is only the fresh-install default.
    """

    __tablename__ = "settings"

    key = db.Column(db.String(50), primary_key=True)
    value = db.Column(db.String(500), nullable=False)


def get_setting(key: str) -> str | None:
    row = db.session.get(Setting, key)
    return row.value if row else None


def int_setting(key: str, fallback: int) -> int:
    raw = get_setting(key)
    if raw is not None:
        try:
            return int(raw)
        except ValueError:
            pass
    return fallback


def set_setting(key: str, value: str) -> None:
    row = db.session.get(Setting, key)
    if row:
        row.value = value
    else:
        db.session.add(Setting(key=key, value=value))
    db.session.commit()
