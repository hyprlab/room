//! The message box under the chat: it grows a line at a time as the text
//! does, up to 300 pixels, then scrolls. Enter sends and Shift+Enter starts
//! a new line. A message holds 4000 characters: the count shows from 3900,
//! yellow, and turns red at 4000, but typing goes on; sending something
//! longer offers to send it as several messages, cut where a paragraph, a
//! line, a sentence or a word ends. Beside it, any emoji (picker.rs) and a
//! file to send (files.rs).

use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Entity, FontWeight, Window, div, px};
use room_core::rt::io;
use serde_json::json;

use super::{EmojiFor, MeetingView};
use crate::palette::Palette;
use crate::popover::anchor;
use crate::ui::{ghost, icon, icon_button, primary, tip};

/// The most one message holds, in characters.
pub const LIMIT: usize = 4000;
/// From here the count shows.
const NEAR: usize = 3900;
const LINE_H: f32 = 20.;
/// Around the text, with the editor's own 8: one line makes the box as
/// tall as a theater's control bar (film_bar.rs BAR_H, and its border).
const FIELD_PY: f32 = 4.;
/// As many lines as fit in 300 pixels, with the box's padding.
const MOST_LINES: usize = 13;

/// `text` as messages of at most `limit` characters each, cut at the last
/// paragraph break before the limit, else the last line break, sentence
/// end or space, and mid-word only when a word is longer than a message.
pub fn split(text: &str, limit: usize) -> Vec<String> {
    let mut parts = Vec::new();
    let mut rest = text.trim();
    while rest.chars().count() > limit {
        let end = rest.char_indices().nth(limit).map_or(rest.len(), |(i, _)| i);
        let cut = cut_at(&rest[..end]).unwrap_or(end);
        parts.push(rest[..cut].trim_end().to_owned());
        rest = rest[cut..].trim_start();
    }
    if !rest.is_empty() {
        parts.push(rest.to_owned());
    }
    parts
}

/// Where in `head` to end a message: after the latest break, the stronger
/// kinds first, so long as it leaves at least half of `head` in the message.
fn cut_at(head: &str) -> Option<usize> {
    let half = head.len() / 2;
    let found = |pattern: &str, keep: usize| head.rfind(pattern).map(|i| i + keep).filter(|&i| i > half);
    found("\n\n", 0)
        .or_else(|| found("\n", 0))
        .or_else(|| ["。", ". ", "! ", "? "].iter().filter_map(|end| found(end, end.trim_end().len())).max())
        .or_else(|| found(" ", 0))
}

/// `n` with commas between its thousands: 2,000.
fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

impl MeetingView {
    pub fn chat_input(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<TextareaState> {
        if let Some(input) = &self.chat_input {
            return input.clone();
        }
        let input = cx.new(|cx| {
            TextareaState::new(window, cx).auto_grow(1, MOST_LINES).submit_on_enter(true).placeholder("Write a message")
        });
        self._subs.push(cx.subscribe_in(&input, window, |this, input, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { shift: false, .. } => this.send_chat(window, cx),
            InputEvent::Change => this.typed(input.read(cx).value().chars().count(), cx),
            _ => {}
        }));
        self.chat_input = Some(input.clone());
        input
    }

    /// The text came to `n` characters: the count shows near the limit,
    /// and the offer to split goes once the text fits again.
    fn typed(&mut self, n: usize, cx: &mut Context<Self>) {
        let before = self.typed;
        self.typed = n;
        if n <= LIMIT {
            self.split_offer = false;
        }
        if n >= NEAR || before >= NEAR {
            cx.notify();
        }
    }

    /// The message box says whom it writes to, before anything is typed.
    pub fn address(&mut self, input: &Entity<TextareaState>, window: &mut Window, cx: &mut Context<Self>) {
        let want = Self::placeholder(&self.convo());
        if self.placeholder_for != want {
            input.update(cx, |i, cx| i.set_placeholder(want.clone(), window, cx));
            self.placeholder_for = want;
        }
    }

    /// Adds `emoji` to the end of the message being written.
    pub fn type_emoji(&mut self, emoji: &str, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.chat_input(window, cx);
        let text = format!("{}{emoji}", input.read(cx).value());
        input.update(cx, |i, cx| {
            i.set_value(text, window, cx);
            i.focus(window, cx);
        });
    }

    /// Sends what is written, or, when it is longer than a message holds,
    /// offers to send it as several.
    pub fn send_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(input) = self.chat_input.clone() else { return };
        let text = input.read(cx).value().trim().to_owned();
        if text.is_empty() {
            return;
        }
        if text.chars().count() > LIMIT {
            self.split_offer = true;
            return cx.notify();
        }
        self.send_parts(vec![text], window, cx);
    }

    /// Sends `parts` to the conversation open, one message each, in order;
    /// the first answers the message being replied to.
    fn send_parts(&mut self, parts: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let to = self.talking_to.clone();
        // Sealed end to end before they leave (e2ee.rs).
        let sealed: Option<Vec<String>> = parts
            .iter()
            .map(|text| self.call.as_ref().and_then(|c| c.keys.seal_message(&to, &json!({"t": text}))))
            .collect();
        let Some(sealed) = sealed else {
            return self.say("The meeting's keys aren't ready yet. Try again in a moment.", cx);
        };
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        let mut reply_to = self.replying.take();
        cx.spawn(async move |this, cx| {
            for body in sealed {
                let (server, code, to, reply) = (server.clone(), code.clone(), to.clone(), reply_to.take());
                let sent = io(async move { server.send_chat(&code, &to, &body, reply).await }).await;
                let went = this.update(cx, |this, cx| match sent {
                    Ok(message) => {
                        this.add_chat(message);
                        cx.notify();
                        true
                    }
                    Err(err) => {
                        this.say(err.to_string(), cx);
                        false
                    }
                });
                if !matches!(went, Ok(true)) {
                    return;
                }
            }
        })
        .detach();
        self.split_offer = false;
        self.typed = 0;
        if let Some(input) = &self.chat_input {
            input.update(cx, |i, cx| i.set_value("", window, cx));
        }
    }

    /// Sends what is written as as many messages as it takes.
    fn send_split(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(input) = self.chat_input.clone() else { return };
        let parts = split(&input.read(cx).value(), LIMIT);
        self.send_parts(parts, window, cx);
    }

    /// Under the box near the limit: how long the message is, yellow near
    /// it and red from it on.
    fn length(&self, p: &Palette) -> Option<Div> {
        let n = self.typed;
        (n >= NEAR).then(|| {
            div()
                .flex()
                .justify_end()
                .px(px(4.))
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if n >= LIMIT { p.danger } else { p.accent })
                .child(format!("{}/{}", grouped(n), grouped(LIMIT)))
        })
    }

    /// Over the box, after Enter on a message too long: send it as several,
    /// or go back to it.
    fn split_note(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        if !self.split_offer {
            return None;
        }
        let input = self.chat_input.as_ref()?;
        let parts = split(&input.read(cx).value(), LIMIT).len();
        let text = format!("This is {} characters. A message holds up to {}.", grouped(self.typed), grouped(LIMIT));
        Some(
            div()
                .p(px(12.))
                .rounded(px(12.))
                .bg(p.surface)
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .text_size(px(13.))
                        .child(icon("info", 16., p.muted))
                        .child(div().flex_1().min_w_0().child(text)),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(
                            primary(p, "split-send", format!("Send as {parts} messages"), false)
                                .h(px(34.))
                                .text_size(px(13.5))
                                .on_click(cx.listener(|this, _, window, cx| this.send_split(window, cx))),
                        )
                        .child(ghost(p, "split-back", "Keep editing").h(px(34.)).text_size(px(13.5)).on_click(
                            cx.listener(|this, _, window, cx| {
                                this.split_offer = false;
                                if let Some(input) = this.chat_input.clone() {
                                    input.update(cx, |i, cx| i.focus(window, cx));
                                }
                                cx.notify();
                            }),
                        )),
                ),
        )
    }

    /// The message box, with the message it answers over it, buttons for any
    /// emoji and a file beside it, and its length under it near the limit.
    pub fn composer(&self, p: &Palette, input: &Entity<TextareaState>, cx: &mut Context<Self>) -> Div {
        let answering = self.replying.and_then(|id| self.chat.iter().find(|m| m.id == id));
        let reply = answering.map(|m| self.note(p, format!("Replying to {}", m.from_name), cx));
        let emoji =
            tip(icon_button(p, "chat-emoji", "smile", 18.), "Emoji").relative().child(anchor("chat-emoji")).on_click(
                cx.listener(|this, _, window, cx| this.open_picker(EmojiFor::Composer, Some("chat-emoji"), window, cx)),
            );
        // A file to send, unless the host has turned that off.
        let attach = self.may_send_files().then(|| {
            div().pb(px(7.)).child(
                tip(icon_button(p, "chat-attach", "attach", 18.), "Send a file")
                    .on_click(cx.listener(|this, _, _, cx| this.pick_file(cx))),
            )
        });
        let field = Textarea::new(input)
            .py(px(FIELD_PY))
            .bg(p.field)
            .rounded(px(10.))
            .text_size(px(14.5))
            .line_height(px(LINE_H));
        div()
            .p(px(12.))
            // In full screen, level with the toolbar beside it.
            .when(self.cinema.on, |d| d.pb(px(super::cinema::COMPOSER_PB)))
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(self.split_note(p, cx))
            .children(reply)
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(6.))
                    .child(div().flex_1().min_w_0().child(field))
                    .child(div().pb(px(7.)).child(emoji))
                    .children(attach),
            )
            .children(self.length(p))
    }
}

#[cfg(test)]
mod tests {
    use super::{grouped, split};

    #[test]
    fn counts_are_written_with_commas() {
        assert_eq!(grouped(950), "950");
        assert_eq!(grouped(2000), "2,000");
        assert_eq!(grouped(1234567), "1,234,567");
    }

    #[test]
    fn a_message_that_fits_goes_whole() {
        assert_eq!(split("  hello  ", 10), vec!["hello"]);
        assert!(split("   ", 10).is_empty());
    }

    #[test]
    fn a_long_one_is_cut_where_a_paragraph_a_sentence_or_a_word_ends() {
        let text = "First part here.\n\nSecond part. And more of it";
        assert_eq!(split(text, 20), vec!["First part here.", "Second part.", "And more of it"]);
        assert_eq!(split("One two. Three four five", 14), vec!["One two.", "Three four", "five"]);
    }

    #[test]
    fn a_word_longer_than_a_message_is_cut_where_it_must_be() {
        assert_eq!(split("abcdefghij", 4), vec!["abcd", "efgh", "ij"]);
        assert_eq!(split("ééééé", 2), vec!["éé", "éé", "é"]);
    }
}
