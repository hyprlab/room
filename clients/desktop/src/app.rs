//! The main window: Zoom's first screen (Join a meeting, Sign in) until an
//! account is signed in, then the portal (portal.rs) as the web app has it.
//! Dialogs open over it, Settings in its place (settings/); a meeting opens
//! in a window of its own.

use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{
    AnimationExt, AnyElement, AnyWindowHandle, App, Context, Entity, FocusHandle, FontWeight, Global, Subscription,
    WeakEntity, Window, div, px,
};
use room_core::api::Server;
use room_core::rt::io;

use crate::chrome::{WindowBar, radius};
use crate::join_dialog::{JoinDialog, JoinEvent};
use crate::palette::{Palette, palette};
use crate::portal::{Portal, PortalEvent};
use crate::schedule_dialog::{ScheduleDialog, ScheduleEvent};
use crate::settings::{Section, SettingsEvent, SettingsPage};
use crate::sign_in::{SignIn, SignInEvent};
use crate::store::{Account, saved, update};
use crate::ui::{logo, primary};

enum Screen {
    /// Checking that the account kept from last time is still signed in.
    Loading,
    Welcome,
    SignIn(Entity<SignIn>),
    Portal(Entity<Portal>),
}

enum Dialog {
    Join(Entity<JoinDialog>),
    Schedule(Entity<ScheduleDialog>),
}

pub struct RoomApp {
    screen: Screen,
    dialog: Option<Dialog>,
    /// Settings, over the whole window until Back.
    settings: Option<Entity<SettingsPage>>,
    focus: FocusHandle,
    _subs: Vec<Subscription>,
}

/// The main window, so a meeting's window can open Settings in it.
struct Main(WeakEntity<RoomApp>, AnyWindowHandle);

impl Global for Main {}

/// Brings the main window forward with Settings open at `section` (the
/// meeting's Mic and Video menus open Audio & video this way).
pub fn show_settings(section: Section, cx: &mut App) {
    let Some(Main(app, handle)) = cx.try_global::<Main>().map(|m| Main(m.0.clone(), m.1)) else { return };
    let _ = handle.update(cx, |_, window, cx| {
        window.activate_window();
        let _ = app.update(cx, |app, cx| app.settings_at(section, cx));
    });
}

impl RoomApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.set_global(Main(cx.entity().downgrade(), window.window_handle()));
        let mut app =
            Self { screen: Screen::Loading, dialog: None, settings: None, focus: cx.focus_handle(), _subs: Vec::new() };
        app.restore(cx);
        app
    }

    /// Signs back in with the cookies kept from last time, if any.
    fn restore(&mut self, cx: &mut Context<Self>) {
        let kept = saved(cx).current.clone().and_then(|url| saved(cx).server(&url).cloned());
        let Some(kept) = kept else {
            self.screen = Screen::Welcome;
            return;
        };
        cx.spawn(async move |this, cx| {
            let server = Server::new(&kept.url, kept.jar.clone());
            let probe = server.clone();
            let hello = io(async move { probe.hello().await }).await;
            let _ = this.update(cx, |this, cx| {
                match hello {
                    // An account still on a temporary password signs in again,
                    // which asks for its own (sign_in.rs).
                    Ok(hello) if hello.me.as_ref().is_some_and(|me| !me.temporary_password) => {
                        let account = Account { server, server_name: hello.name, me: hello.me.expect("checked") };
                        this.open_portal(account, cx);
                    }
                    // Unreachable for now: the portal still opens, and says so.
                    Err(room_core::api::ApiError::Unreachable) => {
                        let me = room_core::models::Me {
                            id: 0,
                            name: kept.display_name.clone(),
                            email: kept.email.clone(),
                            admin: false,
                            avatar: String::new(),
                            temporary_password: false,
                        };
                        this.open_portal(Account { server, server_name: kept.name.clone(), me }, cx);
                    }
                    _ => this.screen = Screen::Welcome,
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn open_portal(&mut self, account: Account, cx: &mut Context<Self>) {
        account.keep(cx);
        let portal = cx.new(|cx| Portal::new(account, cx));
        self._subs.push(cx.subscribe(&portal, |this, _, ev: &PortalEvent, cx| this.on_portal(ev, cx)));
        self.screen = Screen::Portal(portal);
        cx.notify();
    }

    fn on_portal(&mut self, ev: &PortalEvent, cx: &mut Context<Self>) {
        match ev {
            PortalEvent::SignedOut(url) => {
                update(cx, |s| s.forget(url));
                self.screen = Screen::Welcome;
            }
            PortalEvent::Join(typed) => {
                // An ID or link typed in the sidebar joins at once, as the account.
                if let (Some(target), Screen::Portal(portal)) = (typed.as_deref(), &self.screen) {
                    let account = portal.read(cx).account.clone();
                    if let Some((linked, code, passcode)) = room_core::api::parse_meeting(target) {
                        let url = linked.unwrap_or_else(|| account.server.url.clone());
                        let server = server_for(&url, Some(&account));
                        let name = account.me.name.clone();
                        crate::meeting::open(crate::meeting::Target { server, code, passcode, name }, cx);
                        return;
                    }
                }
                self.dialog = Some(Dialog::Join(self.join_dialog(typed.clone(), cx)));
            }
            PortalEvent::Schedule(account)
            | PortalEvent::ScheduleTheater(account)
            | PortalEvent::ScheduleAnytime(account) => {
                let theater = matches!(ev, PortalEvent::ScheduleTheater(_));
                let anytime = matches!(ev, PortalEvent::ScheduleAnytime(_));
                let dialog = cx.new(|cx| {
                    let mut dialog = ScheduleDialog::new(account.clone(), cx);
                    dialog.theater = theater;
                    dialog.anytime = anytime;
                    dialog
                });
                self._subs.push(cx.subscribe(&dialog, |this, _, ev: &ScheduleEvent, cx| {
                    this.dialog = None;
                    if let (ScheduleEvent::Saved, Screen::Portal(portal)) = (ev, &this.screen) {
                        portal.update(cx, |portal, cx| portal.reload(cx));
                    }
                    cx.notify();
                }));
                self.dialog = Some(Dialog::Schedule(dialog));
            }
            PortalEvent::Settings(account) => self.open_settings(Some(account.clone()), cx),
        }
        cx.notify();
    }

    /// Settings at `section`, opened when it isn't open already.
    fn settings_at(&mut self, section: Section, cx: &mut Context<Self>) {
        if self.settings.is_none() {
            let account = match &self.screen {
                Screen::Portal(portal) => Some(portal.read(cx).account.clone()),
                _ => None,
            };
            self.open_settings(account, cx);
        }
        if let Some(page) = &self.settings {
            page.update(cx, |page, cx| page.open_section(section, cx));
        }
        cx.notify();
    }

    fn open_settings(&mut self, account: Option<Account>, cx: &mut Context<Self>) {
        let page = cx.new(|cx| SettingsPage::new(account, cx));
        self._subs.push(cx.subscribe(&page, |this, page, ev: &SettingsEvent, cx| {
            this.settings = None;
            if let Screen::Portal(portal) = &this.screen {
                let left = page.read(cx).data.as_ref().map(|d| d.account.clone());
                match ev {
                    SettingsEvent::SignOut => portal.update(cx, |portal, cx| portal.sign_out(cx)),
                    SettingsEvent::Close => portal.update(cx, |portal, cx| {
                        if let Some(account) = &left {
                            portal.took_settings(account, cx);
                        }
                    }),
                }
            }
            cx.notify();
        }));
        self.settings = Some(page);
    }

    fn join_dialog(&mut self, typed: Option<String>, cx: &mut Context<Self>) -> Entity<JoinDialog> {
        let account = match &self.screen {
            Screen::Portal(portal) => Some(portal.read(cx).account.clone()),
            _ => None,
        };
        let dialog = cx.new(|cx| JoinDialog::new(account, typed, cx));
        self._subs.push(cx.subscribe(&dialog, |this, _, ev: &JoinEvent, cx| {
            this.dialog = None;
            if let JoinEvent::Join(target) = ev {
                crate::meeting::open(target.clone(), cx);
            }
            cx.notify();
        }));
        dialog
    }

    fn sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.new(|cx| SignIn::new(window, cx));
        self._subs.push(cx.subscribe(&view, |this, _, ev: &SignInEvent, cx| {
            match ev {
                SignInEvent::Done(account) => this.open_portal(account.clone(), cx),
                SignInEvent::Back => this.screen = Screen::Welcome,
            }
            cx.notify();
        }));
        self.screen = Screen::SignIn(view);
        cx.notify();
    }

    /// Zoom's first screen: the logo, Join a meeting and Sign in.
    fn welcome(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let join =
            primary(p, "welcome-join", "Join a meeting", false).w(px(260.)).on_click(cx.listener(|this, _, _, cx| {
                this.dialog = Some(Dialog::Join(this.join_dialog(None, cx)));
                cx.notify();
            }));
        let sign_in = div()
            .id("welcome-sign-in")
            .w(px(260.))
            .h(px(42.))
            .rounded(px(10.))
            .border_1()
            .border_color(p.line_strong)
            .flex()
            .items_center()
            .justify_center()
            .font_weight(FontWeight::BOLD)
            .text_size(px(14.5))
            .hover(|s| s.bg(p.hover))
            .on_click(cx.listener(|this, _, window, cx| this.sign_in(window, cx)))
            .child("Sign in");
        let settings = div()
            .id("welcome-settings")
            .text_size(px(13.))
            .text_color(p.faint)
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.open_settings(None, cx);
                cx.notify();
            }))
            .child("Settings");
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(14.))
            .child(logo(44., p))
            .child(div().mb(px(26.)).text_size(px(15.)).text_color(p.muted).child("Self-hosted video meetings"))
            .child(join)
            .child(sign_in)
            .child(
                div()
                    .mt(px(30.))
                    .flex()
                    .gap(px(16.))
                    .items_center()
                    .child(settings)
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(p.faint)
                            .child(concat!("Version ", env!("CARGO_PKG_VERSION"))),
                    )
                    .children(crate::update_ui::button(p, "welcome-update", cx)),
            )
            .into_any_element()
    }

    /// The screen, and whether it needs the window's bar laid over it.
    fn screen_view(&self, screen: &Screen, p: &Palette, cx: &mut Context<Self>) -> (AnyElement, bool) {
        match screen {
            Screen::Loading => (div().size_full().into_any_element(), true),
            Screen::Welcome => (self.welcome(p, cx), true),
            Screen::SignIn(view) => (view.clone().into_any_element(), true),
            Screen::Portal(view) => (view.clone().into_any_element(), false),
        }
    }

    fn dialog_layer(&self, p: &Palette, corner: gpui_kit::Pixels, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dialog = self.dialog.as_ref()?;
        let weak = cx.entity().downgrade();
        let close = move |_: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
            let _ = weak.update(cx, |this, cx| {
                this.dialog = None;
                cx.notify();
            });
        };
        let card = match dialog {
            Dialog::Join(d) => div().child(d.clone()),
            Dialog::Schedule(d) => div().child(d.clone()),
        };
        Some(crate::modal::layer(p, corner, &self.focus, close, card))
    }
}

impl Render for RoomApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let corner = radius(window);
        if self.dialog.is_some() && window.focused(cx).is_none() {
            self.focus.focus(window, cx);
        }
        let (main, framed) = match (&self.settings, &self.screen) {
            (Some(page), _) => (page.clone().into_any_element(), false),
            (None, screen) => self.screen_view(screen, &p, cx),
        };
        // Each screen fades in as it replaces another.
        let name = match (&self.settings, &self.screen) {
            (Some(_), _) => "settings",
            (None, Screen::Loading) => "loading",
            (None, Screen::Welcome) => "welcome",
            (None, Screen::SignIn(_)) => "sign-in",
            (None, Screen::Portal(_)) => "portal",
        };
        let main = div().size_full().flex().child(main).with_animation(
            gpui_kit::SharedString::from(format!("screen-{name}")),
            gpui_kit::Animation::new(crate::motion::SMOOTH).with_easing(crate::motion::ease_out),
            |el, t| el.opacity(t),
        );
        let bar = WindowBar::new().h(px(46.)).pr(px(6.));
        div()
            .relative()
            .flex()
            .size_full()
            .font_family("Inter")
            .text_color(p.ink)
            .bg(p.bg)
            .rounded(corner)
            .overflow_hidden()
            .when(corner > px(0.), |d| d.border_1().border_color(p.line_strong))
            .child(main)
            .when(framed, |d| d.child(div().absolute().top_0().left_0().right_0().child(bar)))
            .children(self.dialog_layer(&p, crate::chrome::inner_radius(window), cx))
    }
}

/// A new signed-out server for a guest, or the account's when it's the same.
pub fn server_for(url: &str, account: Option<&Account>) -> Arc<Server> {
    match account {
        Some(a) if a.server.url == url => a.server.clone(),
        _ => Server::new(url, room_core::cookies::Jar::default()),
    }
}
