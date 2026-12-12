//! Recording on this computer, as the browser's Record (m-recorder.js):
//! meetings are end-to-end encrypted, so a recording never goes to the
//! server. The server is told when it starts and stops, so everyone sees
//! that the meeting is being recorded, and refuses someone the host hasn't
//! let record. The file goes into Downloads as it is made, a WebM of the
//! stage's picture as the browser draws it and everyone's sound
//! (room_core::record).

use std::time::{Duration, Instant};

use room_core::record::{Face, Recording, Scene};
use serde_json::Value;

use super::{MeetingView, View};

#[derive(Default)]
pub struct RecordUi {
    pub on: Option<Recording>,
    since: Option<Instant>,
    starting: bool,
    /// Whether I was told that someone else records.
    told: bool,
}

/// The browser's name for it: the topic and when, with only what every
/// system takes in a file name.
fn file_name(topic: &str) -> String {
    let safe: String = topic.chars().filter(|c| c.is_alphanumeric() || " .,()&-_".contains(*c)).take(60).collect();
    let topic = if safe.trim().is_empty() { "Meeting" } else { safe.trim() };
    format!("{topic} {}.webm", chrono::Local::now().format("%Y-%m-%d %H%M"))
}

impl MeetingView {
    pub fn recording(&self) -> bool {
        self.record.on.is_some()
    }

    /// The Record icon blinks while I record, as on the web.
    pub fn record_blink(&self) -> bool {
        self.record.since.is_some_and(|s| (s.elapsed().as_millis() / 800) % 2 == 1)
    }

    /// Record in the tool bar and More, and Alt+R.
    pub fn toggle_record(&mut self, cx: &mut gpui_kit::Context<Self>) {
        if self.call.is_none() || self.record.starting {
            return;
        }
        if self.recording() {
            let (title, text) = ("Stop recording?".into(), "The recording is saved on this computer.".into());
            return self.confirm(title, text, "Stop recording", super::asks::Confirm::StopRecording, cx);
        }
        self.record.starting = true;
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        cx.spawn(async move |this, cx| {
            let told =
                room_core::rt::io(async move { server.recording(&code, true).await.map_err(|e| e.to_string()) }).await;
            let _ = this.update(cx, |this, cx| {
                this.record.starting = false;
                match told {
                    Ok(()) => this.begin_recording(cx),
                    Err(err) => this.say(err, cx),
                }
            });
        })
        .detach();
    }

    fn tell_server(&self, on: bool) {
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        room_core::rt::spawn(async move {
            let _ = server.recording(&code, on).await;
        });
    }

    fn begin_recording(&mut self, cx: &mut gpui_kit::Context<Self>) {
        let topic = if self.meta.topic.is_empty() {
            self.config.as_ref().map(|c| c.topic.clone()).unwrap_or_default()
        } else {
            self.meta.topic.clone()
        };
        let fonts = vec![crate::assets::font_file("Inter-SemiBold.ttf"), crate::assets::font_file("Inter-Bold.ttf")];
        let started = crate::downloads::create(&file_name(&topic)).and_then(|(_, file)| Recording::start(file, fonts));
        match started {
            Ok(rec) => {
                self.record.on = Some(rec);
                self.record.since = Some(Instant::now());
                self.record_follow();
                self.say("Recording to this computer", cx);
            }
            Err(err) => {
                self.tell_server(false);
                self.say(err, cx);
            }
        }
        cx.notify();
    }

    /// Stops, finishes the file and tells everyone.
    pub fn stop_recording(&mut self, cx: &mut gpui_kit::Context<Self>) {
        let Some(rec) = self.record.on.take() else { return };
        self.record.since = None;
        self.tell_server(false);
        cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn(async move { rec.finish() }).await;
            let _ = this.update(cx, |this, cx| {
                let said = if done.is_ok() {
                    "Recording saved on this computer"
                } else {
                    "Part of the recording couldn't be written to the file."
                };
                this.say(said, cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// The sounds to record, as tracks come and go.
    pub fn record_follow(&self) {
        if let (Some(rec), Some(call)) = (&self.record.on, &self.call) {
            rec.follow_sounds(&call.room);
        }
    }

    /// What the recording's picture shows now: the share on the stage with
    /// the faces beside it, or the speaker, or the gallery.
    pub fn record_scene(&self) {
        let Some(rec) = &self.record.on else { return };
        let screen = if self.is_theater() || self.board_shown() {
            None
        } else {
            let shares = self.shares();
            let chosen = self.chosen_share.clone().filter(|c| shares.iter().any(|s| &s.0 == c));
            let id = chosen.or_else(|| shares.last().map(|s| s.0.clone())).unwrap_or_default();
            match self.people.iter().find(|p| p.identity == id) {
                Some(p) if !p.local => p.screen.clone(),
                Some(_) => self.call.as_ref().and_then(|c| c.my_screen()),
                None => None,
            }
        };
        let mut people = self.tiles();
        let speaker = self.view == View::Speaker && screen.is_none();
        if speaker && let Some(main) = self.speaker() {
            people.retain(|p| p.identity != main.identity);
            people.insert(0, main);
        }
        let faces = people
            .into_iter()
            .map(|p| Face {
                feed: p.camera.clone(),
                initials: crate::ui::initials(&p.name),
                name: p.name.clone(),
                speaking: p.speaking,
                mirrored: p.local && self.choices.mirror,
            })
            .collect();
        rec.set_scene(Scene { screen, speaker_view: speaker, faces });
    }

    /// Someone else records: everyone is told once, as on the web.
    pub fn recording_news(&mut self) {
        let others: Vec<String> = self
            .meta
            .state
            .get("recording")
            .and_then(Value::as_object)
            .map(|r| {
                r.iter().filter(|(id, _)| **id != self.me).map(|(_, n)| n.as_str().unwrap_or("").to_owned()).collect()
            })
            .unwrap_or_default();
        let Some(first) = others.first() else {
            self.record.told = false;
            return;
        };
        if self.record.told {
            return;
        }
        self.record.told = true;
        let by = if first.is_empty() { String::new() } else { format!(" by {first}") };
        self.banner(format!("This meeting is being recorded{by}."), Vec::new(), Some(Duration::from_secs(8)));
    }
}

#[cfg(test)]
mod tests {
    use super::file_name;

    #[test]
    fn names_take_only_safe_characters() {
        let name = file_name("Plans: Q3/Q4 <draft>");
        assert!(name.starts_with("Plans Q3Q4 draft "));
        assert!(name.ends_with(".webm"));
        assert!(file_name("///").starts_with("Meeting "));
    }
}
