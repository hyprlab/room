//! The host portal, laid out as the web app's (app.html): the sidebar with
//! the logo, Home, Meetings and Recordings, Join a meeting, and the account
//! at its foot; the top bar with the page's title, Schedule and New meeting;
//! and the page (home_page.rs, lists.rs).

use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    ClipboardItem, Context, Div, Entity, EventEmitter, FontWeight, Image, SharedString, Subscription, Window, div, px,
};
use room_core::models::{Home, Meeting, MeetingList, Recording};
use room_core::rt::io;
use serde_json::json;

use crate::account_box::{AccountBox, EDGE, fetch_picture};
use crate::chrome::{WindowBar, drag_region};
use crate::meeting::Target;
use crate::motion::{SMOOTH, arrive};
use crate::palette::{Palette, palette};
use crate::store::Account;
use crate::ui::{clickable, icon, icon_button, label, logo, marked, nav_row, primary, text_box, tip};

pub const SIDEBAR_W: f32 = 276.;

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Home,
    Meetings(Tab),
    Recordings,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    Upcoming,
    Anytime,
    Previous,
    Personal,
}

impl Tab {
    pub fn key(self) -> &'static str {
        match self {
            Tab::Upcoming => "upcoming",
            Tab::Anytime => "anytime",
            Tab::Previous => "previous",
            Tab::Personal => "personal",
        }
    }
}

#[derive(Clone)]
pub enum PortalEvent {
    SignedOut(String),
    Join(Option<String>),
    Schedule(Account),
    ScheduleTheater(Account),
    /// Schedule, with no set time chosen.
    ScheduleAnytime(Account),
    Settings(Account),
}

pub struct Portal {
    pub account: Account,
    pub page: Page,
    pub home: Option<Home>,
    pub list: Option<(Tab, MeetingList)>,
    pub recordings: Option<Vec<Recording>>,
    pub error: Option<String>,
    pub notice: Option<String>,
    /// The account's picture, and whether the server answered last time.
    picture: Option<Arc<Image>>,
    online: bool,
    join_input: Option<Entity<InputState>>,
    /// The Home tile under the pointer, which eases to its hover shade.
    pub hovered: Option<&'static str>,
    /// Home's list shows the meetings in progress, else those scheduled.
    pub agenda_live: bool,
    _subs: Vec<Subscription>,
}

impl EventEmitter<PortalEvent> for Portal {}

impl Portal {
    pub fn new(account: Account, cx: &mut Context<Self>) -> Self {
        // An account kept from last time and not reached has no id (app.rs).
        let account_reached = account.me.id != 0;
        let picture = account.me.avatar.clone();
        let mut portal = Self {
            account,
            page: Page::Home,
            home: None,
            list: None,
            recordings: None,
            error: None,
            notice: None,
            picture: None,
            online: account_reached,
            join_input: None,
            hovered: None,
            agenda_live: true,
            _subs: Vec::new(),
        };
        portal.load_picture(picture, cx);
        portal.reload(cx);
        // The clock on Home, the meetings in progress and those coming up
        // stay current: Home every tick, the other pages every two minutes.
        cx.spawn(async move |this, cx| {
            let mut ticks = 0u32;
            loop {
                cx.background_executor().timer(std::time::Duration::from_secs(20)).await;
                ticks += 1;
                let Ok(()) = this.update(cx, |this, cx| {
                    if this.page == Page::Home || ticks.is_multiple_of(6) {
                        this.reload(cx);
                    }
                    cx.notify();
                }) else {
                    return;
                };
            }
        })
        .detach();
        portal
    }

    pub fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        self.error = None;
        self.reload(cx);
        cx.notify();
    }

    /// Fetches what the page shows.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let server = self.account.server.clone();
        let page = self.page;
        cx.spawn(async move |this, cx| {
            let result = io(async move {
                match page {
                    Page::Home => server.home().await.map(|h| Loaded::Home(Box::new(h))),
                    Page::Meetings(tab) => server.meetings(tab.key()).await.map(|l| Loaded::List(tab, l)),
                    Page::Recordings => server.recordings().await.map(|r| Loaded::Recordings(r.recordings)),
                }
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                this.online = !matches!(result, Err(room_core::api::ApiError::Unreachable));
                match result {
                    Ok(Loaded::Home(home)) => {
                        if home.me.avatar != this.account.me.avatar {
                            this.load_picture(home.me.avatar.clone(), cx);
                        }
                        this.account.me = home.me.clone();
                        this.home = Some(*home);
                    }
                    Ok(Loaded::List(tab, list)) => this.list = Some((tab, list)),
                    Ok(Loaded::Recordings(list)) => this.recordings = Some(list),
                    Err(err) if err.status() == 401 => this.signed_out(cx),
                    Err(err) => this.error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The name and picture as Settings left them.
    pub fn took_settings(&mut self, account: &room_core::models::SettingsAccount, cx: &mut Context<Self>) {
        if account.avatar != self.account.me.avatar {
            self.load_picture(account.avatar.clone(), cx);
        }
        let me = &mut self.account.me;
        (me.name, me.email, me.avatar) = (account.name.clone(), account.email.clone(), account.avatar.clone());
        cx.notify();
    }

    fn load_picture(&mut self, url: String, cx: &mut Context<Self>) {
        let server = self.account.server.clone();
        cx.spawn(async move |this, cx| {
            let picture = fetch_picture(server, url).await;
            let _ = this.update(cx, |this, cx| {
                this.picture = picture;
                cx.notify();
            });
        })
        .detach();
    }

    fn signed_out(&mut self, cx: &mut Context<Self>) {
        cx.emit(PortalEvent::SignedOut(self.account.server.url.clone()));
    }

    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        let server = self.account.server.clone();
        room_core::rt::spawn(async move {
            let _ = server.sign_out().await;
        });
        self.signed_out(cx);
    }

    pub fn say(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        let text = text.into();
        self.notice = Some(text.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_secs(3)).await;
            let _ = this.update(cx, |this, cx| {
                if this.notice.as_deref() == Some(text.as_str()) {
                    this.notice = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn copy_link(&mut self, meeting: &Meeting, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(meeting.url.clone()));
        self.say("Link copied", cx);
    }

    /// Opens the meeting in its window, as its host.
    pub fn start(&mut self, meeting: &Meeting, cx: &mut Context<Self>) {
        self.enter(&meeting.code, &meeting.passcode, cx);
    }

    /// Opens meeting `code`'s window; with no passcode, it asks for one
    /// where the meeting has one.
    pub fn enter(&mut self, code: &str, passcode: &str, cx: &mut Context<Self>) {
        let target = Target {
            server: self.account.server.clone(),
            code: code.to_owned(),
            passcode: passcode.to_owned(),
            name: self.account.me.name.clone(),
        };
        crate::meeting::open(target, cx);
    }

    /// A new meeting, started now.
    pub fn new_meeting(&mut self, cx: &mut Context<Self>) {
        self.start_new(false, cx);
    }

    pub fn new_theater(&mut self, cx: &mut Context<Self>) {
        self.start_new(true, cx);
    }

    fn start_new(&mut self, theater: bool, cx: &mut Context<Self>) {
        let server = self.account.server.clone();
        cx.spawn(async move |this, cx| {
            let made =
                io(async move { server.create_meeting(&json!({"instant": true, "theater": theater})).await }).await;
            let _ = this.update(cx, |this, cx| match made {
                Ok(meeting) => this.start(&meeting, cx),
                Err(err) => this.say(err.to_string(), cx),
            });
        })
        .detach();
    }

    pub fn delete(&mut self, meeting: &Meeting, cx: &mut Context<Self>) {
        let (server, id) = (self.account.server.clone(), meeting.id);
        cx.spawn(async move |this, cx| {
            let done = io(async move { server.delete_meeting(id).await }).await;
            let _ = this.update(cx, |this, cx| {
                match done {
                    Ok(()) => this.say("Meeting deleted", cx),
                    Err(err) => this.say(err.to_string(), cx),
                }
                this.reload(cx);
            });
        })
        .detach();
    }

    fn join_box(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let input = match &self.join_input {
            Some(input) => input.clone(),
            None => {
                let input = cx.new(|cx| InputState::new(window, cx).placeholder("Meeting ID or link"));
                self._subs.push(cx.subscribe(&input, |this, input, ev: &InputEvent, cx| {
                    if let InputEvent::PressEnter { .. } = ev {
                        let typed = input.read(cx).value().trim().to_owned();
                        cx.emit(PortalEvent::Join((!typed.is_empty()).then_some(typed)));
                        let _ = this;
                    }
                }));
                self.join_input = Some(input.clone());
                input
            }
        };
        let go = clickable(div().id("join-go"), p.hover)
            .size(px(36.))
            .rounded(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(move |_, _, _, cx| {
                let typed = input.read(cx).value().trim().to_owned();
                cx.emit(PortalEvent::Join((!typed.is_empty()).then_some(typed)));
            }))
            .child(icon("chevron-right", 18., p.muted));
        div().px(px(10.)).flex().flex_col().gap(px(8.)).child(label(p, "Join a meeting")).child(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(div().flex_1().child(text_box(p, self.join_input.as_ref().expect("made above")).h(px(38.))))
                .child(go),
        )
    }

    fn nav(
        &self,
        p: &Palette,
        id: &'static str,
        name: &str,
        text: &'static str,
        page: Page,
        cx: &mut Context<Self>,
    ) -> Div {
        let on = match (self.page, page) {
            (Page::Meetings(_), Page::Meetings(_)) => true,
            (a, b) => a == b,
        };
        let row = nav_row(p, id, name, text, on).on_click(cx.listener(move |this, _, _, cx| this.go(page, cx)));
        marked(p, row, on)
    }

    fn sidebar(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let foot = AccountBox {
            me: self.account.me.clone(),
            picture: self.picture.clone(),
            online: self.online,
            settings_open: false,
            on_settings: Box::new(cx.listener(|this, _, _, cx| cx.emit(PortalEvent::Settings(this.account.clone())))),
            on_sign_out: Box::new(cx.listener(|this, _, _, cx| this.sign_out(cx))),
            update: crate::update_ui::button(p, "account-update", cx),
        };
        let head = drag_region(div().h(px(64.)).px(px(12.)).flex().items_center()).child(logo(22., p));
        div()
            .w(px(SIDEBAR_W))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(p.panel)
            // The window's corners don't clip it (chrome.rs).
            .rounded_tl(crate::chrome::inner_radius(window))
            .rounded_bl(crate::chrome::inner_radius(window))
            .px(px(EDGE))
            .pb(px(EDGE))
            .child(head)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(self.nav(p, "nav-home", "home", "Home", Page::Home, cx))
                    .child(self.nav(p, "nav-meetings", "calendar", "Meetings", Page::Meetings(Tab::Upcoming), cx))
                    .child(self.nav(p, "nav-recordings", "film", "Recordings", Page::Recordings, cx)),
            )
            .child(div().mt(px(26.)).child(self.join_box(p, window, cx)))
            .child(div().flex_1())
            .child(foot.render(p).mt(px(10.)))
    }

    fn topbar(&self, p: &Palette, cx: &mut Context<Self>) -> WindowBar {
        let title = match self.page {
            Page::Home => "Home",
            Page::Meetings(_) => "Meetings",
            Page::Recordings => "Recordings",
        };
        let schedule = tip(icon_button(p, "top-schedule", "calendar", 18.), "Schedule a meeting")
            .on_click(cx.listener(|this, _, _, cx| cx.emit(PortalEvent::Schedule(this.account.clone()))));
        let new = primary(p, "top-new", "", false)
            .h(px(36.))
            .px(px(14.))
            .child(icon("video", 17., p.accent_ink))
            .child("New meeting")
            .on_click(cx.listener(|this, _, _, cx| this.new_meeting(cx)));
        WindowBar::new()
            .h(px(60.))
            .pl(px(36.))
            .pr(px(10.))
            .gap(px(10.))
            .child(div().flex_1().text_size(px(17.)).font_weight(FontWeight::BOLD).child(title))
            .child(schedule)
            .child(new)
    }
}

enum Loaded {
    Home(Box<Home>),
    List(Tab, MeetingList),
    Recordings(Vec<Recording>),
}

impl Render for Portal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let (page, name) = match self.page {
            Page::Home => (self.home_page(&p, cx), "home"),
            Page::Meetings(tab) => (self.meetings_page(&p, tab, cx), tab.key()),
            Page::Recordings => (self.recordings_page(&p, cx), "recordings"),
        };
        let page = arrive(page, SharedString::from(format!("page-{name}")), 10., SMOOTH);
        let notice = self.notice.clone().map(|text| {
            div().absolute().top(px(16.)).left_0().right_0().flex().justify_center().child(arrive(
                crate::ui::toast(&p, text.clone()),
                SharedString::from(format!("notice-{text}")),
                -12.,
                SMOOTH,
            ))
        });
        div().size_full().flex().child(self.sidebar(&p, window, cx)).child(
            div().relative().flex_1().min_w_0().h_full().flex().flex_col().child(self.topbar(&p, cx)).child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(div().id("page").size_full().overflow_y_scroll().px(px(36.)).py(px(32.)).child(page))
                    .children(notice),
            ),
        )
    }
}
