//! Chat, in the side panel (in a theater, beside the screen), as the web
//! app's (m-chat.js): each message with its reactions beneath it and the
//! message it answers above, and on hover a drawer at its corner with quick
//! reactions, any emoji (picker.rs) and Reply. A right-click (context.rs)
//! replies, reacts, copies, messages the sender privately or deletes.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, SharedString, Stateful, Window, div, px};
use room_core::models::{ChatMessage, local};
use room_core::protocol::REACTIONS;
use room_core::rt::io;
use serde_json::{Value, json};

use super::{EmojiFor, MeetingView, Panel, Pop};
use crate::motion::{QUICK, SMOOTH, arrive};
use crate::palette::Palette;
use crate::popover::anchor;
use crate::ui::{icon, icon_button, text_box, tip};

/// The widest a message's pill grows before its text wraps.
const BUBBLE_W: f32 = 250.;

fn key(what: &str, id: i64, n: impl std::fmt::Display) -> ElementId {
    ElementId::Name(SharedString::from(format!("chat-{what}-{id}-{n}")))
}

/// A message's reactions, in the order they came: emoji, and who.
fn reactions(m: &ChatMessage) -> Vec<(String, Vec<String>)> {
    let Some(all) = m.reactions.as_object() else { return Vec::new() };
    all.iter()
        .map(|(emoji, people)| {
            let people = people.as_array().map(|a| a.iter().filter_map(|p| p.as_str().map(str::to_owned)).collect());
            (emoji.clone(), people.unwrap_or_default())
        })
        .filter(|(_, people): &(String, Vec<String>)| !people.is_empty())
        .collect()
}

/// `who`'s `emoji` put on the message, or taken off when it was there, as
/// the server does it (chat.py), so it shows before the server answers.
fn toggle(m: &mut ChatMessage, emoji: &str, who: &str) {
    let mut all = m.reactions.as_object().cloned().unwrap_or_default();
    let mut people: Vec<Value> = all.get(emoji).and_then(Value::as_array).cloned().unwrap_or_default();
    match people.iter().position(|p| p.as_str() == Some(who)) {
        Some(i) => {
            people.remove(i);
        }
        None => people.push(json!(who)),
    }
    if people.is_empty() {
        all.remove(emoji);
    } else {
        all.insert(emoji.to_owned(), Value::Array(people));
    }
    m.reactions = Value::Object(all);
}

impl MeetingView {
    pub fn react_to_message(&mut self, id: i64, emoji: &str, cx: &mut Context<Self>) {
        if let Some(m) = self.chat.iter_mut().find(|m| m.id == id) {
            toggle(m, emoji, &self.me);
        }
        let (server, code, emoji) = (self.target.server.clone(), self.target.code.clone(), emoji.to_owned());
        cx.spawn(async move |this, cx| {
            let done = io(async move { server.react_chat(&code, id, &emoji).await }).await;
            let _ = this.update(cx, |this, cx| {
                if let Err(err) = done {
                    this.say(err.to_string(), cx);
                    this.load_chat(cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub fn delete_message(&mut self, id: i64, cx: &mut Context<Self>) {
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        self.run(async move { server.delete_chat(&code, id).await.map(|_| ()).map_err(|e| e.to_string()) }, cx);
    }

    /// The reactions under a message, each a pill I can add mine to.
    fn reaction_pills(&self, p: &Palette, m: &ChatMessage, cx: &mut Context<Self>) -> Option<Div> {
        let all = reactions(m);
        if all.is_empty() {
            return None;
        }
        let pills = all.into_iter().enumerate().map(|(i, (emoji, people))| {
            let mine = people.contains(&self.me);
            let (id, chosen) = (m.id, emoji.clone());
            div()
                .id(key("pill", m.id, i))
                .flex()
                .items_center()
                .gap(px(5.))
                .h(px(26.))
                .px(px(9.))
                .rounded_full()
                .border_1()
                .border_color(if mine { p.accent.opacity(0.75) } else { p.field })
                .bg(if mine { p.raised } else { p.field })
                .text_color(if mine { p.ink } else { p.muted })
                .hover(|s| s.bg(p.line))
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .on_click(cx.listener(move |this, _, _, cx| this.react_to_message(id, &chosen, cx)))
                .child(div().text_size(px(14.)).child(emoji))
                .child(people.len().to_string())
        });
        Some(crate::assets::emoji_fallback(div()).max_w(px(BUBBLE_W)).flex().flex_wrap().gap(px(5.)).children(pills))
    }

    /// The drawer at a message's corner, out while the pointer is on the
    /// message or on the drawer itself: quick reactions, any emoji, Reply.
    fn drawer(&self, p: &Palette, m: &ChatMessage, mine: bool, cx: &mut Context<Self>) -> Div {
        let id = m.id;
        let more = format!("chat-more-{id}");
        let button = |what: &str, glyph: &str, text: &'static str| {
            tip(
                div()
                    .id(key(what, id, 0))
                    .size(px(30.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(|s| s.bg(p.hover))
                    .child(icon(glyph, 16., p.muted)),
                text,
            )
        };
        let quick = REACTIONS.iter().enumerate().map(|(i, emoji)| {
            div()
                .id(key("quick", id, i))
                .size(px(30.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(16.))
                .hover(|s| s.bg(p.hover).text_size(px(19.)))
                .on_click(cx.listener(move |this, _, _, cx| this.react_to_message(id, emoji, cx)))
                .child(*emoji)
        });
        let drawer = crate::assets::emoji_fallback(div())
            .id(key("drawer-box", id, 0))
            .flex()
            .items_center()
            .gap(px(1.))
            .p(px(3.))
            .rounded_full()
            .bg(p.raised)
            .border_1()
            .border_color(p.line_strong)
            .shadow_lg()
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                if *over {
                    this.drawer_hovered = Some(id);
                    this.hovered_message = Some(id);
                } else if this.drawer_hovered == Some(id) {
                    this.drawer_hovered = None;
                }
                cx.notify();
            }))
            .children(quick)
            .child(button("more", "smile-plus", "Add reaction").relative().child(anchor(more.clone())).on_click(
                cx.listener(move |this, _, window, cx| {
                    this.open_picker(EmojiFor::Message(id), Some(&more), window, cx)
                }),
            ))
            .child(div().w(px(1.)).h(px(16.)).mx(px(3.)).bg(p.line_strong))
            .child(
                button("reply", "reply", "Reply")
                    .on_click(cx.listener(move |this, _, window, cx| this.start_reply(id, window, cx))),
            );
        let placed = div().absolute().top(px(-14.));
        let placed = if mine { placed.right(px(8.)) } else { placed.left(px(8.)) };
        placed.child(arrive(div().child(drawer), key("drawer", id, 0), -5., QUICK))
    }

    /// The line a reply quotes from the message it answers.
    fn quote(&self, p: &Palette, m: &ChatMessage) -> Option<Div> {
        let q = self.chat.iter().find(|q| Some(q.id) == m.reply_to)?;
        let text = if q.deleted {
            "Message deleted"
        } else if q.body.is_empty() {
            "File"
        } else {
            q.body.as_str()
        };
        Some(
            div()
                .my(px(2.))
                .pl(px(8.))
                .border_l_2()
                .border_color(p.faint)
                .min_w_0()
                .truncate()
                .text_size(px(12.5))
                .text_color(p.muted)
                .child(format!("{}: {text}", q.from_name)),
        )
    }

    /// Over the first of someone's messages in a row: their name (mine
    /// go without), whom it went to when not everyone, and the time.
    fn byline(&self, p: &Palette, m: &ChatMessage, mine: bool) -> Div {
        let when = local(&m.at).map(|t| t.format("%-I:%M %p").to_string()).unwrap_or_default();
        let to = match m.to.as_str() {
            "everyone" => None,
            _ if m.to_name.is_empty() => Some("to the hosts".to_owned()),
            _ if mine => Some(format!("to {}, privately", m.to_name)),
            _ => Some("to you, privately".to_owned()),
        };
        div()
            .flex()
            .gap(px(6.))
            .items_baseline()
            .px(px(4.))
            .when(!mine, |d| {
                d.child(div().text_size(px(12.5)).font_weight(FontWeight::BOLD).child(m.from_name.clone()))
            })
            .children(to.map(|t| div().text_size(px(11.5)).text_color(p.muted).child(t)))
            .child(div().text_size(px(11.5)).text_color(p.faint).child(when))
    }

    /// A message as iMessage draws one: a pill, mine on the right and
    /// everyone else's on the left, its reactions under it. `prev` is the
    /// message before, whose sender decides whether this one needs a byline.
    fn message(
        &self,
        p: &Palette,
        m: &ChatMessage,
        prev: Option<&ChatMessage>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (id, mine) = (m.id, m.from == self.me);
        let first = prev.is_none_or(|q| q.from != m.from || q.to != m.to);
        let body = if m.deleted { "Message deleted".to_owned() } else { m.body.clone() };
        let file =
            m.file.as_ref().map(|f| div().text_size(px(13.)).text_color(p.accent).child(format!("📎 {}", f.name)));
        let bubble = div()
            .max_w(px(BUBBLE_W))
            .px(px(12.))
            .py(px(7.))
            .rounded(px(17.))
            .bg(if mine { p.line_strong } else { p.raised })
            .flex()
            .flex_col()
            .gap(px(2.))
            .children(self.quote(p, m))
            .child(div().text_size(px(14.)).text_color(if m.deleted { p.faint } else { p.ink }).child(body))
            .children(file);
        let shown = (self.hovered_message == Some(id) || self.drawer_hovered == Some(id)) && !m.deleted;
        let el = crate::assets::emoji_fallback(div()).id(key("msg", m.id, 0));
        let el = if m.deleted { el } else { self.with_menu(el, Pop::Message(id), cx) };
        el.relative()
            .px(px(12.))
            .pt(px(if first { 12. } else { 3. }))
            .flex()
            .flex_col()
            .gap(px(3.))
            .when(mine, |d| d.items_end())
            .when(!mine, |d| d.items_start())
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                if *over {
                    this.hovered_message = Some(id);
                    // One drawer at a time: another's, kept out by the
                    // pointer resting on it, goes.
                    if this.drawer_hovered != Some(id) {
                        this.drawer_hovered = None;
                    }
                } else if this.hovered_message == Some(id) {
                    this.hovered_message = None;
                }
                cx.notify();
            }))
            .when(first, |d| d.child(self.byline(p, m, mine)))
            .child(bubble)
            .children(self.reaction_pills(p, m, cx))
            .when(shown, |d| d.child(self.drawer(p, m, mine, cx)))
    }

    /// A note over the message box (whom it goes to, what it answers),
    /// with a button that drops it.
    fn note(&self, p: &Palette, id: &'static str, glyph: &str, text: String, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(12.5))
            .text_color(p.muted)
            .child(icon(glyph, 14., p.muted))
            .child(div().flex_1().min_w_0().truncate().child(text))
            .child(icon_button(p, id, "close", 13.).rounded_full().on_click(cx.listener(move |this, _, _, cx| {
                if id == "note-to" {
                    this.chat_to = None;
                } else {
                    this.replying = None;
                }
                cx.notify();
            })))
    }

    /// The message box, with whom it goes to, the message it answers, and
    /// a button for any emoji.
    fn composer(&self, p: &Palette, input: &gpui_kit::Entity<InputState>, cx: &mut Context<Self>) -> Div {
        let to = self.chat_to.as_ref().map(|(who, name)| {
            let text = if who == "hosts" { "To the hosts".to_owned() } else { format!("To {name}, privately") };
            self.note(p, "note-to", "lock", text, cx)
        });
        let answering = self.replying.and_then(|id| self.chat.iter().find(|m| m.id == id));
        let reply = answering.map(|m| self.note(p, "note-reply", "reply", format!("Replying to {}", m.from_name), cx));
        let emoji =
            tip(icon_button(p, "chat-emoji", "smile", 18.), "Emoji").relative().child(anchor("chat-emoji")).on_click(
                cx.listener(|this, _, window, cx| this.open_picker(EmojiFor::Composer, Some("chat-emoji"), window, cx)),
            );
        div()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(to)
            .children(reply)
            .child(div().flex().items_center().gap(px(6.)).child(div().flex_1().child(text_box(p, input))).child(emoji))
    }

    /// Shows Chat with the message box ready to type in.
    fn focus_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_panel(Panel::Chat, cx);
        let input = self.chat_input(window, cx);
        input.update(cx, |i, cx| i.focus(window, cx));
        cx.notify();
    }

    /// Answers message `id`: privately when it was private, to the hosts
    /// when it went to them, else to everyone.
    pub fn start_reply(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = self.chat.iter().find(|m| m.id == id) else { return };
        self.chat_to = match m.to.as_str() {
            "everyone" => None,
            "hosts" => Some(("hosts".into(), String::new())),
            _ if m.from == self.me => Some((m.to.clone(), m.to_name.clone())),
            _ => Some((m.from.clone(), m.from_name.clone())),
        };
        self.replying = Some(id);
        self.focus_composer(window, cx);
    }

    /// Writes to `identity` privately from now on, until the note is closed.
    pub fn start_private(&mut self, identity: &str, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.chat_to = Some((identity.to_owned(), name.to_owned()));
        self.replying = None;
        self.focus_composer(window, cx);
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

    fn chat_input(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::Entity<InputState> {
        if let Some(input) = &self.chat_input {
            return input.clone();
        }
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Write a message"));
        self._subs.push(cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = ev {
                this.send_chat(window, cx);
            }
        }));
        self.chat_input = Some(input.clone());
        input
    }

    pub fn chat_panel(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let input = self.chat_input(window, cx);
        let messages: Vec<_> = self
            .chat
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let prev = i.checked_sub(1).and_then(|j| self.chat.get(j));
                arrive(div().child(self.message(p, m, prev, cx)), key("in", m.id, 0), 8., SMOOTH)
            })
            .collect();
        let chat_off = !self.is_host() && self.meta.state.get("chat").and_then(|v| v.as_str()) == Some("none");
        let composer = if chat_off {
            div().p(px(14.)).text_size(px(13.)).text_color(p.faint).child("The host has turned chat off.")
        } else {
            self.composer(p, &input, cx)
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.head(p, cx))
            .child(
                div()
                    .id("chat-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .pt(px(10.))
                    .pb(px(8.))
                    .flex()
                    .flex_col()
                    .children(messages),
            )
            .child(composer)
    }
}

#[cfg(test)]
mod tests {
    use super::{reactions, toggle};
    use room_core::models::ChatMessage;
    use serde_json::json;

    fn message() -> ChatMessage {
        serde_json::from_value(json!({
            "id": 1, "from": "a", "fromName": "A", "to": "everyone", "body": "hi",
            "reactions": {"👍": ["b"]}, "file": null, "at": "2026-12-08T10:00:00Z"
        }))
        .unwrap()
    }

    #[test]
    fn my_reaction_goes_on_and_comes_off() {
        let mut m = message();
        toggle(&mut m, "👍", "me");
        assert_eq!(reactions(&m), vec![("👍".to_owned(), vec!["b".to_owned(), "me".to_owned()])]);
        toggle(&mut m, "👍", "b");
        toggle(&mut m, "👍", "me");
        assert!(reactions(&m).is_empty());
        toggle(&mut m, "🎉", "me");
        assert_eq!(reactions(&m), vec![("🎉".to_owned(), vec!["me".to_owned()])]);
    }
}
