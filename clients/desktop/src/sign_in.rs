//! Signing in to a Room server, or creating an account where it takes new
//! ones: the server's address, then email and password, as the web app's
//! sign-in page asks (auth/login.html), on the same split layout.

use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Entity, EventEmitter, FontWeight, Subscription, Window, div, px};
use room_core::api::{Server, origin};
use room_core::cookies::Jar;
use room_core::rt::io;

use crate::palette::{Palette, palette};
use crate::store::{Account, saved};
use crate::ui::{clickable, error_line, field, logo, primary};

pub enum SignInEvent {
    Done(Account),
    Back,
}

pub struct SignIn {
    server: Entity<InputState>,
    name: Entity<InputState>,
    email: Entity<InputState>,
    password: Entity<InputState>,
    creating: bool,
    busy: bool,
    error: Option<String>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<SignInEvent> for SignIn {}

impl SignIn {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let last = saved(cx).servers.last().cloned();
        let input = |placeholder: &str, value: String, masked: bool, window: &mut Window, cx: &mut Context<Self>| {
            let placeholder = placeholder.to_owned();
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).masked(masked).default_value(value))
        };
        let server =
            input("room.example.com", last.as_ref().map(|s| s.url.clone()).unwrap_or_default(), false, window, cx);
        let name = input("Ada Lovelace", String::new(), false, window, cx);
        let email = input("you@example.com", last.map(|s| s.email).unwrap_or_default(), false, window, cx);
        let password = input("", String::new(), true, window, cx);
        let subs = [&server, &name, &email, &password]
            .map(|i| {
                cx.subscribe_in(i, window, |this, _, ev: &InputEvent, window, cx| {
                    if let InputEvent::PressEnter { .. } = ev {
                        this.submit(window, cx);
                    }
                })
            })
            .into();
        Self { server, name, email, password, creating: false, busy: false, error: None, _subs: subs }
    }

    fn value(input: &Entity<InputState>, cx: &Context<Self>) -> String {
        input.read(cx).value().trim().to_owned()
    }

    fn submit(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(url) = origin(&Self::value(&self.server, cx)) else {
            self.error = Some("Enter the server's address, such as room.example.com.".into());
            return cx.notify();
        };
        let (name, email) = (Self::value(&self.name, cx), Self::value(&self.email, cx));
        let password = self.password.read(cx).value().to_string();
        if email.is_empty() || password.is_empty() || (self.creating && name.is_empty()) {
            self.error =
                Some(if self.creating { "Fill in every field." } else { "Enter your email and password." }.into());
            return cx.notify();
        }
        let creating = self.creating;
        self.busy = true;
        self.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = io(async move {
                let server = Server::new(&url, Jar::default());
                let hello = server.hello().await?;
                let me = if creating {
                    server.sign_up(&name, &email, &password).await?
                } else {
                    server.sign_in(&email, &password).await?
                };
                Ok::<_, room_core::api::ApiError>(Account { server: Arc::clone(&server), server_name: hello.name, me })
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(account) => cx.emit(SignInEvent::Done(account)),
                    Err(err) => this.error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn form(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let (heading, button) =
            if self.creating { ("Create an account", "Create account") } else { ("Sign in", "Sign in") };
        let switch = div()
            .flex()
            .justify_center()
            .gap(px(5.))
            .text_size(px(14.))
            .text_color(p.muted)
            .child(if self.creating { "Have an account?" } else { "New here?" })
            .child(
                div()
                    .id("switch-mode")
                    .cursor_pointer()
                    .text_color(p.ink)
                    .font_weight(FontWeight::SEMIBOLD)
                    .border_b_2()
                    .border_color(p.accent)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.creating = !this.creating;
                        this.error = None;
                        cx.notify();
                    }))
                    .child(if self.creating { "Sign in" } else { "Create an account" }),
            );
        div()
            .w(px(380.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(div().flex().justify_center().child(logo(32., p)))
            .child(div().text_center().text_size(px(15.)).text_color(p.muted).child(heading))
            .child(field(p, "Server", &self.server))
            .when(self.creating, |d| d.child(field(p, "Your name", &self.name)))
            .child(field(p, "Email", &self.email))
            .child(field(p, "Password", &self.password))
            .children(self.error.clone().map(|e| error_line(p, e)))
            .child(
                primary(p, "sign-in", if self.busy { "One moment…" } else { button }, self.busy)
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
            )
            .child(switch)
            .child(
                clickable(div().id("back"), p.hover)
                    .self_center()
                    .px(px(10.))
                    .py(px(5.))
                    .rounded(px(8.))
                    .text_size(px(13.5))
                    .text_color(p.faint)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(SignInEvent::Back)))
                    .child("Back"),
            )
    }
}

impl Render for SignIn {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let side = div()
            .flex_1()
            .h_full()
            .bg(p.accent)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(14.))
            .text_color(p.accent_ink)
            .child(div().text_size(px(38.)).font_weight(FontWeight::EXTRA_BOLD).child("Meet on your own server"))
            .child(
                div()
                    .max_w(px(340.))
                    .text_center()
                    .text_size(px(15.))
                    .child("Self-hosted video meetings for up to 50 people, with no account needed to join."),
            );
        div()
            .size_full()
            .flex()
            .child(div().flex_1().h_full().flex().items_center().justify_center().child(self.form(&p, cx)))
            .child(side)
    }
}
