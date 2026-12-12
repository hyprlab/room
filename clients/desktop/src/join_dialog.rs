//! Join a meeting. Signed in, it asks only the meeting ID or link, as the
//! web app's dialog: the account gives the server and the name. On the
//! first screen it also asks the server when an ID alone doesn't say, and
//! the name to show. A link carries its server and passcode.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, EventEmitter, Subscription, Window, div, px};
use room_core::api::{origin, parse_meeting};

use crate::app::server_for;
use crate::meeting::Target;
use crate::palette::palette;
use crate::store::{Account, saved, update};
use crate::ui::{error_line, field, primary};

pub enum JoinEvent {
    Join(Target),
    Close,
}

pub struct JoinDialog {
    account: Option<Account>,
    meeting: Option<Entity<InputState>>,
    server: Option<Entity<InputState>>,
    name: Option<Entity<InputState>>,
    typed: Option<String>,
    error: Option<String>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<JoinEvent> for JoinDialog {}

impl JoinDialog {
    pub fn new(account: Option<Account>, typed: Option<String>, _: &mut Context<Self>) -> Self {
        Self { account, meeting: None, server: None, name: None, typed, error: None, _subs: Vec::new() }
    }

    /// The text boxes, made on the first render, which has the window.
    fn inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.meeting.is_some() {
            return;
        }
        let server = self
            .account
            .as_ref()
            .map(|a| a.server.url.clone())
            .or_else(|| saved(cx).servers.last().map(|s| s.url.clone()));
        let name = self.account.as_ref().map(|a| a.me.name.clone()).unwrap_or_else(|| saved(cx).guest_name.clone());
        let make = |placeholder: &str, value: String, window: &mut Window, cx: &mut Context<Self>| {
            let placeholder = placeholder.to_owned();
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(value))
        };
        let meeting = make("123 456 7890", self.typed.clone().unwrap_or_default(), window, cx);
        let server = make("room.example.com", server.unwrap_or_default(), window, cx);
        let name = make("Your name", name, window, cx);
        self._subs = [&meeting, &server, &name]
            .map(|i| {
                cx.subscribe(i, |this, _, ev: &InputEvent, cx| {
                    if let InputEvent::PressEnter { .. } = ev {
                        this.submit(cx);
                    }
                })
            })
            .into();
        meeting.update(cx, |m, cx| m.focus(window, cx));
        (self.meeting, self.server, self.name) = (Some(meeting), Some(server), Some(name));
    }

    fn value(input: &Option<Entity<InputState>>, cx: &Context<Self>) -> String {
        input.as_ref().map(|i| i.read(cx).value().trim().to_owned()).unwrap_or_default()
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let Some((linked, code, passcode)) = parse_meeting(&Self::value(&self.meeting, cx)) else {
            self.error = Some("Enter a meeting ID (nine digits or more) or a meeting link.".into());
            return cx.notify();
        };
        let url = linked.or_else(|| origin(&Self::value(&self.server, cx)));
        let Some(url) = url else {
            self.error = Some("Enter the server the meeting is on, such as room.example.com.".into());
            return cx.notify();
        };
        let name = Self::value(&self.name, cx);
        if name.is_empty() {
            self.error = Some("Enter your name to join.".into());
            return cx.notify();
        }
        if self.account.is_none() {
            let keep = name.clone();
            update(cx, |s| s.guest_name = keep);
        }
        let server = server_for(&url, self.account.as_ref());
        cx.emit(JoinEvent::Join(Target { server, code, passcode, name }));
    }
}

impl Render for JoinDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.inputs(window, cx);
        let p = palette(cx);
        let typed = Self::value(&self.meeting, cx);
        // Signed in, the account says the server and the name.
        let guest = self.account.is_none();
        let needs_server = guest && !typed.contains("/j/");
        let weak = cx.entity().downgrade();
        let close = move |_: &mut Window, cx: &mut gpui_kit::App| {
            let _ = weak.update(cx, |_, cx| cx.emit(JoinEvent::Close));
        };
        let body = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(field(&p, "Meeting ID or link", self.meeting.as_ref().expect("made")))
            .when(needs_server, |d| d.child(field(&p, "Server", self.server.as_ref().expect("made"))))
            .when(guest, |d| d.child(field(&p, "Your name", self.name.as_ref().expect("made"))))
            .children(self.error.clone().map(|e| error_line(&p, e)))
            .child(
                primary(&p, "join-submit", "Join", false)
                    .w_full()
                    .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
            );
        crate::modal::dialog(&p, "Join a meeting", 440., close, body)
    }
}
