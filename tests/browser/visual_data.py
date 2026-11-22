"""The fixed data the visual baseline is drawn from: meetings in 2031, and
one past session with its attendance and chat, written straight into SQLite
so the codes, keys and dates are the same on every run."""

MEETINGS = [
    ("Weekly planning", "2031-03-03T09:00", "weekly", "Numbers from finance, then the plan for the week."),
    ("Design review", "2031-03-04T14:30", "none", ""),
    ("All hands", "2031-03-06T17:00", "monthly", "Questions in the chat, please."),
]
FIXED = [
    # theme: accounts start dark; "system" lets each shot draw both themes.
    "UPDATE users SET created_at = '2024-01-15 09:00:00.000000', host_key = '424242', theme = 'system'",
    "UPDATE users SET pmi = '5550001111' WHERE id = 1",
    "UPDATE meetings SET code = CAST(4000000000 + id AS TEXT), passcode = 'Abc' || id, "
    "created_at = '2024-03-01 09:00:00.000000'",
    "UPDATE meetings SET code = '5550001111' WHERE kind = 'personal'",
    "INSERT INTO meeting_sessions (meeting_id, room, state_json, host_started, peak, started_at, ended_at) "
    "VALUES (1, 'r1', '{}', 1, 3, '2024-03-02 15:00:00.000000', '2024-03-02 15:47:00.000000')",
    "INSERT INTO attendees (session_id, identity, name, role, status, can_record, feedback, created_at, "
    "left_at, seconds, user_id) VALUES "
    "(1, 'a1', 'Ada', 'host', 'left', 0, '', '2024-03-02 15:00:00.000000', '2024-03-02 15:47:00.000000', 2820, 1), "
    "(1, 'a2', 'Bo Diddley', 'attendee', 'left', 0, '', '2024-03-02 15:02:00.000000', "
    "'2024-03-02 15:40:00.000000', 2280, NULL)",
    'INSERT INTO chat_messages (session_id, sender, sender_name, "to", to_name, room, body, reactions_json, '
    "deleted, created_at) VALUES (1, 'a2', 'Bo Diddley', 'everyone', '', '', 'Can everyone see my screen?', "
    "'{}', 0, '2024-03-02 15:05:00.000000')",
]
