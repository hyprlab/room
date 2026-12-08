//! Settings, a page over the whole main window as Flaq's are (frame.rs): the
//! back arrow and the sections down the left, where the portal's sidebar
//! was, under Preferences and, for admins only, Server; About at the rail's
//! foot; the chosen section on the right under its title. The Server
//! sections show only when the server sends them, which it does for admins
//! alone, and every route they post to checks that again.
//!
//! What is kept on the server comes from `GET /api/v1/settings` (and
//! `/api/v1/server` for Overview) and is saved through the routes the web
//! app posts to; what is this computer's (its camera, microphone and
//! speaker) is kept here (store.rs).

mod account;
mod admin;
mod frame;
mod inputs;
mod look;
mod mail;
mod media;
mod meetings;
mod overview;
mod users;

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, EventEmitter, FocusHandle, Task, Window, div};
use room_core::models::{ServerOverview, Settings};
use room_core::rt::io;
use serde_json::{Value, json};

use self::inputs::Inputs;
use self::media::Devices;
use crate::palette::Palette;
use crate::store::Account;

pub enum SettingsEvent {
    SignOut,
    Close,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Section {
    Account,
    Meetings,
    Media,
    Shortcuts,
    Overview,
    General,
    Users,
    Security,
    Email,
    About,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Section::Account => "Account",
            Section::Meetings => "Meetings",
            Section::Media => "Audio & video",
            Section::Shortcuts => "Keyboard shortcuts",
            Section::Overview => "Overview",
            Section::General => "General",
            Section::Users => "Users",
            Section::Security => "Security",
            Section::Email => "Email",
            Section::About => "About",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Section::Account => "account",
            Section::Meetings => "calendar",
            Section::Media => "video",
            Section::Shortcuts => "keyboard",
            Section::Overview => "gauge",
            Section::General => "settings",
            Section::Users => "people",
            Section::Security => "security",
            Section::Email => "mail",
            Section::About => "about",
        }
    }

    /// The sections only an admin sees.
    fn server(self) -> bool {
        matches!(self, Section::Overview | Section::General | Section::Users | Section::Security | Section::Email)
    }
}

pub struct SettingsPage {
    pub account: Option<Account>,
    section: Section,
    pub data: Option<Settings>,
    /// Overview's numbers and the meetings running, while it is open.
    pub overview: Option<ServerOverview>,
    devices: Option<Devices>,
    /// The drop-down that is open, by name, and where its box is.
    pub open: Option<&'static str>,
    pub open_at: Option<gpui_kit::Bounds<gpui_kit::Pixels>>,
    /// The window's size at the last render, which drop-downs keep inside.
    pub viewport: gpui_kit::Bounds<gpui_kit::Pixels>,
    inputs: Option<Inputs>,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub avatar: Option<std::sync::Arc<gpui_kit::Image>>,
    /// The user whose password is being reset, and the one Delete was
    /// pressed for once (a second press deletes).
    pub resetting: Option<i64>,
    pub deleting: Option<i64>,
    /// The meeting End was pressed for once, in Overview.
    pub ending: Option<i64>,
    /// Add user: whether the password is temporary (its user chooses their
    /// own at their first sign-in), and another one for the box, from the
    /// server, put there at the next render; and whether the server emails
    /// them their sign-in details.
    pub temporary: bool,
    pub email_them: bool,
    pub suggested: Option<String>,
    focus: FocusHandle,
    _refresh: Option<Task<()>>,
}

impl EventEmitter<SettingsEvent> for SettingsPage {}

impl SettingsPage {
    pub fn new(account: Option<Account>, cx: &mut Context<Self>) -> Self {
        let section = if account.is_some() { Section::Account } else { Section::Media };
        let mut page = Self {
            account,
            section,
            data: None,
            overview: None,
            devices: None,
            open: None,
            open_at: None,
            viewport: gpui_kit::Bounds::new(
                gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(0.)),
                gpui_kit::size(gpui_kit::px(1180.), gpui_kit::px(760.)),
            ),
            inputs: None,
            error: None,
            notice: None,
            avatar: None,
            resetting: None,
            deleting: None,
            ending: None,
            temporary: true,
            email_them: false,
            suggested: None,
            focus: cx.focus_handle(),
            _refresh: None,
        };
        page.load(cx);
        page.find_devices(cx);
        page
    }

    /// What the server keeps, fetched again after anything changes there.
    pub fn load(&mut self, cx: &mut Context<Self>) {
        let Some(account) = &self.account else { return };
        let server = account.server.clone();
        cx.spawn(async move |this, cx| {
            let found = io(async move { server.settings().await }).await;
            let _ = this.update(cx, |this, cx| {
                match found {
                    Ok(data) => {
                        let picture = data.account.avatar.clone();
                        // An account no longer an admin leaves the Server sections.
                        if data.admin.is_none() && this.section.server() {
                            this.open_section(Section::Account, cx);
                            this.notice = Some("This account is no longer an admin on this server.".into());
                        }
                        this.data = Some(data);
                        this.load_avatar(picture, cx);
                    }
                    Err(err) if err.status() == 404 => {
                        this.error = Some(
                            "This server runs a Room from before these settings came to the app. Change them in Settings on its website, or update the server."
                                .into(),
                        )
                    }
                    Err(err) => this.error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The server signed in to, as people write it: no scheme.
    fn host(&self) -> Option<String> {
        let url = &self.account.as_ref()?.server.url;
        Some(url.trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').to_owned())
    }

    fn is_admin(&self) -> bool {
        self.data.as_ref().is_some_and(|d| d.admin.is_some())
    }

    fn sections(&self) -> Vec<(Section, &'static str)> {
        let mut list = Vec::new();
        if self.account.is_some() {
            list.extend([(Section::Account, "Preferences"), (Section::Meetings, "Preferences")]);
        }
        list.extend([(Section::Media, "Preferences"), (Section::Shortcuts, "Preferences")]);
        if self.is_admin() {
            list.extend(
                [Section::Overview, Section::General, Section::Users, Section::Security, Section::Email]
                    .map(|s| (s, "Server")),
            );
        }
        list
    }

    pub fn open_section(&mut self, section: Section, cx: &mut Context<Self>) {
        self.section = section;
        (self.error, self.notice, self.open, self.ending) = (None, None, None, None);
        self._refresh = (section == Section::Overview).then(|| self.watch_overview(cx));
        cx.notify();
    }

    /// Posts `body` to one of the web app's routes; `then` gets the answer.
    /// A refusal is shown, and what is kept is fetched again.
    pub fn post(
        &mut self,
        path: String,
        body: Value,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Value, &mut Context<Self>) + 'static,
    ) {
        let Some(account) = &self.account else { return };
        let server = account.server.clone();
        self.error = None;
        cx.spawn(async move |this, cx| {
            let answer = io(async move { server.post_value(&path, &body).await }).await;
            let _ = this.update(cx, |this, cx| {
                match answer {
                    Ok(value) => then(this, value, cx),
                    Err(err) => {
                        this.error = Some(err.to_string());
                        this.load(cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// One preference or meeting default, changed here at once and saved.
    pub fn set(&mut self, group: &'static str, key: String, value: Value, cx: &mut Context<Self>) {
        if let Some(data) = &mut self.data {
            let map = if group == "prefs" { &mut data.prefs } else { &mut data.defaults };
            map.insert(key.clone(), value.clone());
        }
        self.post("/settings".into(), json!({ group: { key: value } }), cx, |_, _, _| {});
        cx.notify();
    }

    pub fn flag(&self, group: &str, key: &str) -> bool {
        let Some(data) = &self.data else { return false };
        let map = if group == "prefs" { &data.prefs } else { &data.defaults };
        map.get(key).and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn say(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.notice = Some(text.into());
        cx.notify();
    }

    fn pane(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.account.is_some() && self.data.is_none() && !matches!(self.section, Section::About | Section::Shortcuts)
        {
            let text = if self.error.is_some() { "" } else { "Loading…" };
            return div().text_color(p.faint).child(text).into_any_element();
        }
        match self.section {
            Section::Account => self.account_pane(p, window, cx).into_any_element(),
            Section::Meetings => self.meetings_pane(p, cx).into_any_element(),
            Section::Media => self.media_pane(p, cx).into_any_element(),
            Section::Shortcuts => self.shortcuts_pane(p).into_any_element(),
            Section::Overview => self.overview_pane(p, cx).into_any_element(),
            Section::General => self.general_pane(p, cx).into_any_element(),
            Section::Users => self.users_pane(p, cx).into_any_element(),
            Section::Security => self.security_pane(p, cx).into_any_element(),
            Section::Email => self.email_pane(p, cx).into_any_element(),
            Section::About => self.about_pane(p, cx).into_any_element(),
        }
    }
}
