"""What a meeting is made of: the meeting (scheduled, instant, always
available with no set time, or a personal room), each time it runs (a session), the people in a session (attendees),
and what they leave behind: chat, files, polls, recordings and captions."""

import secrets
import string

from .models import db, dumps, loads, utcnow


def new_code() -> str:
    """A ten-digit meeting ID that never starts with 0, as people read it aloud."""
    while True:
        code = str(secrets.randbelow(9 * 10**9) + 10**9)
        if not Meeting.query.filter_by(code=code).first() and not _is_pmi(code):
            return code


def _is_pmi(code: str) -> bool:
    from .models import User

    return User.query.filter_by(pmi=code).first() is not None


def new_passcode() -> str:
    alphabet = string.ascii_letters + string.digits
    return "".join(secrets.choice(alphabet) for _ in range(8))


def new_identity() -> str:
    return secrets.token_hex(8)


def pretty_code(code: str) -> str:
    """123 456 7890, the way the ID is read out."""
    return f"{code[:3]} {code[3:6]} {code[6:]}" if len(code) == 10 else code


class JsonColumns:
    """state/options stored as JSON text, read and written as dicts."""

    def _get(self, column: str) -> dict:
        return loads(getattr(self, column))

    def _set(self, column: str, value: dict) -> None:
        setattr(self, column, dumps(value))


class Meeting(db.Model, JsonColumns):
    __tablename__ = "meetings"

    id = db.Column(db.Integer, primary_key=True)
    code = db.Column(db.String(12), unique=True, nullable=False, index=True)
    host_id = db.Column(db.Integer, db.ForeignKey("users.id", ondelete="CASCADE"), nullable=False, index=True)
    topic = db.Column(db.String(200), nullable=False)
    agenda = db.Column(db.Text, default="", nullable=False)
    kind = db.Column(db.String(10), default="scheduled", nullable=False)  # scheduled|instant|anytime|personal
    start_at = db.Column(db.DateTime)  # UTC; None but for scheduled
    duration = db.Column(db.Integer, default=60, nullable=False)  # minutes
    timezone = db.Column(db.String(64), default="UTC", nullable=False)
    recurrence = db.Column(db.String(10), default="none", nullable=False)  # none|daily|weekly|monthly
    passcode = db.Column(db.String(10), default="", nullable=False)
    alt_hosts = db.Column(db.Text, default="", nullable=False)  # emails, comma separated
    options_json = db.Column(db.Text, default="{}", nullable=False)
    deleted = db.Column(db.Boolean, default=False, nullable=False)
    created_at = db.Column(db.DateTime, default=utcnow, nullable=False)

    host = db.relationship(
        "User", backref=db.backref("meetings", cascade="all, delete-orphan", lazy="dynamic")
    )
    sessions = db.relationship(
        "MeetingSession", backref="meeting", cascade="all, delete-orphan", lazy="dynamic"
    )
    polls = db.relationship("Poll", backref="meeting", cascade="all, delete-orphan", lazy="dynamic")

    @property
    def options(self) -> dict:
        from .options import with_defaults

        return with_defaults(self._get("options_json"))

    @options.setter
    def options(self, value: dict) -> None:
        self._set("options_json", value)

    @property
    def pretty_code(self) -> str:
        return pretty_code(self.code)

    @property
    def live_session(self) -> "MeetingSession | None":
        return self.sessions.filter_by(ended_at=None).order_by(MeetingSession.id.desc()).first()

    def alt_host_emails(self) -> list[str]:
        return [e.strip().lower() for e in self.alt_hosts.split(",") if e.strip()]


class MeetingSession(db.Model, JsonColumns):
    """One run of a meeting: from the first person in to the last out, or to
    the host ending it. Its state (the in-meeting settings, spotlight,
    breakout rooms, recording) starts as the meeting's options."""

    __tablename__ = "meeting_sessions"

    id = db.Column(db.Integer, primary_key=True)
    meeting_id = db.Column(
        db.Integer, db.ForeignKey("meetings.id", ondelete="CASCADE"), nullable=False, index=True
    )
    room = db.Column(db.String(40), unique=True, nullable=False)
    state_json = db.Column(db.Text, default="{}", nullable=False)
    host_started = db.Column(db.Boolean, default=False, nullable=False)
    peak = db.Column(db.Integer, default=0, nullable=False)
    started_at = db.Column(db.DateTime, default=utcnow, nullable=False)
    ended_at = db.Column(db.DateTime, index=True)

    attendees = db.relationship("Attendee", backref="session", cascade="all, delete-orphan", lazy="dynamic")
    messages = db.relationship("ChatMessage", backref="session", cascade="all, delete-orphan", lazy="dynamic")

    @property
    def state(self) -> dict:
        return self._get("state_json")

    @state.setter
    def state(self, value: dict) -> None:
        self._set("state_json", value)

    def present(self):
        return self.attendees.filter(Attendee.status == "in")


class Attendee(db.Model):
    """A person in a session, signed in or a guest. ``identity`` is their
    name in LiveKit; ``key`` ties a guest's browser to them across reloads."""

    __tablename__ = "attendees"
    __table_args__ = (db.Index("ix_attendees_session_status", "session_id", "status"),)

    id = db.Column(db.Integer, primary_key=True)
    session_id = db.Column(
        db.Integer, db.ForeignKey("meeting_sessions.id", ondelete="CASCADE"), nullable=False
    )
    identity = db.Column(db.String(32), unique=True, nullable=False, default=new_identity)
    key = db.Column(db.String(64), index=True)
    user_id = db.Column(db.Integer, db.ForeignKey("users.id", ondelete="SET NULL"))
    name = db.Column(db.String(80), nullable=False)
    role = db.Column(db.String(10), default="attendee", nullable=False)  # host|cohost|attendee
    # waiting (in the waiting room), admitted (may connect), in (connected),
    # left, removed (may not come back), denied (turned away from waiting)
    status = db.Column(db.String(10), default="waiting", nullable=False)
    room = db.Column(db.String(40))  # the breakout room they are in, if any
    can_unmute = db.Column(db.Boolean)  # None follows the meeting setting
    can_share = db.Column(db.Boolean)
    can_video = db.Column(db.Boolean)
    can_record = db.Column(db.Boolean, default=False, nullable=False)
    hand_at = db.Column(db.DateTime)
    feedback = db.Column(db.String(12), default="", nullable=False)
    created_at = db.Column(db.DateTime, default=utcnow, nullable=False)
    joined_at = db.Column(db.DateTime)
    left_at = db.Column(db.DateTime)
    seconds = db.Column(db.Integer, default=0, nullable=False)

    user = db.relationship("User")

    @property
    def is_host(self) -> bool:
        return self.role in ("host", "cohost")


class ChatMessage(db.Model):
    __tablename__ = "chat_messages"

    id = db.Column(db.Integer, primary_key=True)
    session_id = db.Column(
        db.Integer, db.ForeignKey("meeting_sessions.id", ondelete="CASCADE"), nullable=False, index=True
    )
    sender = db.Column(db.String(32), nullable=False)
    sender_name = db.Column(db.String(80), nullable=False)
    to = db.Column(db.String(32), default="everyone", nullable=False)  # everyone|hosts|<identity>
    to_name = db.Column(db.String(80), default="", nullable=False)
    room = db.Column(db.String(40), default="", nullable=False)  # a breakout room, or "" for the main one
    body = db.Column(db.Text, default="", nullable=False)
    file_id = db.Column(db.Integer, db.ForeignKey("uploads.id", ondelete="SET NULL"))
    reply_to = db.Column(db.Integer)
    reactions_json = db.Column(db.Text, default="{}", nullable=False)
    deleted = db.Column(db.Boolean, default=False, nullable=False)
    created_at = db.Column(db.DateTime, default=utcnow, nullable=False)

    file = db.relationship("Upload")


class Upload(db.Model):
    """A file shared in chat, kept under DATA_DIR/uploads."""

    __tablename__ = "uploads"

    id = db.Column(db.Integer, primary_key=True)
    session_id = db.Column(
        db.Integer, db.ForeignKey("meeting_sessions.id", ondelete="CASCADE"), nullable=False
    )
    token = db.Column(db.String(32), unique=True, nullable=False, default=lambda: secrets.token_hex(16))
    name = db.Column(db.String(200), nullable=False)
    mime = db.Column(db.String(100), default="application/octet-stream", nullable=False)
    size = db.Column(db.Integer, default=0, nullable=False)
    created_at = db.Column(db.DateTime, default=utcnow, nullable=False)


class Poll(db.Model, JsonColumns):
    __tablename__ = "polls"

    id = db.Column(db.Integer, primary_key=True)
    meeting_id = db.Column(
        db.Integer, db.ForeignKey("meetings.id", ondelete="CASCADE"), nullable=False, index=True
    )
    title = db.Column(db.String(200), nullable=False)
    anonymous = db.Column(db.Boolean, default=False, nullable=False)
    questions_json = db.Column(db.Text, default="[]", nullable=False)
    status = db.Column(db.String(10), default="draft", nullable=False)  # draft|open|closed|shared
    session_id = db.Column(db.Integer)  # the session it was last launched in
    created_at = db.Column(db.DateTime, default=utcnow, nullable=False)

    votes = db.relationship("PollVote", backref="poll", cascade="all, delete-orphan", lazy="dynamic")


class PollVote(db.Model):
    __tablename__ = "poll_votes"
    __table_args__ = (db.UniqueConstraint("poll_id", "identity"),)

    id = db.Column(db.Integer, primary_key=True)
    poll_id = db.Column(db.Integer, db.ForeignKey("polls.id", ondelete="CASCADE"), nullable=False)
    identity = db.Column(db.String(32), nullable=False)
    name = db.Column(db.String(80), nullable=False)
    answers_json = db.Column(db.Text, default="[]", nullable=False)
    created_at = db.Column(db.DateTime, default=utcnow, nullable=False)


class Recording(db.Model):
    """A recording made in the browser and uploaded as it goes, kept under
    DATA_DIR/recordings."""

    __tablename__ = "recordings"

    id = db.Column(db.Integer, primary_key=True)
    meeting_id = db.Column(
        db.Integer, db.ForeignKey("meetings.id", ondelete="CASCADE"), nullable=False, index=True
    )
    session_id = db.Column(db.Integer, db.ForeignKey("meeting_sessions.id", ondelete="SET NULL"))
    token = db.Column(db.String(32), unique=True, nullable=False, default=lambda: secrets.token_hex(16))
    by_identity = db.Column(db.String(32), nullable=False)
    by_name = db.Column(db.String(80), nullable=False)
    mime = db.Column(db.String(60), default="video/webm", nullable=False)
    size = db.Column(db.Integer, default=0, nullable=False)
    seconds = db.Column(db.Integer, default=0, nullable=False)
    status = db.Column(db.String(10), default="recording", nullable=False)  # recording|done
    created_at = db.Column(db.DateTime, default=utcnow, nullable=False)

    meeting = db.relationship("Meeting", backref=db.backref("recordings", lazy="dynamic"))


class TranscriptLine(db.Model):
    """A finished caption line, kept as the session's transcript."""

    __tablename__ = "transcript_lines"

    id = db.Column(db.Integer, primary_key=True)
    session_id = db.Column(
        db.Integer, db.ForeignKey("meeting_sessions.id", ondelete="CASCADE"), nullable=False, index=True
    )
    identity = db.Column(db.String(32), nullable=False)
    name = db.Column(db.String(80), nullable=False)
    text = db.Column(db.Text, nullable=False)
    created_at = db.Column(db.DateTime, default=utcnow, nullable=False)
