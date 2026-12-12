//! Live captions and the transcript, as the web app's (m-captions.js,
//! m-caption-panel.js). Each speaker's own computer turns their speech
//! into text and sends it to the room, end-to-end encrypted; everyone with
//! captions on sees it over the stage, and finished lines go to their own
//! transcript, kept on this computer only. A recognizer in the cloud would
//! hear the meeting, so a computer that can't turn speech into text itself
//! makes no captions, as a browser without one on the computer; this app
//! is one, so others' captions show and its own speech gets none.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{AppContext, Context, Div, Entity, FontWeight, Window, div, px};
use room_core::models::local;
use serde_json::{Value, json};

use super::MeetingView;
use crate::palette::Palette;
use crate::ui::text_box;

/// A caption on the stage: whose, what, and until when.
struct Line {
    identity: String,
    name: String,
    text: String,
    until: Instant,
}

#[derive(Default)]
pub struct CaptionsUi {
    pub shown: bool,
    told: bool,
    wanters: HashSet<String>,
    lines: Vec<Line>,
    /// What has been said with captions on since I joined: who, what, when.
    pub transcript: Vec<(String, String, String)>,
    search: Option<Entity<InputState>>,
}

impl MeetingView {
    fn captions_allowed(&self) -> bool {
        self.meta.state.get("captions").and_then(Value::as_bool) != Some(false) || self.is_host()
    }

    fn announce_captions(&self) {
        if let Some(call) = self.call.clone() {
            let data = json!({"want": self.captions.shown});
            room_core::rt::spawn(async move { call.send_peer("caption-want", &data, true).await });
        }
    }

    pub fn set_captions(&mut self, on: bool, cx: &mut Context<Self>) {
        if on && !self.captions_allowed() {
            return self.say("The host has turned captions off.", cx);
        }
        self.captions.shown = on;
        if !on {
            self.captions.lines.clear();
        }
        self.announce_captions();
        if on && !self.captions.told {
            self.captions.told = true;
            self.say(
                "This app can't turn speech into text on this computer, so it makes no captions, to keep the meeting encrypted. Others' captions still show.",
                cx,
            );
        }
        cx.notify();
    }

    /// Captions on from joining, when Settings says so.
    pub fn captions_joined(&mut self, cx: &mut Context<Self>) {
        self.captions.wanters.clear();
        if self.choices.captions || self.captions.shown {
            self.set_captions(true, cx);
        }
    }

    /// Someone's caption arrived: on the stage, and when finished, in the
    /// transcript.
    pub fn caption_news(&mut self, from: &str, data: &Value) {
        let Some(text) = data.get("text").and_then(Value::as_str) else { return };
        let text: String = text.chars().take(500).collect();
        let name = self.people.iter().find(|p| p.identity == from).map(|p| p.name.clone()).unwrap_or_default();
        let done = data.get("final").and_then(Value::as_bool).unwrap_or(false);
        if done {
            let at = chrono::Local::now().to_rfc3339();
            self.captions.transcript.push((name.clone(), text.clone(), at));
        }
        if !self.captions.shown || text.is_empty() {
            return;
        }
        let until = Instant::now() + Duration::from_secs(if done { 5 } else { 8 });
        self.captions.lines.retain(|l| l.identity != from);
        self.captions.lines.push(Line { identity: from.to_owned(), name, text, until });
        while self.captions.lines.len() > 3 {
            self.captions.lines.remove(0);
        }
    }

    pub fn caption_want(&mut self, from: &str, data: &Value) {
        if data.get("want").and_then(Value::as_bool).unwrap_or(false) {
            self.captions.wanters.insert(from.to_owned());
        } else {
            self.captions.wanters.remove(from);
        }
    }

    /// The captions over the stage's foot, while they last.
    pub fn captions_view(&self, w: f32) -> Option<Div> {
        let now = Instant::now();
        let lines: Vec<Div> = self
            .captions
            .lines
            .iter()
            .filter(|l| self.captions.shown && l.until > now)
            .map(|l| {
                div()
                    .max_w_full()
                    .px(px(12.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .bg(gpui_kit::black().opacity(0.78))
                    .text_color(gpui_kit::white())
                    .text_size(px(16.))
                    .child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .child(div().font_weight(FontWeight::BOLD).child(l.name.clone()))
                            .child(l.text.clone()),
                    )
            })
            .collect();
        (!lines.is_empty()).then(|| {
            div()
                .absolute()
                .bottom(px(18.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(div().w(px((w - 24.).min(880.))).flex().flex_col().items_center().gap(px(4.)).children(lines))
        })
    }

    fn transcript_search(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(input) = &self.captions.search {
            return input.clone();
        }
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Search the transcript"));
        self._subs.push(cx.subscribe(&input, |_, _, ev: &InputEvent, cx| {
            if let InputEvent::Change = ev {
                cx.notify();
            }
        }));
        self.captions.search = Some(input.clone());
        input
    }

    /// The transcript as text, as the web app saves it.
    fn transcript_text(&self) -> String {
        let lines: Vec<String> = self
            .captions
            .transcript
            .iter()
            .map(|(name, text, at)| {
                let when = local(at).map(|t| t.format("%-I:%M:%S %p").to_string()).unwrap_or_default();
                format!("{when} {name}: {text}")
            })
            .collect();
        lines.join("\n") + "\n"
    }

    fn save_transcript(&mut self, cx: &mut Context<Self>) {
        let text = self.transcript_text();
        match crate::downloads::save(&format!("transcript-{}.txt", self.target.code), text.as_bytes()) {
            Ok(path) => self.say(format!("Saved to {}", path.display()), cx),
            Err(err) => self.say(err, cx),
        }
    }

    pub fn transcript_body(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let search = self.transcript_search(window, cx);
        let query = search.read(cx).value().trim().to_lowercase();
        let rows: Vec<Div> = self
            .captions
            .transcript
            .iter()
            .filter(|(name, text, _)| query.is_empty() || format!("{name} {text}").to_lowercase().contains(&query))
            .map(|(name, text, at)| {
                let when = local(at).map(|t| t.format("%-I:%M:%S %p").to_string()).unwrap_or_default();
                div()
                    .px(px(10.))
                    .py(px(7.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .items_baseline()
                            .child(div().text_size(px(12.5)).font_weight(FontWeight::BOLD).child(name.clone()))
                            .child(div().text_size(px(12.)).text_color(p.faint).child(when)),
                    )
                    .child(div().text_size(px(14.)).child(text.clone()))
            })
            .collect();
        let empty = rows.is_empty().then(|| {
            let words = if self.captions.transcript.is_empty() {
                "Nothing yet. Turn on captions to start the transcript."
            } else {
                "Nothing matches."
            };
            div().py(px(18.)).px(px(8.)).text_center().text_color(p.faint).text_size(px(13.)).child(words)
        });
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(div().px(px(8.)).pt(px(8.)).child(text_box(p, &search)))
            .child(
                div().id("transcript").flex_1().min_h_0().overflow_y_scroll().p(px(8.)).children(rows).children(empty),
            )
            .child(
                div().p(px(10.)).flex().child(
                    crate::ui::ghost(p, "save-transcript", "Save transcript")
                        .flex_1()
                        .h(px(34.))
                        .justify_center()
                        .on_click(cx.listener(|this, _, _, cx| this.save_transcript(cx))),
                ),
            )
    }

    pub fn captions_offered(&self) -> bool {
        self.meta.state.get("captions").and_then(Value::as_bool) != Some(false)
    }
}
