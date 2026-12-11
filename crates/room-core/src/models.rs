//! What the server answers, as the API sends it (docs/API.md). Times are
//! UTC in ISO 8601; `local` shows them on this computer's clock.

use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Deserialize)]
pub struct Hello {
    pub app: String,
    pub name: String,
    pub version: String,
    pub csrf: String,
    pub me: Option<Me>,
    pub registration: bool,
    pub setup: bool,
    /// Whether it emails a link to set a forgotten password.
    #[serde(default)]
    pub resets: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Me {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub admin: bool,
    #[serde(default)]
    pub avatar: String,
    /// An admin's temporary password, to swap for the account's own before
    /// anything else (the server refuses every other call until then).
    #[serde(default, rename = "temporaryPassword")]
    pub temporary_password: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meeting {
    pub id: i64,
    pub code: String,
    pub pretty: String,
    pub topic: String,
    #[serde(default)]
    pub agenda: String,
    pub kind: String,
    pub start: Option<String>,
    pub duration: i64,
    #[serde(default)]
    pub recurrence: String,
    #[serde(default)]
    pub passcode: String,
    pub url: String,
    #[serde(default)]
    pub live: bool,
    #[serde(default)]
    pub theater: bool,
    /// When this occurrence starts, in the Home and Upcoming lists.
    pub at: Option<String>,
    /// The time zone its times are written in, as the schedule form shows.
    #[serde(default)]
    pub timezone: String,
    #[serde(default, rename = "altHosts")]
    pub alt_hosts: String,
    /// Its own options (options.py OPTIONS), as the schedule form edits them.
    #[serde(default)]
    pub options: serde_json::Map<String, Value>,
}

impl Meeting {
    pub fn starts(&self) -> Option<DateTime<Local>> {
        local(self.at.as_deref().or(self.start.as_deref())?)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Home {
    pub me: Me,
    /// Every meeting running on the server (api.py ``live_json``).
    #[serde(default)]
    pub live: Vec<LiveMeeting>,
    pub upcoming: Vec<Meeting>,
    pub anytime: Vec<Meeting>,
    pub personal: Meeting,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MeetingList {
    #[serde(default)]
    pub meetings: Vec<Meeting>,
    #[serde(default)]
    pub sessions: Vec<PastSession>,
    /// With the personal room: the account's host key.
    #[serde(default, rename = "hostKey")]
    pub host_key: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PastSession {
    pub id: i64,
    pub meeting_id: i64,
    pub topic: String,
    pub started: String,
    pub seconds: i64,
    pub people: i64,
    /// On a meeting's page: still going.
    #[serde(default)]
    pub running: bool,
    /// In a report: the meeting's ID as people read it.
    #[serde(default)]
    pub pretty: String,
}

/// A meeting its host shows on the sign-in page (`GET /api/v1/listed`).
#[derive(Clone, Debug, Deserialize)]
pub struct Listed {
    pub topic: String,
    pub code: String,
    pub start: String,
    pub duration: i64,
    #[serde(default)]
    pub live: bool,
}

/// A meeting's page (`GET /api/v1/meetings/<id>`).
#[derive(Clone, Debug, Deserialize)]
pub struct MeetingPage {
    pub meeting: Meeting,
    pub past: Vec<PastSession>,
}

/// Someone in a session's attendance.
#[derive(Clone, Debug, Deserialize)]
pub struct Attendee {
    pub name: String,
    pub account: String,
    pub role: String,
    pub joined: Option<String>,
    pub left: Option<String>,
    pub seconds: i64,
}

/// A session's report (`GET /api/v1/sessions/<id>`): its polls as the
/// meeting's polls are sent.
#[derive(Clone, Debug, Deserialize)]
pub struct Report {
    pub session: PastSession,
    pub people: Vec<Attendee>,
    pub polls: Vec<Value>,
    pub recordings: Vec<String>,
    pub csv: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Recording {
    pub token: String,
    pub topic: String,
    pub by: String,
    pub created: String,
    pub seconds: i64,
    pub size: i64,
    pub status: String,
    pub url: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Recordings {
    pub recordings: Vec<Recording>,
}

/// What the meeting page is given (`GET /api/v1/m/<code>`).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingConfig {
    pub code: String,
    pub pretty: String,
    pub topic: String,
    pub host: String,
    pub needs_passcode: bool,
    pub owner: bool,
    pub signed_in: bool,
    pub name: String,
    pub signal_port: u16,
    pub host_video: bool,
    pub participant_video: bool,
    pub mute_on_entry: bool,
    /// A theater: for watching something together (a server from before
    /// theaters has none).
    #[serde(default)]
    pub theater: bool,
    #[serde(default)]
    pub prefs: Value,
}

/// The answer to join, lobby and token: in (with the LiveKit token),
/// waiting, waiting for the host, ended or turned away.
#[derive(Clone, Debug, Deserialize)]
pub struct Entry {
    pub state: String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub room: String,
    #[serde(default)]
    pub identity: String,
    #[serde(default)]
    pub message: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: i64,
    pub from: String,
    pub from_name: String,
    pub to: String,
    #[serde(default)]
    pub to_name: String,
    pub body: String,
    #[serde(default)]
    pub deleted: bool,
    #[serde(default)]
    pub reactions: Value,
    pub file: Option<ChatFile>,
    pub at: String,
    /// The message this one answers.
    #[serde(default)]
    pub reply_to: Option<i64>,
    /// What the sealed body says, once opened (e2ee.rs): {"t": text,
    /// "f": a file's name, type, size and key}.
    #[serde(skip)]
    pub content: Option<Value>,
}

impl ChatMessage {
    /// The text, once opened.
    pub fn text(&self) -> Option<&str> {
        self.content.as_ref()?.get("t").and_then(Value::as_str)
    }

    /// The sealed file's own name, once opened.
    pub fn file_name(&self) -> Option<&str> {
        self.content.as_ref()?.get("f")?.get("name").and_then(Value::as_str)
    }

    /// The sealed file it carries, once opened: its name, type, size and
    /// the key that opens it.
    pub fn file_info(&self) -> Option<FileInfo> {
        serde_json::from_value(self.content.as_ref()?.get("f")?.clone()).ok()
    }

    /// What it says, as a line: its text, else its file's name.
    pub fn said(&self) -> String {
        if self.deleted {
            return "Message deleted".into();
        }
        match (self.text().filter(|t| !t.is_empty()), self.file_name()) {
            (Some(text), _) => text.to_owned(),
            (None, Some(name)) => name.to_owned(),
            _ if self.content.is_some() => String::new(),
            _ => "Encrypted message: it was sealed before you joined.".into(),
        }
    }
}

/// A file sent in chat, as its sealed message describes it (the web app's
/// m-seal.js sealFile): the key travels only inside the message.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FileInfo {
    pub name: String,
    #[serde(rename = "type", default)]
    pub mime: String,
    #[serde(default)]
    pub size: u64,
    pub k: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ChatFile {
    pub name: String,
    pub size: i64,
    pub url: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ChatHistory {
    pub messages: Vec<ChatMessage>,
}

/// Someone in the waiting room, as the host's list has them.
#[derive(Clone, Debug, Deserialize)]
pub struct Waiting {
    pub identity: String,
    pub name: String,
}

/// An ISO time from the server on this computer's clock.
/// An instant (UTC, ISO 8601) as a wall clock in the time zone `zone`
/// shows it: ("2026-12-14", "10:00 AM"), as the schedule form fills it.
pub fn wall_time(iso: &str, zone: &str) -> Option<(String, String)> {
    let fixed = if iso.ends_with('Z') || iso.contains('+') { iso.to_owned() } else { format!("{iso}Z") };
    let at: jiff::Timestamp = fixed.parse().ok()?;
    let zoned = at.in_tz(zone).ok()?;
    Some((zoned.strftime("%Y-%m-%d").to_string(), zoned.strftime("%-I:%M %p").to_string()))
}

pub fn local(iso: &str) -> Option<DateTime<Local>> {
    let fixed = if iso.ends_with('Z') || iso.contains('+') { iso.to_owned() } else { format!("{iso}Z") };
    DateTime::parse_from_rfc3339(&fixed).ok().map(|t| t.with_timezone(&Utc).with_timezone(&Local))
}

#[cfg(test)]
mod tests {
    use super::{local, wall_time};

    #[test]
    fn shows_an_instant_in_a_meetings_time_zone() {
        let at = wall_time("2026-12-14T15:00:00Z", "America/New_York");
        assert_eq!(at, Some(("2026-12-14".into(), "10:00 AM".into())));
        assert!(wall_time("2026-12-14T15:00:00Z", "Nowhere/Else").is_none());
    }

    #[test]
    fn reads_the_servers_times() {
        assert!(local("2026-12-05T10:00:00Z").is_some());
        assert!(local("2026-12-05T10:00:00.123456Z").is_some());
        assert!(local("not a time").is_none());
    }
}

/// What the settings window shows (`GET /api/v1/settings`).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub account: SettingsAccount,
    /// How new meetings start out, by option (options.py OPTIONS).
    pub defaults: serde_json::Map<String, Value>,
    /// What a theater starts with instead (options.py THEATER).
    #[serde(default)]
    pub theater_options: serde_json::Map<String, Value>,
    /// The person's meeting preferences (options.py PREFS).
    pub prefs: serde_json::Map<String, Value>,
    pub option_labels: std::collections::HashMap<String, String>,
    pub pref_labels: std::collections::HashMap<String, String>,
    pub timezones: Vec<String>,
    pub admin: Option<AdminSettings>,
    /// The Room the server runs.
    #[serde(default)]
    pub version: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsAccount {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub admin: bool,
    #[serde(default)]
    pub avatar: String,
    #[serde(default)]
    pub timezone: String,
    #[serde(default)]
    pub pmi: String,
    #[serde(default)]
    pub host_key: String,
    #[serde(default)]
    pub since: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminSettings {
    pub registration: bool,
    pub worker_minutes: i64,
    pub max_participants: i64,
    pub users: Vec<AdminUser>,
    pub turnstile: Turnstile,
    /// Settings, Email; none from a server older than it.
    #[serde(default)]
    pub mail: Option<Mail>,
    /// A strong password for the next user added; none from a server older
    /// than it.
    #[serde(default)]
    pub new_password: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct AdminUser {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub admin: bool,
    pub joined: String,
    pub meetings: i64,
    pub you: bool,
    /// Still on the temporary password an admin gave it.
    #[serde(default, rename = "temporaryPassword")]
    pub temporary_password: bool,
}

/// Settings, Server, Overview (`GET /api/v1/server`), for admins: the
/// web app's dashboard.
#[derive(Clone, Debug, Deserialize)]
pub struct ServerOverview {
    pub version: String,
    pub totals: Totals,
    pub live: Vec<LiveMeeting>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Totals {
    pub users: i64,
    pub meetings: i64,
    pub sessions_week: i64,
    pub minutes: i64,
    /// Bytes kept, of recordings and of files shared in chat.
    pub recordings: u64,
    pub uploads: u64,
}

/// A meeting running now. On Home its passcode comes only for one the
/// account hosts (`mine`); anyone else's asks for it on joining.
#[derive(Clone, Debug, Deserialize)]
pub struct LiveMeeting {
    pub id: i64,
    /// Its meeting, whose page the account may open where `mine`.
    #[serde(default, rename = "meetingId")]
    pub meeting_id: i64,
    pub topic: String,
    pub code: String,
    #[serde(default)]
    pub passcode: String,
    pub host: String,
    pub started: String,
    pub present: i64,
    #[serde(default)]
    pub theater: bool,
    #[serde(default)]
    pub mine: bool,
}

/// The mail server that sends links for forgotten passwords; its password
/// only as whether one is saved.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mail {
    pub host: String,
    pub port: String,
    pub security: String,
    pub username: String,
    pub from: String,
    pub has_password: bool,
    /// Where links in emails point.
    pub links: String,
    pub on: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Turnstile {
    pub on: bool,
    pub source: Option<String>,
    #[serde(default)]
    pub site_key: String,
    #[serde(default)]
    pub secret_hint: String,
}
