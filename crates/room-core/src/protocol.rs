//! A meeting as the server and the browsers describe it (docs/ARCHITECTURE.md,
//! "Meetings and media"): the room's metadata, which the server writes after
//! every host action; each person's attributes (role, raised hand,
//! feedback); the server's messages on topic "room"; and the messages
//! browsers send each other on their own topics.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value;

use crate::models::ChatMessage;

/// The room's metadata (sessions.metadata on the server).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Meta {
    pub code: String,
    pub topic: String,
    pub host: String,
    pub passcode: String,
    pub state: Value,
    pub roles: HashMap<String, String>,
    pub started: String,
}

impl Meta {
    pub fn parse(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    /// One of the in-meeting settings, as a switch.
    pub fn on(&self, key: &str) -> bool {
        self.state.get(key).and_then(Value::as_bool).unwrap_or(false)
    }

    /// A setting the meeting has on unless the host turned it off.
    pub fn allowed(&self, key: &str) -> bool {
        self.state.get(key).and_then(Value::as_bool) != Some(false)
    }

    pub fn spotlight(&self) -> Vec<String> {
        let list = self.state.get("spotlight").and_then(Value::as_array);
        list.map(|l| l.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()).unwrap_or_default()
    }

    pub fn recording(&self) -> bool {
        self.state.get("recording").and_then(Value::as_object).is_some_and(|r| !r.is_empty())
    }

    /// "host", "cohost" or "attendee".
    pub fn role(&self, identity: &str) -> &str {
        self.roles.get(identity).map_or("attendee", String::as_str)
    }
}

/// What every browser sees on a person (sessions.attributes).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attrs {
    pub role: String,
    /// When the hand went up, or empty.
    pub hand: String,
    pub feedback: String,
    pub signed_in: bool,
    pub avatar: String,
}

impl Attrs {
    pub fn from_map(map: &HashMap<String, String>) -> Self {
        let get = |k: &str| map.get(k).cloned().unwrap_or_default();
        Self {
            role: get("role"),
            hand: get("hand"),
            feedback: get("feedback"),
            signed_in: get("user") == "1",
            avatar: get("avatar"),
        }
    }

    pub fn is_host(&self) -> bool {
        matches!(self.role.as_str(), "host" | "cohost")
    }
}

/// A message from the server, on topic "room" (m-notices.js has the same).
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    Chat {
        message: ChatMessage,
    },
    ChatUpdate {
        message: ChatMessage,
    },
    Ended,
    Removed,
    ToWaiting,
    Waiting,
    Rights,
    Suspended,
    Host {
        identity: String,
        #[serde(default)]
        name: String,
    },
    Muted {
        #[serde(default)]
        what: String,
        #[serde(default)]
        from: String,
    },
    MutedAll {
        #[serde(default)]
        from: String,
    },
    Ask {
        what: String,
        #[serde(default)]
        from: String,
    },
    Broadcast {
        #[serde(default)]
        from: String,
        #[serde(default)]
        text: String,
    },
    Poll {
        poll: Value,
    },
    PollResults {
        poll: Value,
    },
    BreakoutMove {
        room: Option<Value>,
    },
    BreakoutClosing {
        #[serde(default)]
        seconds: i64,
    },
    Help {
        #[serde(default)]
        from: String,
        /// The breakout room asking, by its id.
        #[serde(default)]
        room: Option<i64>,
    },
    #[serde(other)]
    Other,
}

impl ServerMsg {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }
}

/// The emoji the reactions menu offers, as the web app's.
pub const REACTIONS: [&str; 6] = ["👏", "👍", "❤️", "😂", "😮", "🎉"];
/// A theater's reactions besides those, as the web app's m-reactions.js.
pub const THEATER_REACTIONS: [&str; 4] = ["🔥", "😭", "😱", "🍿"];

/// Feedback a person can show on their tile: value, emoji, words.
pub const FEEDBACK: [(&str, &str, &str); 5] = [
    ("yes", "✅", "Yes"),
    ("no", "❌", "No"),
    ("slow", "⏪", "Slow down"),
    ("fast", "⏩", "Go faster"),
    ("away", "☕", "I'm away"),
];

#[cfg(test)]
mod tests {
    use super::{Meta, ServerMsg};

    #[test]
    fn reads_the_servers_messages() {
        let msg = ServerMsg::parse(br#"{"type":"muted","what":"microphone","from":"Ada"}"#).unwrap();
        assert!(matches!(msg, ServerMsg::Muted { ref from, .. } if from == "Ada"));
        assert!(matches!(ServerMsg::parse(br#"{"type":"ended"}"#), Some(ServerMsg::Ended)));
        assert!(matches!(ServerMsg::parse(br#"{"type":"something new"}"#), Some(ServerMsg::Other)));
    }

    #[test]
    fn reads_the_rooms_metadata() {
        let meta = Meta::parse(
            r#"{"topic":"Standup","state":{"locked":true,"chat":false,"spotlight":["a"]},"roles":{"x":"host"}}"#,
        );
        assert!(meta.on("locked") && !meta.allowed("chat") && meta.allowed("reactions"));
        assert_eq!(meta.spotlight(), vec!["a".to_owned()]);
        assert_eq!((meta.role("x"), meta.role("y")), ("host", "attendee"));
    }
}
