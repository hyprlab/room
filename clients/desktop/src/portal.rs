//! The host portal, laid out as the web app's (app.html): the sidebar with
//! the logo, Home, Meetings and Recordings, Join a meeting, and the account
//! at its foot; the top bar with the page's title, Schedule and New meeting;
//! and the page (home_page.rs, lists.rs, pages.rs).

use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    ClipboardItem, Context, Div, Entity, EventEmitter, FontWeight, Image, SharedString, Subscription, Window, div, px,
};
use room_core::models::{Home, Meeting, MeetingList, MeetingPage, Recording, Report};
use room_core::rt::io;
use serde_json::json;

use crate::account_box::{AccountBox, EDGE, fetch_picture};
use crate::chrome::{WindowBar, drag_region};
use crate::meeting::Target;
use crate::motion::{SMOOTH, arrive};
use crate::palette::{Palette, palette};
use crate::store::Account;
use crate::turn;
use crate::ui::{clickable, icon, icon_button, label, logo, marked, nav_row, primary, text_box, tip};

pub const SIDEBAR_W: f32 = 276.;

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Home,
    Meetings(Tab),
    Recordings,
    /// One of the account's meetings (meeting_detail.html).
    Meeting(i64),
    /// A session's report (report.html).
    Report(i64),
    /// Admins: the server's numbers and what runs now (dashboard.html).
    Dashboard,
}

/// What a confirmed question does (`Portal::confirmed`).
#[derive(Clone)]
pub enum PortalDo {
    DeleteRecording(String),
    /// End a meeting in progress for everyone (Dashboard).
    EndSession(i64),
    /// Meeting, poll.
    DeletePoll(i64, i64),
}

/// A question to confirm, as the web app's `confirm()`.
#[derive(Clone)]
pub struct Ask {
    pub title: String,
    pub text: String,
    pub yes: &'static str,
    pub then: PortalDo,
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
    /// Edit one of the account's meetings.
    Edit(Account, i64),
    /// Write a poll for meeting `.1`, or change poll `.2`.
    Poll(Account, i64, Option<serde_json::Value>),
    /// Ask before something that can't be undone.
    Confirm(Ask),
    Settings(Account),
    /// Ask before signing out.
    AskSignOut,
}

pub struct Portal {
    pub account: Account,
    pub page: Page,
    pub home: Option<Home>,
    pub list: Option<(Tab, MeetingList)>,
    pub recordings: Option<Vec<Recording>>,
    pub meeting: Option<MeetingPage>,
    /// The meeting page's polls, written ahead.
    pub polls: Option<Vec<serde_json::Value>>,
    pub report: Option<Report>,
    pub overview: Option<room_core::models::ServerOverview>,
    /// A deleted meeting that Undo brings back, while its notice shows.
    pub undo: Option<i64>,
    pub error: Option<String>,
    pub notice: Option<String>,
    /// The account's picture, and whether the server answered last time.
    pub picture: Option<Arc<Image>>,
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
            meeting: None,
            polls: None,
            report: None,
            overview: None,
            undo: None,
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
                    if matches!(this.page, Page::Home | Page::Dashboard) || ticks.is_multiple_of(6) {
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
        // Another meeting's page or report doesn't show the last one's.
        if self.meeting.as_ref().is_some_and(|m| page != Page::Meeting(m.meeting.id)) {
            self.meeting = None;
            self.polls = None;
        }
        if self.report.as_ref().is_some_and(|r| page != Page::Report(r.session.id)) {
            self.report = None;
        }
        self.page = page;
        self.error = None;
        self.reload(cx);
        cx.notify();
    }

    /// Fetches what the page shows.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let server = self.account.server.clone();
        let page = self.page;
        if let Page::Meeting(id) = page {
            self.load_polls(id, cx);
        }
        cx.spawn(async move |this, cx| {
            let result = io(async move {
                match page {
                    Page::Home => server.home().await.map(|h| Loaded::Home(Box::new(h))),
                    Page::Meetings(tab) => server.meetings(tab.key()).await.map(|l| Loaded::List(tab, l)),
                    Page::Recordings => server.recordings().await.map(|r| Loaded::Recordings(r.recordings)),
                    Page::Meeting(id) => server.meeting_page(id).await.map(|m| Loaded::Meeting(Box::new(m))),
                    Page::Report(id) => server.report(id).await.map(|r| Loaded::Report(Box::new(r))),
                    Page::Dashboard => server.server_overview().await.map(|o| Loaded::Dashboard(Box::new(o))),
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
                    Ok(Loaded::Meeting(page)) => this.meeting = Some(*page),
                    Ok(Loaded::Report(report)) => this.report = Some(*report),
                    Ok(Loaded::Dashboard(overview)) => this.overview = Some(*overview),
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
        self.undo = None;
        self.notice = Some(text.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(std::time::Duration::from_secs(3)).await;
            let _ = this.update(cx, |this, cx| {
                if this.notice.as_deref() == Some(text.as_str()) {
                    this.notice = None;
                    this.undo = None;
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

    /// The invitation, as the web app's Copy invitation copies it.
    pub fn copy_invitation(&mut self, id: i64, cx: &mut Context<Self>) {
        let server = self.account.server.clone();
        cx.spawn(async move |this, cx| {
            let text = io(async move { server.invitation(id).await }).await;
            let _ = this.update(cx, |this, cx| match text {
                Ok(text) => {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                    this.say("Invitation copied", cx);
                }
                Err(err) => this.say(err.to_string(), cx),
            });
        })
        .detach();
    }

    pub fn edit(&mut self, id: i64, cx: &mut Context<Self>) {
        cx.emit(PortalEvent::Edit(self.account.clone(), id));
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

    /// Deletes a meeting, with Undo, as the web app does.
    pub fn delete(&mut self, meeting: &Meeting, cx: &mut Context<Self>) {
        let (server, id) = (self.account.server.clone(), meeting.id);
        cx.spawn(async move |this, cx| {
            let done = io(async move { server.delete_meeting(id).await }).await;
            let _ = this.update(cx, |this, cx| {
                match done {
                    Ok(()) => {
                        this.say("Meeting deleted", cx);
                        this.undo = Some(id);
                    }
                    Err(err) => this.say(err.to_string(), cx),
                }
                this.reload(cx);
            });
        })
        .detach();
    }

    /// Undo on the deleted meeting's notice: it comes back.
    pub fn undo_delete(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.undo.take() else { return };
        self.notice = None;
        let server = self.account.server.clone();
        self.run(
            async move { server.post_value(&format!("/meetings/{id}/restore"), &json!({})).await.map(|_| ()) },
            None,
            cx,
        );
    }

    /// Runs `job`; says `done` after, or what went wrong, and reloads.
    pub fn run<F>(&mut self, job: F, done: Option<&'static str>, cx: &mut Context<Self>)
    where
        F: std::future::Future<Output = Result<(), room_core::api::ApiError>> + Send + 'static,
    {
        cx.spawn(async move |this, cx| {
            let result = io(job).await;
            let _ = this.update(cx, |this, cx| {
                match (result, done) {
                    (Ok(()), Some(words)) => this.say(words, cx),
                    (Ok(()), None) => {}
                    (Err(err), _) => this.say(err.to_string(), cx),
                }
                this.reload(cx);
            });
        })
        .detach();
    }

    /// The question was answered yes.
    pub fn confirmed(&mut self, then: PortalDo, cx: &mut Context<Self>) {
        let server = self.account.server.clone();
        match then {
            PortalDo::DeleteRecording(token) => self.run(
                async move { server.post_value(&format!("/recordings/{token}/delete"), &json!({})).await.map(|_| ()) },
                Some("Recording deleted"),
                cx,
            ),
            PortalDo::EndSession(id) => self.run(
                async move { server.post_value(&format!("/dashboard/sessions/{id}/end"), &json!({})).await.map(|_| ()) },
                Some("Meeting ended"),
                cx,
            ),
            PortalDo::DeletePoll(meeting, poll) => self.run(
                async move {
                    server.post_value(&format!("/meetings/{meeting}/polls/{poll}/delete"), &json!({})).await.map(|_| ())
                },
                Some("Poll deleted"),
                cx,
            ),
        }
    }

    fn load_polls(&mut self, id: i64, cx: &mut Context<Self>) {
        let server = self.account.server.clone();
        cx.spawn(async move |this, cx| {
            let polls = io(async move { server.meeting_polls(id).await }).await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(polls) = polls {
                    this.polls = Some(polls);
                }
                cx.notify();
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
            (Page::Meetings(_) | Page::Meeting(_) | Page::Report(_), Page::Meetings(_)) => true,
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
            on_sign_out: Box::new(cx.listener(|_, _, _, cx| cx.emit(PortalEvent::AskSignOut))),
            update: crate::update_ui::button(p, "account-update", cx),
        };
        let head = drag_region(div().h(px(64.)).px(px(12.)).flex().items_center()).child(logo(22., p));
        let inside = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .px(px(EDGE))
            .child(head)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(self.nav(p, "nav-home", "home", "Home", Page::Home, cx))
                    .child(self.nav(p, "nav-meetings", "calendar", "Meetings", Page::Meetings(Tab::Upcoming), cx))
                    .child(self.nav(p, "nav-recordings", "film", "Recordings", Page::Recordings, cx))
                    .when(self.account.me.admin, |d| {
                        d.child(self.nav(p, "nav-dashboard", "gauge", "Dashboard", Page::Dashboard, cx))
                    }),
            )
            .child(div().mt(px(26.)).child(self.join_box(p, window, cx)));
        div()
            .w(px(SIDEBAR_W))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(p.panel)
            // The window's corners don't clip it (chrome.rs).
            .rounded_tl(crate::chrome::inner_radius(window))
            .rounded_bl(crate::chrome::inner_radius(window))
            .child(turn::side(inside, false, window, cx))
            // The account stays where it is while Settings turns (turn.rs).
            .child(div().px(px(EDGE)).pb(px(EDGE)).child(foot.render(p).mt(px(10.))))
    }

    fn topbar(&self, p: &Palette, window: &Window, cx: &mut Context<Self>) -> WindowBar {
        let title = match self.page {
            Page::Home => "Home".to_owned(),
            Page::Meetings(_) => "Meetings".into(),
            Page::Recordings => "Recordings".into(),
            Page::Meeting(_) => self.meeting.as_ref().map(|m| m.meeting.topic.clone()).unwrap_or_default(),
            Page::Report(_) => "Report".into(),
            Page::Dashboard => "Dashboard".into(),
        };
        let schedule = tip(icon_button(p, "top-schedule", "calendar", 18.), "Schedule a meeting")
            .on_click(cx.listener(|this, _, _, cx| cx.emit(PortalEvent::Schedule(this.account.clone()))));
        let new = primary(p, "top-new", "", false)
            .h(px(36.))
            .px(px(14.))
            .child(icon("video", 17., p.accent_ink))
            .child("New meeting")
            .on_click(cx.listener(|this, _, _, cx| this.new_meeting(cx)));
        let held = div()
            .pl(px(36.))
            .pr(px(10.))
            .gap(px(10.))
            .child(div().flex_1().text_size(px(17.)).font_weight(FontWeight::BOLD).child(title))
            .child(schedule)
            .child(new);
        WindowBar::new().h(px(60.)).pr(px(10.)).child(turn::bar_part(held, false, false, window, cx))
    }
}

enum Loaded {
    Home(Box<Home>),
    List(Tab, MeetingList),
    Recordings(Vec<Recording>),
    Meeting(Box<MeetingPage>),
    Report(Box<Report>),
    Dashboard(Box<room_core::models::ServerOverview>),
}

impl Render for Portal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let (page, name) = match self.page {
            Page::Home => (self.home_page(&p, cx), "home"),
            Page::Meetings(tab) => (self.meetings_page(&p, tab, cx), tab.key()),
            Page::Recordings => (self.recordings_page(&p, cx), "recordings"),
            Page::Meeting(id) => (self.meeting_detail(&p, id, cx), "meeting"),
            Page::Report(id) => (self.report_page(&p, id, cx), "report"),
            Page::Dashboard => (self.dashboard_page(&p, cx), "dashboard"),
        };
        let page = arrive(page, SharedString::from(format!("page-{name}")), 10., SMOOTH);
        let notice = self.notice.clone().map(|text| {
            let undo = self.undo.is_some().then(|| {
                crate::ui::ghost(&p, "notice-undo", "Undo")
                    .ml(px(14.))
                    .py(px(3.))
                    .on_click(cx.listener(|this, _, _, cx| this.undo_delete(cx)))
            });
            div().absolute().top(px(16.)).left_0().right_0().flex().justify_center().child(arrive(
                crate::ui::toast(&p, text.clone()).children(undo),
                SharedString::from(format!("notice-{text}")),
                -12.,
                SMOOTH,
            ))
        });
        let scroll = div().id("page").size_full().overflow_y_scroll().px(px(36.)).py(px(32.)).child(page);
        div().size_full().flex().child(self.sidebar(&p, window, cx)).child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(self.topbar(&p, window, cx))
                .child(
                    div().relative().flex_1().min_h_0().child(turn::main(scroll, false, window, cx)).children(notice),
                ),
        )
    }
}
