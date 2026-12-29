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
use crate::poll_dialog::{PollDialog, PollEvent};
use crate::portal::{Ask, PortalDo};
use crate::portal::{Portal, PortalEvent};
use crate::schedule_dialog::{ScheduleDialog, ScheduleEvent};
use crate::settings::{SettingsEvent, SettingsPage};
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
    Poll(Entity<PollDialog>),
    /// The portal asks before something that can't be undone.
    Confirm(Ask),
    /// Whether to sign out, asked over the account box (account_box.rs).
    SignOut,
}

pub struct RoomApp {
    screen: Screen,
    dialog: Option<Dialog>,
    /// Settings, over the whole window until Back.
    settings: Option<Entity<SettingsPage>>,
    focus: FocusHandle,
    _subs: Vec<Subscription>,
}

/// The main window, so a meeting's window can bring it forward.
struct Main(WeakEntity<RoomApp>, AnyWindowHandle);

impl Global for Main {}

/// Brings the main window forward at Sign in, as a meeting's "The host?
/// Sign in" link opens the web app's sign-in page.
pub fn show_sign_in(cx: &mut App) {
    let Some(Main(app, handle)) = cx.try_global::<Main>().map(|m| Main(m.0.clone(), m.1)) else { return };
    let _ = handle.update(cx, |_, window, cx| {
        window.activate_window();
        let _ = app.update(cx, |app, cx| app.sign_in(window, cx));
    });
}

impl RoomApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut app =
            Self { screen: Screen::Loading, dialog: None, settings: None, focus: cx.focus_handle(), _subs: Vec::new() };
        cx.set_global(Main(cx.entity().downgrade(), window.window_handle()));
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
                        this.open_portal(account, true, cx);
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
                        this.open_portal(Account { server, server_name: kept.name.clone(), me }, true, cx);
                    }
                    _ => this.screen = Screen::Welcome,
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The portal for `account`; `keep` keeps it signed in next time.
    fn open_portal(&mut self, account: Account, keep: bool, cx: &mut Context<Self>) {
        account.keep(keep, cx);
        let portal = cx.new(|cx| Portal::new(account, cx));
        self._subs.push(cx.subscribe(&portal, |this, _, ev: &PortalEvent, cx| this.on_portal(ev, cx)));
        self.screen = Screen::Portal(portal);
        cx.notify();
    }

    fn on_portal(&mut self, ev: &PortalEvent, cx: &mut Context<Self>) {
        match ev {
            PortalEvent::SignedOut(url) => {
                update(cx, |s| s.forget(url));
                // Signed out by the server while the question was open.
                if matches!(self.dialog, Some(Dialog::SignOut)) {
                    self.dialog = None;
                }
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
                self.watch_schedule(&dialog, cx);
                self.dialog = Some(Dialog::Schedule(dialog));
            }
            PortalEvent::Poll(account, meeting, poll) => {
                let (account, meeting, poll) = (account.clone(), *meeting, poll.clone());
                let dialog = cx.new(|cx| PollDialog::new(account, meeting, poll, cx));
                self._subs.push(cx.subscribe(&dialog, |this, _, ev: &PollEvent, cx| {
                    this.dialog = None;
                    if let (PollEvent::Saved, Screen::Portal(portal)) = (ev, &this.screen) {
                        portal.update(cx, |portal, cx| {
                            portal.say("Poll saved", cx);
                            portal.reload(cx);
                        });
                    }
                    cx.notify();
                }));
                self.dialog = Some(Dialog::Poll(dialog));
            }
            PortalEvent::AskSignOut => self.dialog = Some(Dialog::SignOut),
            PortalEvent::Confirm(ask) => self.dialog = Some(Dialog::Confirm(ask.clone())),
            PortalEvent::Edit(account, id) => {
                let (account, id) = (account.clone(), *id);
                let dialog = cx.new(|cx| ScheduleDialog::edit(account, id, cx));
                self.watch_schedule(&dialog, cx);
                self.dialog = Some(Dialog::Schedule(dialog));
            }
            PortalEvent::Settings(account) => self.open_settings(Some(account.clone()), cx),
        }
        cx.notify();
    }

    /// Closes the schedule dialog when it is done; saved, the portal says
    /// so and shows the change.
    fn watch_schedule(&mut self, dialog: &Entity<ScheduleDialog>, cx: &mut Context<Self>) {
        self._subs.push(cx.subscribe(dialog, |this, _, ev: &ScheduleEvent, cx| {
            this.dialog = None;
            if let (ScheduleEvent::Saved(words), Screen::Portal(portal)) = (ev, &this.screen) {
                let words = words.clone();
                portal.update(cx, |portal, cx| {
                    portal.say(words, cx);
                    portal.reload(cx);
                });
            }
            cx.notify();
        }));
    }

    fn open_settings(&mut self, account: Option<Account>, cx: &mut Context<Self>) {
        // The picture the sidebar shows already, so the account box at the
        // foot doesn't change as Settings turns in over it.
        let picture = match &self.screen {
            Screen::Portal(portal) => portal.read(cx).picture.clone(),
            _ => None,
        };
        let page = cx.new(|cx| {
            let mut page = SettingsPage::new(account, cx);
            page.avatar = picture;
            page
        });
        self._subs.push(cx.subscribe(&page, |this, page, ev: &SettingsEvent, cx| {
            // A second Back while Settings turns away is the same one.
            if crate::turn::turning(cx) {
                return;
            }
            if let Screen::Portal(portal) = &this.screen {
                let left = page.read(cx).data.as_ref().map(|d| d.account.clone());
                match ev {
                    SettingsEvent::AskSignOut => this.dialog = Some(Dialog::SignOut),
                    SettingsEvent::SignOut => {
                        this.settings = None;
                        portal.update(cx, |portal, cx| portal.sign_out(cx));
                    }
                    // Settings stays until it has turned away (render).
                    SettingsEvent::Close => {
                        crate::turn::start(false, cx);
                        if !crate::turn::turning(cx) {
                            this.settings = None;
                        }
                        portal.update(cx, |portal, cx| {
                            if let Some(account) = &left {
                                portal.took_settings(account, cx);
                            }
                        });
                    }
                }
            } else {
                this.settings = None;
            }
            cx.notify();
        }));
        if matches!(self.screen, Screen::Portal(_)) {
            crate::turn::start(true, cx);
        }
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
                SignInEvent::Done(account, keep) => this.open_portal(account.clone(), *keep, cx),
                SignInEvent::Back => this.screen = Screen::Welcome,
                SignInEvent::Join(link) => this.dialog = Some(Dialog::Join(this.join_dialog(Some(link.clone()), cx))),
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

    /// The portal's question, as the browser's confirm(): Cancel or yes.
    fn confirm_card(&self, p: &Palette, ask: &Ask, cx: &mut Context<Self>) -> gpui_kit::Div {
        let then = ask.then.clone();
        let buttons = div()
            .flex()
            .justify_end()
            .gap(px(8.))
            .child(crate::ui::ghost(p, "confirm-no", "Cancel").on_click(cx.listener(|this, _, _, cx| {
                this.dialog = None;
                cx.notify();
            })))
            .child(crate::ui::danger(p, "confirm-yes", ask.yes).on_click(cx.listener(move |this, _, _, cx| {
                this.dialog = None;
                this.answer(then.clone(), cx);
                cx.notify();
            })));
        let text = (!ask.text.is_empty()).then(|| div().text_size(px(14.)).text_color(p.muted).child(ask.text.clone()));
        crate::modal::question(
            p,
            ask.title.clone(),
            440.,
            div().flex().flex_col().gap(px(18.)).children(text).child(buttons),
        )
    }

    fn answer(&mut self, then: PortalDo, cx: &mut Context<Self>) {
        if let Screen::Portal(portal) = &self.screen {
            portal.update(cx, |portal, cx| portal.confirmed(then, cx));
        }
    }

    /// Asks before signing out, from the portal or from Settings over it.
    fn sign_out_layer(&self, p: &Palette, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let (closing, leaving) = (cx.entity().downgrade(), cx.entity().downgrade());
        let close = move |window: &mut Window, cx: &mut App| {
            // Settings takes the focus back, for its Escape.
            window.blur(cx);
            let _ = closing.update(cx, |this, cx| {
                this.dialog = None;
                cx.notify();
            });
        };
        let sign_out = move |window: &mut Window, cx: &mut App| {
            window.blur(cx);
            let _ = leaving.update(cx, |this, cx| {
                (this.dialog, this.settings) = (None, None);
                if let Screen::Portal(portal) = &this.screen {
                    portal.update(cx, |portal, cx| portal.sign_out(cx));
                }
                cx.notify();
            });
        };
        crate::account_box::sign_out_question(p, &self.focus, window, cx, close, sign_out)
    }

    fn dialog_layer(&self, p: &Palette, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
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
            Dialog::Poll(d) => div().child(d.clone()),
            Dialog::Confirm(ask) => self.confirm_card(p, ask, cx),
            Dialog::SignOut => return Some(self.sign_out_layer(p, window, cx)),
        };
        Some(crate::modal::layer(p, crate::chrome::inner_radius(window), &self.focus, close, card))
    }
}

impl Render for RoomApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let corner = radius(window);
        // Nothing in the sign-out question takes the focus itself, so it goes
        // from whatever has it under the question.
        let asking = matches!(self.dialog, Some(Dialog::SignOut)) && !self.focus.is_focused(window);
        if asking || (self.dialog.is_some() && window.focused(cx).is_none()) {
            self.focus.focus(window, cx);
        }
        if crate::turn::finish(window, cx) == Some(false) {
            self.settings = None;
        }
        let (main, framed) = match (&self.settings, &self.screen) {
            // Settings over the portal while it turns in or out (turn.rs).
            (Some(page), Screen::Portal(portal)) if crate::turn::turning(cx) => {
                let both = div()
                    .relative()
                    .size_full()
                    .child(portal.clone())
                    .child(div().absolute().inset_0().child(page.clone()))
                    .child(crate::motion::inert());
                (both.into_any_element(), false)
            }
            (Some(page), _) => (page.clone().into_any_element(), false),
            (None, screen) => self.screen_view(screen, &p, cx),
        };
        // Each screen fades in as it replaces another; Settings turns in
        // over the portal instead.
        let name = match (&self.settings, &self.screen) {
            (Some(_), Screen::Portal(_)) => "portal",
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
            .children(self.dialog_layer(&p, window, cx))
    }
}

/// A new signed-out server for a guest, or the account's when it's the same.
pub fn server_for(url: &str, account: Option<&Account>) -> Arc<Server> {
    match account {
        Some(a) if a.server.url == url => a.server.clone(),
        _ => Server::new(url, room_core::cookies::Jar::default()),
    }
}
