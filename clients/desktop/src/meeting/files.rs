//! Files in chat, as the web app's (m-chat.js, m-seal.js): one chosen on
//! this computer is sealed with a key of its own, which travels only inside
//! its message, and sent to the conversation open; one received is fetched,
//! opened here and saved to Downloads. And the chat itself, saved there as
//! text, as the web app's Save chat writes it.

use gpui_kit::{Context, PathPromptOptions};
use room_core::e2ee::{open_file, seal_file};
use room_core::models::{ChatMessage, local};
use room_core::rt::io;
use serde_json::{Value, json};

use super::MeetingView;
use super::convos::{EVERYONE, HOSTS};

/// A file's type from its name, as a browser would give it.
fn mime_of(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or_default().to_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "zip" => "application/zip",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        _ => "application/octet-stream",
    }
}

/// Whom a message went to, as the saved chat says it.
fn to_label(m: &ChatMessage, me: &str) -> String {
    match m.to.as_str() {
        EVERYONE => "to Everyone".into(),
        HOSTS => "to Hosts".into(),
        to if to == me => "to You (privately)".into(),
        _ => format!("to {} (privately)", m.to_name),
    }
}

/// The chat as text: a line naming the meeting, then each message there is
/// to read, in order.
pub fn chat_text(title: &str, chat: &[ChatMessage], me: &str) -> String {
    let mut lines = vec![title.to_owned()];
    for m in chat.iter().filter(|m| !m.deleted && m.content.is_some()) {
        let at = local(&m.at).map(|t| t.format("%-I:%M:%S %p").to_string()).unwrap_or_default();
        let from = if m.from == me { "Me" } else { m.from_name.as_str() };
        lines.push(format!("{at} From {from} {}: {}", to_label(m, me), m.said()));
    }
    lines.join("\n") + "\n"
}

/// A size as the chat shows it: "12 KB", at least 1.
pub fn kilobytes(size: u64) -> String {
    format!("{} KB", (size as f64 / 1024.).round().max(1.))
}

impl MeetingView {
    /// Whether I may send a file: a host always, anyone else unless the
    /// host has turned it off.
    pub fn may_send_files(&self) -> bool {
        self.is_host() || self.meta.state.get("file_transfer").and_then(Value::as_bool) != Some(false)
    }

    /// Asks for a file, then sends it to the conversation open.
    pub fn pick_file(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Send this file".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let read = io(async move { std::fs::read(&path).map(|bytes| (path, bytes)) }).await;
            let _ = this.update(cx, |this, cx| match read {
                Ok((path, bytes)) => {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    this.send_file(name, bytes, cx);
                }
                Err(err) => this.say(err.to_string(), cx),
            });
        })
        .detach();
    }

    fn send_file(&mut self, name: String, bytes: Vec<u8>, cx: &mut Context<Self>) {
        let to = self.talking_to.clone();
        let (sealed, key) = seal_file(&bytes);
        let info = json!({"name": name, "type": mime_of(&name), "size": bytes.len(), "k": key});
        let body = self.call.as_ref().and_then(|c| c.keys.seal_message(&to, &json!({"t": "", "f": info})));
        let Some(body) = body else {
            return self.say("The meeting's keys aren't ready yet. Try again in a moment.", cx);
        };
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        cx.spawn(async move |this, cx| {
            let sent = io(async move { server.send_chat_file(&code, &to, &body, sealed).await }).await;
            let _ = this.update(cx, |this, cx| match sent {
                Ok(message) => {
                    this.add_chat(message);
                    cx.notify();
                }
                Err(err) => this.say(err.to_string(), cx),
            });
        })
        .detach();
    }

    /// Fetches message `id`'s file, opens it and saves it to Downloads.
    pub fn save_file(&mut self, id: i64, cx: &mut Context<Self>) {
        let Some(m) = self.chat.iter().find(|m| m.id == id) else { return };
        let (Some(info), Some(file)) = (m.file_info(), m.file.clone()) else { return };
        let server = self.target.server.clone();
        self.say(format!("Downloading {}…", info.name), cx);
        cx.spawn(async move |this, cx| {
            let saved = io(async move {
                let sealed = server.download(&file.url).await.map_err(|_| "The file is no longer here.".to_owned())?;
                let bytes = open_file(&sealed, &info.k).ok_or("The file couldn't be opened.")?;
                crate::downloads::save(&info.name, &bytes)
            })
            .await;
            let _ = this.update(cx, |this, cx| match saved {
                Ok(path) => this.say(format!("Saved to {}", path.display()), cx),
                Err(err) => this.say(err, cx),
            });
        })
        .detach();
    }

    /// Saves the chat as text to Downloads, as chat-<meeting>.txt.
    pub fn save_chat(&mut self, cx: &mut Context<Self>) {
        let (topic, pretty) = match &self.config {
            Some(c) => (c.topic.clone(), c.pretty.clone()),
            None => (self.meta.topic.clone(), self.target.code.clone()),
        };
        let text = chat_text(&format!("{topic}, meeting {pretty}"), &self.chat, &self.me);
        match crate::downloads::save(&format!("chat-{}.txt", self.target.code), text.as_bytes()) {
            Ok(path) => self.say(format!("Saved to {}", path.display()), cx),
            Err(err) => self.say(err, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(id: i64, from: &str, to: &str, text: &str) -> ChatMessage {
        let mut m: ChatMessage = serde_json::from_value(json!({
            "id": id, "from": from, "fromName": from.to_uppercase(), "to": to, "toName": to.to_uppercase(),
            "body": "x", "reactions": {}, "file": null, "at": "2026-12-11T10:00:00Z"
        }))
        .unwrap();
        m.content = Some(json!({"t": text}));
        m
    }

    #[test]
    fn the_saved_chat_says_who_wrote_to_whom() {
        let chat =
            [message(1, "ann", "everyone", "hi"), message(2, "me", "ann", "psst"), message(3, "ann", "me", "ok")];
        let text = chat_text("Standup, meeting 123", &chat, "me");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "Standup, meeting 123");
        assert!(lines[1].ends_with("From ANN to Everyone: hi"), "{}", lines[1]);
        assert!(lines[2].ends_with("From Me to ANN (privately): psst"), "{}", lines[2]);
        assert!(lines[3].ends_with("From ANN to You (privately): ok"), "{}", lines[3]);
    }

    #[test]
    fn sizes_and_types_read_as_a_browser_gives_them() {
        assert_eq!(kilobytes(10), "1 KB");
        assert_eq!(kilobytes(12_800), "13 KB");
        assert_eq!(mime_of("Photo.JPG"), "image/jpeg");
        assert_eq!(mime_of("notes"), "application/octet-stream");
    }
}
