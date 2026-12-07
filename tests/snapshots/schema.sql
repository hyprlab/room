-- index ix_attendees_key
CREATE INDEX ix_attendees_key ON attendees ("key");

-- index ix_attendees_session_status
CREATE INDEX ix_attendees_session_status ON attendees (session_id, status);

-- index ix_chat_messages_session_id
CREATE INDEX ix_chat_messages_session_id ON chat_messages (session_id);

-- index ix_meeting_sessions_ended_at
CREATE INDEX ix_meeting_sessions_ended_at ON meeting_sessions (ended_at);

-- index ix_meeting_sessions_meeting_id
CREATE INDEX ix_meeting_sessions_meeting_id ON meeting_sessions (meeting_id);

-- index ix_meetings_code
CREATE UNIQUE INDEX ix_meetings_code ON meetings (code);

-- index ix_meetings_host_id
CREATE INDEX ix_meetings_host_id ON meetings (host_id);

-- index ix_polls_meeting_id
CREATE INDEX ix_polls_meeting_id ON polls (meeting_id);

-- index ix_recordings_meeting_id
CREATE INDEX ix_recordings_meeting_id ON recordings (meeting_id);

-- index ix_transcript_lines_session_id
CREATE INDEX ix_transcript_lines_session_id ON transcript_lines (session_id);

-- index ix_users_pmi
CREATE UNIQUE INDEX ix_users_pmi ON users (pmi);

-- index ix_users_username
CREATE UNIQUE INDEX ix_users_username ON users (username);

-- table attendees
CREATE TABLE attendees (
	id INTEGER NOT NULL,
	session_id INTEGER NOT NULL,
	identity VARCHAR(32) NOT NULL,
	"key" VARCHAR(64),
	user_id INTEGER,
	name VARCHAR(80) NOT NULL,
	role VARCHAR(10) NOT NULL,
	status VARCHAR(10) NOT NULL,
	room VARCHAR(40),
	can_unmute BOOLEAN,
	can_share BOOLEAN,
	can_video BOOLEAN,
	can_record BOOLEAN NOT NULL,
	hand_at DATETIME,
	feedback VARCHAR(12) NOT NULL,
	created_at DATETIME NOT NULL,
	joined_at DATETIME,
	left_at DATETIME,
	seconds INTEGER NOT NULL,
	PRIMARY KEY (id),
	FOREIGN KEY(session_id) REFERENCES meeting_sessions (id) ON DELETE CASCADE,
	UNIQUE (identity),
	FOREIGN KEY(user_id) REFERENCES users (id) ON DELETE SET NULL
);

-- table chat_messages
CREATE TABLE chat_messages (
	id INTEGER NOT NULL,
	session_id INTEGER NOT NULL,
	sender VARCHAR(32) NOT NULL,
	sender_name VARCHAR(80) NOT NULL,
	"to" VARCHAR(32) NOT NULL,
	to_name VARCHAR(80) NOT NULL,
	room VARCHAR(40) NOT NULL,
	body TEXT NOT NULL,
	file_id INTEGER,
	reply_to INTEGER,
	reactions_json TEXT NOT NULL,
	deleted BOOLEAN NOT NULL,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	FOREIGN KEY(session_id) REFERENCES meeting_sessions (id) ON DELETE CASCADE,
	FOREIGN KEY(file_id) REFERENCES uploads (id) ON DELETE SET NULL
);

-- table meeting_sessions
CREATE TABLE meeting_sessions (
	id INTEGER NOT NULL,
	meeting_id INTEGER NOT NULL,
	room VARCHAR(40) NOT NULL,
	state_json TEXT NOT NULL,
	host_started BOOLEAN NOT NULL,
	peak INTEGER NOT NULL,
	started_at DATETIME NOT NULL,
	ended_at DATETIME,
	PRIMARY KEY (id),
	FOREIGN KEY(meeting_id) REFERENCES meetings (id) ON DELETE CASCADE,
	UNIQUE (room)
);

-- table meetings
CREATE TABLE meetings (
	id INTEGER NOT NULL,
	code VARCHAR(12) NOT NULL,
	host_id INTEGER NOT NULL,
	topic VARCHAR(200) NOT NULL,
	agenda TEXT NOT NULL,
	kind VARCHAR(10) NOT NULL,
	start_at DATETIME,
	duration INTEGER NOT NULL,
	timezone VARCHAR(64) NOT NULL,
	recurrence VARCHAR(10) NOT NULL,
	passcode VARCHAR(10) NOT NULL,
	alt_hosts TEXT NOT NULL,
	options_json TEXT NOT NULL,
	deleted BOOLEAN NOT NULL,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	FOREIGN KEY(host_id) REFERENCES users (id) ON DELETE CASCADE
);

-- table poll_votes
CREATE TABLE poll_votes (
	id INTEGER NOT NULL,
	poll_id INTEGER NOT NULL,
	identity VARCHAR(32) NOT NULL,
	name VARCHAR(80) NOT NULL,
	answers_json TEXT NOT NULL,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	UNIQUE (poll_id, identity),
	FOREIGN KEY(poll_id) REFERENCES polls (id) ON DELETE CASCADE
);

-- table polls
CREATE TABLE polls (
	id INTEGER NOT NULL,
	meeting_id INTEGER NOT NULL,
	title VARCHAR(200) NOT NULL,
	anonymous BOOLEAN NOT NULL,
	questions_json TEXT NOT NULL,
	status VARCHAR(10) NOT NULL,
	session_id INTEGER,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	FOREIGN KEY(meeting_id) REFERENCES meetings (id) ON DELETE CASCADE
);

-- table recordings
CREATE TABLE recordings (
	id INTEGER NOT NULL,
	meeting_id INTEGER NOT NULL,
	session_id INTEGER,
	token VARCHAR(32) NOT NULL,
	by_identity VARCHAR(32) NOT NULL,
	by_name VARCHAR(80) NOT NULL,
	mime VARCHAR(60) NOT NULL,
	size INTEGER NOT NULL,
	seconds INTEGER NOT NULL,
	status VARCHAR(10) NOT NULL,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	FOREIGN KEY(meeting_id) REFERENCES meetings (id) ON DELETE CASCADE,
	FOREIGN KEY(session_id) REFERENCES meeting_sessions (id) ON DELETE SET NULL,
	UNIQUE (token)
);

-- table settings
CREATE TABLE settings (
	"key" VARCHAR(50) NOT NULL,
	value VARCHAR(500) NOT NULL,
	PRIMARY KEY ("key")
);

-- table transcript_lines
CREATE TABLE transcript_lines (
	id INTEGER NOT NULL,
	session_id INTEGER NOT NULL,
	identity VARCHAR(32) NOT NULL,
	name VARCHAR(80) NOT NULL,
	text TEXT NOT NULL,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	FOREIGN KEY(session_id) REFERENCES meeting_sessions (id) ON DELETE CASCADE
);

-- table uploads
CREATE TABLE uploads (
	id INTEGER NOT NULL,
	session_id INTEGER NOT NULL,
	token VARCHAR(32) NOT NULL,
	name VARCHAR(200) NOT NULL,
	mime VARCHAR(100) NOT NULL,
	size INTEGER NOT NULL,
	created_at DATETIME NOT NULL,
	PRIMARY KEY (id),
	FOREIGN KEY(session_id) REFERENCES meeting_sessions (id) ON DELETE CASCADE,
	UNIQUE (token)
);

-- table users
CREATE TABLE users (
	id INTEGER NOT NULL,
	username VARCHAR(80) NOT NULL,
	name VARCHAR(120),
	password_hash VARCHAR(256) NOT NULL,
	is_admin BOOLEAN NOT NULL,
	theme VARCHAR(10) NOT NULL,
	pmi VARCHAR(12),
	host_key VARCHAR(6),
	timezone VARCHAR(64) NOT NULL,
	avatar VARCHAR(80),
	prefs_json TEXT NOT NULL,
	defaults_json TEXT NOT NULL,
	created_at DATETIME NOT NULL,
	temporary_password BOOLEAN NOT NULL,
	PRIMARY KEY (id)
);
