//! Chat, in the side panel (in a theater, beside the screen), as the web
//! app's (m-chat.js): each message with its reactions beneath it, and on
//! hover a drawer of quick reactions slides out at its corner, with Delete
//! for my own messages, and for a host anyone's.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, SharedString, Stateful, Window, div, px};
use room_core::models::{ChatMessage, local};
use room_core::protocol::REACTIONS;
use room_core::rt::io;
use serde_json::{Value, json};

use super::MeetingView;
use crate::motion::{QUICK, SMOOTH, arrive};
use crate::palette::Palette;
use crate::ui::{icon, text_box};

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

    fn delete_message(&mut self, id: i64, cx: &mut Context<Self>) {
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
                .cursor_pointer()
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
        Some(crate::assets::emoji_fallback(div()).mt(px(4.)).flex().flex_wrap().gap(px(5.)).children(pills))
    }

    /// The drawer of quick reactions at a message's corner, out on hover.
    fn drawer(&self, p: &Palette, m: &ChatMessage, cx: &mut Context<Self>) -> Div {
        let id = m.id;
        let mut drawer = crate::assets::emoji_fallback(div())
            .flex()
            .items_center()
            .gap(px(1.))
            .p(px(3.))
            .rounded_full()
            .bg(p.surface)
            .shadow_lg()
            .children(REACTIONS.iter().enumerate().map(|(i, emoji)| {
                div()
                    .id(key("quick", id, i))
                    .size(px(30.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(16.))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.hover).text_size(px(19.)))
                    .on_click(cx.listener(move |this, _, _, cx| this.react_to_message(id, emoji, cx)))
                    .child(*emoji)
            }));
        if m.from == self.me || self.is_host() {
            drawer = drawer.child(div().w(px(1.)).h(px(16.)).mx(px(3.)).bg(p.line_strong)).child(
                div()
                    .id(key("delete", id, 0))
                    .size(px(30.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(p.danger.opacity(0.16)))
                    .on_click(cx.listener(move |this, _, _, cx| this.delete_message(id, cx)))
                    .child(icon("delete", 15., p.muted)),
            );
        }
        div().absolute().top(px(-16.)).right(px(8.)).child(arrive(drawer, key("drawer", id, 0), -5., QUICK))
    }

    fn message(&self, p: &Palette, m: &ChatMessage, cx: &mut Context<Self>) -> Stateful<Div> {
        let when = local(&m.at).map(|t| t.format("%-I:%M %p").to_string()).unwrap_or_default();
        let to = match m.to.as_str() {
            "everyone" => String::new(),
            _ if m.to_name.is_empty() => " to hosts".into(),
            _ => format!(" to {}", m.to_name),
        };
        let name = if m.from == self.me { "Me".to_owned() } else { m.from_name.clone() };
        let body = if m.deleted { "This message was deleted.".to_owned() } else { m.body.clone() };
        let file =
            m.file.as_ref().map(|f| div().text_size(px(13.)).text_color(p.accent).child(format!("📎 {}", f.name)));
        let hovered = self.hovered_message == Some(m.id) && !m.deleted;
        let id = m.id;
        crate::assets::emoji_fallback(div())
            .id(key("msg", m.id, 0))
            .relative()
            .mx(px(8.))
            .px(px(10.))
            .py(px(7.))
            .rounded(px(12.))
            .when(hovered, |d| d.bg(p.hover))
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                if *over {
                    this.hovered_message = Some(id);
                } else if this.hovered_message == Some(id) {
                    this.hovered_message = None;
                }
                cx.notify();
            }))
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .items_baseline()
                    .child(div().text_size(px(13.)).font_weight(FontWeight::BOLD).child(format!("{name}{to}")))
                    .child(div().text_size(px(11.5)).text_color(p.faint).child(when)),
            )
            .child(div().text_size(px(14.)).text_color(if m.deleted { p.faint } else { p.ink }).child(body))
            .children(file)
            .children(self.reaction_pills(p, m, cx))
            .when(hovered, |d| d.child(self.drawer(p, m, cx)))
    }

    fn chat_input(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::Entity<InputState> {
        if let Some(input) = &self.chat_input {
            return input.clone();
        }
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Message everyone"));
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
            .map(|m| arrive(div().child(self.message(p, m, cx)), key("in", m.id, 0), 8., SMOOTH))
            .collect();
        let chat_off = !self.is_host() && self.meta.state.get("chat").and_then(|v| v.as_str()) == Some("none");
        let composer = if chat_off {
            div().p(px(14.)).text_size(px(13.)).text_color(p.faint).child("The host has turned chat off.")
        } else {
            div().p(px(12.)).child(text_box(p, &input))
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.head(p, "Chat".into(), cx))
            .child(
                div()
                    .id("chat-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .pt(px(18.))
                    .pb(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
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
