//! What the app keeps on this computer between runs: the servers signed in
//! to, each with its cookies (which keep the account signed in), the one
//! last used, the name to join with as a guest, and the app's preferences.
//! One file only you can read: ~/.config/room/accounts.json on Linux.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::cookies::Jar;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub servers: Vec<SavedServer>,
    /// The origin of the server on screen.
    pub current: Option<String>,
    /// The name last joined with, offered next time.
    pub guest_name: String,
    pub prefs: Prefs,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedServer {
    pub url: String,
    /// The server's own name (Room, unless its admin named it).
    pub name: String,
    pub email: String,
    pub display_name: String,
    pub jar: Jar,
}

/// The app's own settings, which the web app keeps in the browser.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub camera: Option<String>,
    pub microphone: Option<String>,
    pub speaker: Option<String>,
    /// Join with the microphone off, and with the camera off.
    pub join_muted: bool,
    pub join_video_off: bool,
    /// Show my own video as a mirror, as Zoom does.
    pub mirror: bool,
    pub hide_self: bool,
    pub hide_no_video: bool,
    /// In a theater's full screen, the chat sits beside the film, which
    /// shrinks to make room, rather than over it.
    pub theater_chat_beside: bool,
    /// How solid the chat's background is there, from 0.1 to 1.
    pub theater_chat_shade: f32,
    /// The controls stay at the foot of a theater's full screen, rather
    /// than coming up only when the pointer nears it.
    pub theater_controls_pinned: bool,
    /// The film's controls stay on screen there, over the film's foot.
    pub theater_film_controls: bool,
    /// A guest's meeting preferences (options.py PREFS) beyond the ones
    /// above, as the web app keeps them in the browser for a guest.
    pub meeting: serde_json::Map<String, serde_json::Value>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            camera: None,
            microphone: None,
            speaker: None,
            join_muted: false,
            join_video_off: false,
            mirror: true,
            hide_self: false,
            hide_no_video: false,
            theater_chat_beside: false,
            theater_chat_shade: 0.85,
            theater_controls_pinned: false,
            theater_film_controls: false,
            meeting: serde_json::Map::new(),
        }
    }
}

fn path() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("ROOM_CONFIG_DIR") {
        return Some(PathBuf::from(dir).join("accounts.json"));
    }
    let dirs = directories::ProjectDirs::from("org", "hyprlab", "room")?;
    Some(dirs.config_dir().join("accounts.json"))
}

impl Saved {
    pub fn load() -> Self {
        path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let Ok(text) = serde_json::to_vec_pretty(self) else { return };
        let tmp = path.with_extension("json.new");
        if std::fs::write(&tmp, text).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
            }
            let _ = std::fs::rename(&tmp, &path);
        }
    }

    pub fn server(&self, url: &str) -> Option<&SavedServer> {
        self.servers.iter().find(|s| s.url == url)
    }

    /// Adds the server, or replaces what was kept for it.
    pub fn keep(&mut self, server: SavedServer) {
        self.current = Some(server.url.clone());
        match self.servers.iter_mut().find(|s| s.url == server.url) {
            Some(old) => *old = server,
            None => self.servers.push(server),
        }
    }

    pub fn forget(&mut self, url: &str) {
        self.servers.retain(|s| s.url != url);
        if self.current.as_deref() == Some(url) {
            self.current = self.servers.first().map(|s| s.url.clone());
        }
    }
}
