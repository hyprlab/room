//! Signing in to a Room server, or creating an account where it takes new
//! ones: the server's address, then email and password, as the web app's
//! sign-in page asks (auth/login.html), the form alone in the window. Once
//! accepted, the portal (the way in, warp.rs, is off for now). An
//! account an admin gave a temporary password first chooses its own, as the
//! web app's auth/choose.html asks. Forgot your password? asks the server to email a link that sets a new
//! one, where it has a mail server (forgot.py).

use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Div, Entity, EventEmitter, FontWeight, ImageSource, ObjectFit, RenderImage, Subscription, Window, div,
    img, px,
};
use room_core::api::{Server, origin};
use room_core::cookies::Jar;
use room_core::rt::io;
use serde_json::json;

use crate::chrome::inner_radius;
use crate::palette::{Palette, palette};
use crate::store::{Account, saved};
use crate::ui::{clickable, error_line, field, hint, logo, notice_line, primary};
use crate::warp::Warp;

pub enum SignInEvent {
    /// Signed in; whether to stay signed in next time.
    Done(Account, bool),
    Back,
    /// Join a listed meeting by its link, as a guest.
    Join(String),
}

pub struct SignIn {
    server: Entity<InputState>,
    name: Entity<InputState>,
    email: Entity<InputState>,
    password: Entity<InputState>,
    new_password: Entity<InputState>,
    confirm: Entity<InputState>,
    /// Signed in with an admin's temporary password: the account and that
    /// password, until the account's own is chosen.
    choosing: Option<(Account, String)>,
    creating: bool,
    busy: bool,
    error: Option<String>,
    /// What the server said after Forgot your password?
    notice: Option<String>,
    /// Keep me signed in: the account's cookies are kept for next time.
    pub keep: bool,
    /// What the typed server offers: new accounts, and a link to set a
    /// forgotten password; None until it answers.
    offers: Option<(bool, bool)>,
    /// The meetings the typed server lists on its sign-in page.
    pub listed: Option<Vec<room_core::models::Listed>>,
    /// Counts the server box's changes, so only the last asks the server.
    probing: u64,
    arriving: Option<Arriving>,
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
        let new_password = input("", String::new(), true, window, cx);
        let confirm = input("", String::new(), true, window, cx);
        let mut subs: Vec<Subscription> = [&server, &name, &email, &password, &new_password, &confirm]
            .map(|i| {
                cx.subscribe_in(i, window, |this, _, ev: &InputEvent, window, cx| {
                    if let InputEvent::PressEnter { .. } = ev {
                        this.submit(window, cx);
                    }
                })
            })
            .into();
        subs.push(cx.subscribe(&server, |this, _, ev: &InputEvent, cx| {
            if let InputEvent::Change = ev {
                this.probe_later(cx);
            }
        }));
        Self {
            server,
            name,
            email,
            password,
            new_password,
            confirm,
            choosing: None,
            creating: false,
            busy: false,
            error: None,
            notice: None,
            keep: true,
            offers: None,
            listed: None,
            probing: 0,
            arriving: None,
            _subs: subs,
        }
    }

    /// The server's address as typed, made whole.
    pub fn server_url(&self, cx: &gpui_kit::App) -> Option<String> {
        origin(self.server.read(cx).value().trim())
    }

    /// Asks the typed server what it offers, once typing pauses.
    fn probe_later(&mut self, cx: &mut Context<Self>) {
        self.probing += 1;
        let n = self.probing;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(600)).await;
            let _ = this.update(cx, |this, cx| {
                if this.probing == n {
                    this.probe(cx);
                }
            });
        })
        .detach();
    }

    /// What the server offers, and the meetings on its sign-in page.
    pub fn probe(&mut self, cx: &mut Context<Self>) {
        let Some(url) = self.server_url(cx) else {
            (self.offers, self.listed) = (None, None);
            return cx.notify();
        };
        cx.spawn(async move |this, cx| {
            let got = io(async move {
                let server = Server::new(&url, Jar::default());
                let hello = server.hello().await?;
                let listed = server.listed().await.unwrap_or_default();
                Ok::<_, room_core::api::ApiError>((hello, listed))
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                (this.offers, this.listed) = match got {
                    Ok((hello, listed)) => (Some((hello.registration, hello.resets)), Some(listed)),
                    Err(_) => (None, None),
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn value(input: &Entity<InputState>, cx: &Context<Self>) -> String {
        input.read(cx).value().trim().to_owned()
    }

    fn submit(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.arriving.is_some() {
            return;
        }
        if self.choosing.is_some() {
            return self.choose(cx);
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
        let (creating, typed) = (self.creating, password.clone());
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
                    Ok(account) if account.me.temporary_password => this.choosing = Some((account, typed)),
                    Ok(account) => this.accepted(account, cx),
                    Err(err) => this.error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The account's own password in place of the admin's temporary one,
    /// through the route Settings changes a password with; then the way in.
    fn choose(&mut self, cx: &mut Context<Self>) {
        let Some((account, current)) = &self.choosing else { return };
        let new = self.new_password.read(cx).value().to_string();
        if new.is_empty() || new != self.confirm.read(cx).value().as_ref() {
            self.error = Some(if new.is_empty() { "Choose a password." } else { "Passwords don't match." }.into());
            return cx.notify();
        }
        let (server, body) = (account.server.clone(), json!({"current": current, "new": new}));
        (self.busy, self.error) = (true, None);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = io(async move { server.post_value("/account/password", &body).await }).await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(_) => {
                        if let Some((mut account, _)) = this.choosing.take() {
                            account.me.temporary_password = false;
                            this.accepted(account, cx);
                        }
                    }
                    Err(err) => this.error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Asks for a link to set a new password, emailed to the address in the
    /// Email box. The server says the same whether or not it has the account.
    fn forgot(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let (url, email) = (origin(&Self::value(&self.server, cx)), Self::value(&self.email, cx));
        let Some(url) = url.filter(|_| !email.is_empty()) else {
            self.error =
                Some("Enter the server's address and your email, then press Forgot your password? again.".into());
            return cx.notify();
        };
        (self.busy, self.error, self.notice) = (true, None, None);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = io(async move {
                let server = Server::new(&url, Jar::default());
                server.hello().await?;
                server.forgot(&email).await
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                match result {
                    Ok(message) => this.notice = Some(message),
                    Err(err) => this.error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn form(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let button = if self.creating { "Create account" } else { "Sign in" };
        let (registration, resets) = self.offers.unwrap_or((false, false));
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
                        (this.error, this.notice) = (None, None);
                        cx.notify();
                    }))
                    .child(if self.creating { "Sign in" } else { "Create an account" }),
            );
        let keep = crate::ui::check(p, "keep-signed-in", "Keep me signed in", self.keep).on_click(cx.listener(
            |this, _, _, cx| {
                this.keep = !this.keep;
                cx.notify();
            },
        ));
        column(p)
            .child(field(p, "Server", &self.server))
            .when(self.creating, |d| d.child(field(p, "Your name", &self.name)))
            .child(field(p, "Email", &self.email))
            .child(field(p, "Password", &self.password))
            .when(!self.creating, |d| {
                // As the web's row: Keep me signed in, and the link where the
                // server emails one.
                d.child(div().flex().items_center().justify_between().mt(px(-6.)).child(keep).when(resets, |d| {
                    d.child(
                        clickable(div().id("forgot"), p.hover)
                            .px(px(8.))
                            .py(px(3.))
                            .rounded(px(7.))
                            .text_size(px(13.5))
                            .text_color(p.muted)
                            .on_click(cx.listener(|this, _, _, cx| this.forgot(cx)))
                            .child("Forgot your password?"),
                    )
                }))
            })
            .children(self.error.clone().map(|e| error_line(p, e)))
            .children(self.notice.clone().map(|n| notice_line(p, n)))
            .child(
                primary(p, "sign-in", if self.busy { "One moment…" } else { button }, self.busy)
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
            )
            .when(registration || self.creating, |d| d.child(switch))
            .child(back(p).on_click(cx.listener(|_, _, _, cx| cx.emit(SignInEvent::Back))))
    }

    /// After a sign-in with a temporary password: the account's own, twice.
    fn choose_form(&self, p: &Palette, email: &str, cx: &mut Context<Self>) -> Div {
        column(p)
            .child(div().text_center().text_size(px(15.)).font_weight(FontWeight::BOLD).child("Choose your password"))
            .child(hint(p, format!("{email} has a temporary password from an admin. Choose your own to go on.")))
            .child(field(p, "New password", &self.new_password))
            .child(field(p, "Confirm password", &self.confirm))
            .children(self.error.clone().map(|e| error_line(p, e)))
            .child(
                primary(p, "choose", if self.busy { "One moment…" } else { "Set the password" }, self.busy)
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx))),
            )
            .child(back(p).on_click(cx.listener(|this, _, _, cx| {
                (this.choosing, this.error) = (None, None);
                cx.notify();
            })))
    }
}

/// The form's column: the logo and the tagline, as the web app's
/// auth_head, over what it asks for.
fn column(p: &Palette) -> Div {
    div()
        .w(px(380.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(div().flex().justify_center().child(logo(32., p)))
        .child(div().text_center().text_size(px(15.)).text_color(p.muted).child("Self-hosted video meetings"))
}

fn back(p: &Palette) -> gpui_kit::Stateful<Div> {
    clickable(div().id("back"), p.hover)
        .self_center()
        .px(px(10.))
        .py(px(5.))
        .rounded(px(8.))
        .text_size(px(13.5))
        .text_color(p.faint)
        .child("Back")
}

/// A sign-in accepted, on its way in: the tunnel playing, then the portal.
struct Arriving {
    account: Account,
    warp: Option<Warp>,
    shown: Option<(u64, Arc<RenderImage>)>,
}

impl SignIn {
    /// A sign-in accepted: on to the way in where it plays, or straight on.
    fn accepted(&mut self, account: Account, cx: &mut Context<Self>) {
        if crate::warp::PLAYS {
            self.arriving = Some(Arriving { account, warp: None, shown: None });
        } else {
            cx.emit(SignInEvent::Done(account, self.keep));
        }
    }

    /// Plays the way in (warp.rs), then hands the account on.
    fn arrive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(arriving) = self.arriving.as_mut().filter(|a| a.warp.is_none()) else { return };
        let size = window.viewport_size();
        let scale = window.scale_factor() * crate::warp::SCALE;
        let (w, h) = ((f32::from(size.width) * scale) as u32, (f32::from(size.height) * scale) as u32);
        let a = palette(cx).accent.to_rgb();
        arriving.warp = Some(crate::warp::start(w, h, [a.r, a.g, a.b]));
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(std::time::Duration::from_millis(16)).await;
                let Ok(done) = this.update(cx, |this, cx| this.step(cx)) else { return };
                if done {
                    return;
                }
            }
        })
        .detach();
    }

    /// The tunnel's newest frame on screen; true once it has played.
    fn step(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(arriving) = self.arriving.as_mut() else { return true };
        let Some(warp) = &arriving.warp else { return false };
        let count = warp.feed.count();
        if arriving.shown.as_ref().is_none_or(|(n, _)| *n != count)
            && let Some(frame) = warp.feed.take()
            && let Some(buffer) = image::RgbaImage::from_raw(frame.width, frame.height, frame.bgra)
        {
            let image = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
            if let Some((_, old)) = arriving.shown.replace((count, image)) {
                cx.drop_image(old, None);
            }
        }
        if warp.elapsed() < crate::warp::END {
            cx.notify();
            return false;
        }
        let done = self.arriving.take().expect("checked");
        if let Some((_, old)) = done.shown {
            cx.drop_image(old, None);
        }
        cx.emit(SignInEvent::Done(done.account, self.keep));
        true
    }

    /// The tunnel over the fading form, the logo landing in its light, and
    /// the fade to the portal, timed as signin.css times them.
    fn arrival(&self, p: &Palette, window: &Window) -> Option<Div> {
        let arriving = self.arriving.as_ref()?;
        let t = arriving.warp.as_ref().map_or(0., Warp::elapsed);
        let corner = inner_radius(window);
        let ramp = |from: f32, length: f32| ((t - from) / length).clamp(0., 1.);
        // cubic-bezier(.2, .8, .2, 1), near enough: ease out.
        let settle = 1. - (1. - ramp(0.5, 1.2)).powi(3);
        let width = (f32::from(window.viewport_size().width) * 0.17).clamp(150., 300.) * (0.78 + 0.22 * settle);
        let tunnel = arriving.shown.as_ref().map(|(_, image)| {
            img(ImageSource::Render(image.clone())).size_full().rounded(corner).object_fit(ObjectFit::Cover)
        });
        let logo = gpui_kit::svg().path("img/logo.svg").w(px(width)).h(px(width * 24. / 114.)).text_color(p.accent_ink);
        Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(corner)
                        .bg(gpui_kit::rgb(0x1D1D20))
                        .opacity(ramp(0., 0.25))
                        .children(tunnel),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .opacity(ramp(0.5, 0.5))
                        .child(logo),
                )
                .child(div().absolute().inset_0().rounded(corner).bg(p.bg).opacity(ramp(crate::warp::FADE_AT, 0.38))),
        )
    }
}

impl Render for SignIn {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        self.arrive(window, cx);
        let fading =
            self.arriving.as_ref().and_then(|a| a.warp.as_ref()).map_or(1., |w| 1. - (w.elapsed() / 0.25).min(1.));
        if self.offers.is_none() && self.listed.is_none() && self.probing == 0 {
            // A server kept from last time: its list at once.
            self.probing = 1;
            self.probe(cx);
        }
        // Wide windows only, as the web's panel.
        let wide = f32::from(window.viewport_size().width) > 900.;
        let form = div().flex_1().h_full().flex().items_center().justify_center().child(div().opacity(fading).child(
            match self.choosing.as_ref().map(|(a, _)| a.me.email.clone()) {
                Some(email) => self.choose_form(&p, &email, cx),
                None => self.form(&p, cx),
            },
        ));
        div()
            .relative()
            .size_full()
            .flex()
            .child(form)
            .when(wide, |d| d.child(self.listed_panel(&p, cx).opacity(fading)))
            .children(self.arrival(&p, window))
    }
}
