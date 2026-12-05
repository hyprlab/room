//! Settings, the web app's two-pane window (partials/settings.html): the
//! sections down the left under Preferences and, for admins only, Server
//! (the server's own settings, which every admin route checks again), About
//! at the rail's foot, and the chosen section on the right under its title.
//! What is kept on the server comes from `GET /api/v1/settings` and is saved
//! through the routes the web app posts to; what is this computer's (its
//! camera, microphone and speaker) is kept here (store.rs).

mod account;
mod admin;
mod inputs;
mod look;
mod media;
mod meetings;

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, ElementId, EventEmitter, FontWeight, SharedString, Window, div, px};
use room_core::models::Settings;
use room_core::rt::io;
use serde_json::{Value, json};

use self::inputs::Inputs;
use self::media::Devices;
use crate::palette::{Palette, palette};
use crate::store::Account;
use crate::ui::{clickable, error_line, icon, icon_button, label};

pub enum SettingsEvent {
    SignOut,
    Close,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Section {
    Account,
    Meetings,
    Media,
    Appearance,
    Shortcuts,
    Admin,
    Security,
    About,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Section::Account => "Account",
            Section::Meetings => "Meetings",
            Section::Media => "Audio & video",
            Section::Appearance => "Appearance",
            Section::Shortcuts => "Keyboard shortcuts",
            Section::Admin => "Admin",
            Section::Security => "Security",
            Section::About => "About",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Section::Account => "account",
            Section::Meetings => "calendar",
            Section::Media => "video",
            Section::Appearance => "sun",
            Section::Shortcuts => "keyboard",
            Section::Admin => "admin",
            Section::Security => "security",
            Section::About => "about",
        }
    }
}

pub struct SettingsDialog {
    pub account: Option<Account>,
    section: Section,
    pub data: Option<Settings>,
    devices: Option<Devices>,
    /// The drop-down that is open, by name.
    pub open: Option<&'static str>,
    inputs: Option<Inputs>,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub avatar: Option<std::sync::Arc<gpui_kit::Image>>,
    /// The user whose password is being reset, and the one Delete was
    /// pressed for once (a second press deletes).
    pub resetting: Option<i64>,
    pub deleting: Option<i64>,
}

impl EventEmitter<SettingsEvent> for SettingsDialog {}

impl SettingsDialog {
    pub fn new(account: Option<Account>, cx: &mut Context<Self>) -> Self {
        let section = if account.is_some() { Section::Account } else { Section::Media };
        let mut dialog = Self {
            account,
            section,
            data: None,
            devices: None,
            open: None,
            inputs: None,
            error: None,
            notice: None,
            avatar: None,
            resetting: None,
            deleting: None,
        };
        dialog.load(cx);
        dialog.find_devices(cx);
        dialog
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
                        if data.admin.is_none() && matches!(this.section, Section::Admin | Section::Security) {
                            this.section = Section::Account;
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

    fn sections(&self) -> Vec<(Section, &'static str)> {
        let mut list = Vec::new();
        if self.account.is_some() {
            list.extend([(Section::Account, "Preferences"), (Section::Meetings, "Preferences")]);
        }
        list.extend([
            (Section::Media, "Preferences"),
            (Section::Appearance, "Preferences"),
            (Section::Shortcuts, "Preferences"),
        ]);
        if self.data.as_ref().is_some_and(|d| d.admin.is_some()) {
            list.extend([(Section::Admin, "Server"), (Section::Security, "Server")]);
        }
        list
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

    fn rail_item(&self, p: &Palette, section: Section, cx: &mut Context<Self>) -> Div {
        let on = section == self.section;
        let row = clickable(div().id(ElementId::Name(SharedString::from(section.title()))), p.hover)
            .flex()
            .items_center()
            .gap(px(12.))
            .h(px(38.))
            .px(px(12.))
            .rounded(px(10.))
            .text_size(px(14.5))
            .font_weight(if on { FontWeight::BOLD } else { FontWeight::MEDIUM })
            .text_color(if on { p.ink } else { p.muted })
            .when(on, |d| d.bg(p.selected))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.section = section;
                (this.error, this.notice, this.open) = (None, None, None);
                cx.notify();
            }))
            .child(icon(section.icon(), 18., if on { p.ink } else { p.muted }))
            .child(section.title());
        div().relative().child(row).when(on, |d| {
            d.child(div().absolute().left(px(-4.)).top(px(10.)).w(px(3.)).h(px(18.)).rounded(px(2.)).bg(p.accent))
        })
    }

    fn rail(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut list = div().flex().flex_col().gap(px(2.));
        let mut group = "";
        for (section, heading) in self.sections() {
            if heading != group {
                list = list
                    .child(label(p, heading).px(px(10.)).pt(px(if group.is_empty() { 4. } else { 16. })).pb(px(6.)));
                group = heading;
            }
            list = list.child(self.rail_item(p, section, cx));
        }
        div()
            .w(px(224.))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .p(px(12.))
            .bg(p.panel)
            .border_r_1()
            .border_color(p.line)
            .rounded_l(px(16.))
            .child(
                div()
                    .px(px(10.))
                    .pt(px(10.))
                    .pb(px(12.))
                    .text_size(px(18.))
                    .font_weight(FontWeight::BOLD)
                    .child("Settings"),
            )
            .child(list)
            .child(div().flex_1())
            .child(div().pt(px(10.)).border_t_1().border_color(p.line).child(self.rail_item(p, Section::About, cx)))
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
            Section::Appearance => self.appearance_pane(p, cx).into_any_element(),
            Section::Shortcuts => self.shortcuts_pane(p).into_any_element(),
            Section::Admin => self.admin_pane(p, window, cx).into_any_element(),
            Section::Security => self.security_pane(p, cx).into_any_element(),
            Section::About => self.about_pane(p).into_any_element(),
        }
    }
}

impl Render for SettingsDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        self.ensure_inputs(window, cx);
        let head = div()
            .h(px(64.))
            .flex_none()
            .px(px(26.))
            .flex()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(p.line)
            .child(div().text_size(px(17.)).font_weight(FontWeight::BOLD).child(self.section.title()))
            .child(
                icon_button(&p, "settings-close", "close", 18.)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Close))),
            );
        let notice = self
            .notice
            .clone()
            .map(|n| div().mb(px(10.)).px(px(12.)).py(px(9.)).rounded(px(9.)).bg(p.wash).text_size(px(13.5)).child(n));
        let pane = self.pane(&p, window, cx);
        let body = div()
            .id("settings-pane")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(26.))
            .py(px(20.))
            .children(self.error.clone().map(|e| error_line(&p, e).mb(px(10.))))
            .children(notice)
            .child(pane);
        div()
            .w(px(900.))
            .h(px(640.))
            .max_w_full()
            .max_h_full()
            .flex()
            .rounded(px(16.))
            .bg(p.surface)
            .border_1()
            .border_color(p.line)
            .shadow_lg()
            .text_color(p.ink)
            .occlude()
            .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.rail(&p, cx))
            .child(div().flex_1().min_w_0().h_full().flex().flex_col().child(head).child(body))
    }
}
