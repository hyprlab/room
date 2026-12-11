//! Conversations, as Zoom's chat has them: over the messages a row of
//! circles, Everyone first, then the hosts once anyone has written to them,
//! then each person there's a private chat with, each with what's unread in
//! it. A private chat someone else starts appears in the row as its first
//! message arrives. The circle chosen decides which messages show and whom
//! the next one goes to, and the line under the row says who can read them.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, SharedString, Stateful, div, px};
use room_core::models::ChatMessage;

use super::{MeetingView, Panel, Pop};
use crate::palette::Palette;
use crate::popover::anchor;
use crate::ui::{avatar, count, icon, menu_heading, menu_panel, tip};

pub const EVERYONE: &str = "everyone";
pub const HOSTS: &str = "hosts";
const FACE: f32 = 38.;

/// The conversation a message is part of: everyone's, the hosts', or the
/// private one with the other person, named by their identity.
pub fn convo_of(m: &ChatMessage, me: &str) -> String {
    match m.to.as_str() {
        EVERYONE | HOSTS => m.to.clone(),
        _ if m.from == me => m.to.clone(),
        _ => m.from.clone(),
    }
}

/// One circle in the row: the conversation's key and whom it is with.
#[derive(Clone, Debug, PartialEq)]
pub struct Convo {
    pub key: String,
    pub name: String,
}

impl Convo {
    fn new(key: &str, name: &str) -> Self {
        Convo { key: key.to_owned(), name: name.to_owned() }
    }

    pub fn private(&self) -> bool {
        self.key != EVERYONE && self.key != HOSTS
    }
}

/// Everyone first, then the conversations in the order they began: from
/// the messages, then those opened with nothing said yet.
pub fn gather(chat: &[ChatMessage], me: &str, started: &[Convo]) -> Vec<Convo> {
    let mut all = vec![Convo::new(EVERYONE, "Everyone")];
    let from_messages = chat.iter().map(|m| {
        let key = convo_of(m, me);
        let name = match key.as_str() {
            HOSTS => "Hosts",
            _ if m.from == me => m.to_name.as_str(),
            _ => m.from_name.as_str(),
        };
        Convo::new(&key, name)
    });
    for c in from_messages.chain(started.iter().cloned()) {
        if !all.iter().any(|a| a.key == c.key) {
            all.push(c);
        }
    }
    all
}

impl MeetingView {
    /// The conversations, each named as its person is called now.
    pub fn convos(&self) -> Vec<Convo> {
        let mut all = gather(&self.chat, &self.me, &self.started);
        for c in all.iter_mut().filter(|c| c.private()) {
            if let Some(person) = self.people.iter().find(|p| p.identity == c.key) {
                c.name = person.name.clone();
            }
        }
        all
    }

    /// The conversation being written in.
    pub fn convo(&self) -> Convo {
        let all = self.convos();
        all.iter().find(|c| c.key == self.talking_to).cloned().unwrap_or_else(|| all[0].clone())
    }

    /// Shows the conversation `key` (opening it when it is new) and writes
    /// in it from now on.
    pub fn open_convo(&mut self, key: &str, name: &str, cx: &mut Context<Self>) {
        if !self.convos().iter().any(|c| c.key == key) {
            self.started.push(Convo::new(key, name));
        }
        if self.talking_to != key {
            self.replying = None;
            self.chat_scroll.scroll_to_bottom();
        }
        self.talking_to = key.to_owned();
        self.unread.remove(key);
        cx.notify();
    }

    /// All that is unread, in every conversation.
    pub fn unread_count(&self) -> usize {
        self.unread.values().sum()
    }

    /// Whether the chat is in sight: the sidebar's Chat, or in a theater's
    /// full screen the chat over the film.
    fn chat_in_sight(&self) -> bool {
        if self.cinema.on { self.cinema.chat_out() } else { self.panel == Some(Panel::Chat) }
    }

    /// A message arrived: unread unless its conversation is in sight.
    pub fn count_unread(&mut self, m: &ChatMessage) {
        let key = convo_of(m, &self.me);
        if m.from != self.me && self.choices.chat_sound {
            room_core::sound::play(room_core::sound::Sound::Chime);
        }
        if m.from == self.me || (self.chat_in_sight() && key == self.talking_to) {
            return;
        }
        *self.unread.entry(key.clone()).or_default() += 1;
        if key != EVERYONE {
            self.cinema.peek();
        }
        // Out of sight altogether, a note says who wrote what, as on the web.
        if !self.chat_in_sight() {
            let said: String = m.said().chars().take(80).collect();
            self.push_notice(format!("{}: {said}", m.from_name), Some(("Open", super::motion::Then::Chat(key))));
        }
    }

    /// Whether I may write to `to`, as the server decides it (chat.py).
    pub fn may_send(&self, to: &str) -> bool {
        let mode = self.meta.state.get("chat").and_then(|v| v.as_str()).unwrap_or("all");
        match mode {
            _ if self.is_host() => true,
            "none" => false,
            _ if to == HOSTS => true,
            "host" => false,
            "public" => to == EVERYONE,
            _ => true,
        }
    }

    /// Why the message box is closed in this conversation, when it is.
    pub fn closed_because(&self, c: &Convo) -> Option<String> {
        let mode = self.meta.state.get("chat").and_then(|v| v.as_str()).unwrap_or("all");
        if !self.may_send(&c.key) {
            return Some(
                match mode {
                    "none" => "The host has turned chat off.",
                    "host" => "The host allows chat with the hosts only.",
                    _ => "The host allows messages to everyone only.",
                }
                .to_owned(),
            );
        }
        let gone = c.private() && !self.people.iter().any(|p| p.identity == c.key);
        gone.then(|| format!("{} has left the meeting.", c.name))
    }

    /// What the message box says before anything is typed.
    pub fn placeholder(c: &Convo) -> String {
        match c.key.as_str() {
            EVERYONE => "Message everyone".into(),
            HOSTS => "Message the hosts".into(),
            _ => format!("Message {} privately", c.name),
        }
    }

    fn convo_face(p: &Palette, c: &Convo) -> Div {
        let glyph = match c.key.as_str() {
            EVERYONE => "people",
            HOSTS => "crown",
            _ => return avatar(&c.name, FACE),
        };
        div()
            .size(px(FACE))
            .flex_none()
            .rounded_full()
            .bg(p.line_strong)
            .flex()
            .items_center()
            .justify_center()
            .child(icon(glyph, 19., p.ink))
    }

    /// A conversation's circle: its face in a ring when chosen, a lock
    /// when private, what's unread, and beneath it a first name.
    fn circle(&self, p: &Palette, c: &Convo, cx: &mut Context<Self>) -> Stateful<Div> {
        let chosen = c.key == self.talking_to;
        let unread = self.unread.get(&c.key).copied().filter(|n| *n > 0);
        let lock = div()
            .absolute()
            .bottom(px(-1.))
            .right(px(-1.))
            .size(px(17.))
            .rounded_full()
            .bg(p.panel)
            .flex()
            .items_center()
            .justify_center()
            .child(icon("lock", 10., p.muted));
        let ring = div()
            .relative()
            .p(px(2.))
            .rounded_full()
            .border_2()
            .border_color(if chosen { p.ink } else { gpui_kit::transparent_black() })
            .child(Self::convo_face(p, c))
            .when(c.private(), |d| d.child(lock))
            .children(unread.map(|n| div().absolute().top(px(-4.)).right(px(-6.)).child(count(p, n))));
        let said = match c.key.as_str() {
            EVERYONE => "Everyone in the meeting".to_owned(),
            HOSTS => "The hosts and co-hosts".to_owned(),
            _ => format!("Private chat with {}", c.name),
        };
        let (key, name) = (c.key.clone(), c.name.clone());
        let el = div()
            .id(ElementId::Name(SharedString::from(format!("convo-{}", c.key))))
            .flex_none()
            .w(px(58.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(3.))
            .on_click(cx.listener(move |this, _, _, cx| this.open_convo(&key, &name, cx)))
            .child(ring)
            .child(
                div()
                    .w_full()
                    .truncate()
                    .text_center()
                    .text_size(px(11.5))
                    .font_weight(if chosen { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                    .text_color(if chosen { p.ink } else { p.muted })
                    .child(c.name.split_whitespace().next().unwrap_or_default().to_owned()),
            );
        tip(el, said)
    }

    /// The people I may start a private chat with, and the hosts.
    fn new_chat_choices(&self) -> Vec<Convo> {
        let mut choices: Vec<Convo> = self
            .people
            .iter()
            .filter(|p| !p.local && self.may_send(&p.identity))
            .map(|p| Convo::new(&p.identity, &p.name))
            .collect();
        choices.sort_by_key(|c| c.name.to_lowercase());
        if self.may_send(HOSTS) {
            choices.insert(0, Convo::new(HOSTS, "Hosts"));
        }
        let open = self.convos();
        choices.retain(|c| !open.iter().any(|o| o.key == c.key));
        choices
    }

    /// The circle with a plus, which starts a private chat.
    fn new_chat_button(&self, p: &Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let face = div()
            .m(px(4.))
            .size(px(FACE))
            .rounded_full()
            .border_1()
            .border_color(p.line_strong)
            .flex()
            .items_center()
            .justify_center()
            .child(icon("plus", 18., p.muted));
        let el = div()
            .id("convo-new")
            .flex_none()
            .w(px(58.))
            .flex()
            .flex_col()
            .items_center()
            .relative()
            .child(anchor("convo-new"))
            .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::NewChat, "convo-new", window, cx)))
            .child(face);
        tip(el, "New private chat")
    }

    /// The menu of whom a new private chat can be with.
    pub fn new_chat_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let menu = menu_panel(p, Pop::NewChat.width()).child(menu_heading(p, "New private chat"));
        let choices = self.new_chat_choices();
        if choices.is_empty() {
            let none = div().px(px(10.)).py(px(8.)).text_size(px(13.)).text_color(p.faint);
            return menu.child(none.child("Everyone here has a chat open already."));
        }
        menu.children(choices.into_iter().map(|c| {
            let (key, name) = (c.key.clone(), c.name.clone());
            div()
                .id(ElementId::Name(SharedString::from(format!("new-chat-{}", c.key))))
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(9.))
                .hover(|s| s.bg(p.hover))
                .text_size(px(14.))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.close_pop(cx);
                    this.start_private(&key, &name, window, cx);
                }))
                .child(Self::convo_face(p, &c).size(px(26.)))
                .child(div().flex_1().min_w_0().truncate().child(c.name))
        }))
    }

    /// Who reads what is written here.
    fn audience(&self, p: &Palette, c: &Convo) -> Div {
        let (glyph, text) = match c.key.as_str() {
            EVERYONE => ("people", "Everyone in the meeting sees these messages.".to_owned()),
            HOSTS => ("lock", "Only the hosts and co-hosts see these, and whoever wrote to them.".to_owned()),
            _ => ("lock", format!("Private: only you and {} see these messages.", c.name)),
        };
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(16.))
            .pb(px(4.))
            .text_size(px(12.))
            .text_color(p.muted)
            .child(icon(glyph, 13., p.muted))
            .child(div().flex_1().min_w_0().child(text))
    }

    /// The row of conversations over the messages, and who reads them.
    pub fn convo_row(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let circles: Vec<_> = self.convos().iter().map(|c| self.circle(p, c, cx)).collect();
        let starts = !self.new_chat_choices().is_empty() || self.convos().len() > 1;
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .id("convos")
                    .flex()
                    .gap(px(4.))
                    .px(px(10.))
                    .pt(px(6.))
                    .pb(px(4.))
                    .overflow_x_scroll()
                    .children(circles)
                    .when(starts, |d| d.child(self.new_chat_button(p, cx))),
            )
            .child(self.audience(p, &self.convo()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn message(id: i64, from: &str, to: &str) -> ChatMessage {
        let name = |who: &str| if who == "everyone" || who == "hosts" { String::new() } else { who.to_uppercase() };
        serde_json::from_value(json!({
            "id": id, "from": from, "fromName": name(from), "to": to, "toName": name(to),
            "body": "x", "reactions": {}, "file": null, "at": "2026-12-11T10:00:00Z"
        }))
        .unwrap()
    }

    #[test]
    fn a_message_belongs_to_the_conversation_with_the_other_person() {
        assert_eq!(convo_of(&message(1, "ann", "everyone"), "me"), "everyone");
        assert_eq!(convo_of(&message(2, "ann", "hosts"), "me"), "hosts");
        assert_eq!(convo_of(&message(3, "ann", "me"), "me"), "ann");
        assert_eq!(convo_of(&message(4, "me", "bob"), "me"), "bob");
    }

    #[test]
    fn conversations_come_in_the_order_they_began_after_everyone() {
        let chat = [message(1, "ann", "me"), message(2, "bob", "everyone"), message(3, "me", "ann")];
        let started = [Convo::new("cy", "Cy"), Convo::new("ann", "Ann")];
        let all = gather(&chat, "me", &started);
        let keys: Vec<&str> = all.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys, ["everyone", "ann", "cy"]);
        assert_eq!(all[1].name, "ANN");
        assert!(!all[0].private() && all[1].private());
    }
}
