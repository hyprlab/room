//! Settings, a two-pane window as the web app's (partials/settings.html):
//! the sections on the left, the chosen one on the right. Appearance, Audio
//! and video (devices, and how to join), Account, About.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, EventEmitter, FontWeight, SharedString, Window, div, px};
use room_core::camera::CameraInfo;
use room_core::rt::io;

use crate::palette::{Palette, palette, set_preference};
use crate::store::{Account, prefs, update};
use crate::ui::{clickable, ghost, icon, label, menu_choice, switch};

pub enum SettingsEvent {
    SignOut,
    Close,
}

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Appearance,
    Media,
    Account,
    About,
}

const SECTIONS: [(Section, &str, &str); 4] = [
    (Section::Appearance, "sun", "Appearance"),
    (Section::Media, "video", "Audio and video"),
    (Section::Account, "account", "Account"),
    (Section::About, "about", "About"),
];

#[derive(Default)]
struct Devices {
    cameras: Vec<CameraInfo>,
    mics: Vec<(String, String)>,
    speakers: Vec<(String, String)>,
}

pub struct SettingsDialog {
    account: Option<Account>,
    section: Section,
    devices: Option<Devices>,
}

impl EventEmitter<SettingsEvent> for SettingsDialog {}

impl SettingsDialog {
    pub fn new(account: Option<Account>, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            let found = io(async move {
                let audio = room_core::call::platform_audio();
                let pairs = |list: Vec<(String, String)>| list;
                let (mics, speakers) = match &audio {
                    Some(a) => (
                        pairs(a.recording_devices().map(|d| (d.id.as_str().to_owned(), d.name.clone())).collect()),
                        pairs(a.playout_devices().map(|d| (d.id.as_str().to_owned(), d.name.clone())).collect()),
                    ),
                    None => Default::default(),
                };
                Devices { cameras: room_core::camera::list(), mics, speakers }
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                this.devices = Some(found);
                cx.notify();
            });
        })
        .detach();
        Self { account, section: Section::Appearance, devices: None }
    }

    fn rail(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        div().w(px(200.)).flex_none().flex().flex_col().gap(px(2.)).children(SECTIONS.iter().filter_map(
            |&(s, glyph, text)| {
                if s == Section::Account && self.account.is_none() {
                    return None;
                }
                let on = s == self.section;
                Some(
                    clickable(div().id(text), p.hover)
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(9.))
                        .text_size(px(14.))
                        .font_weight(if on { FontWeight::BOLD } else { FontWeight::MEDIUM })
                        .text_color(if on { p.ink } else { p.muted })
                        .when(on, |d| d.bg(p.selected))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.section = s;
                            cx.notify();
                        }))
                        .child(icon(glyph, 17., if on { p.ink } else { p.muted }))
                        .child(text),
                )
            },
        ))
    }

    fn appearance(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let theme = prefs(cx).theme;
        div().flex().flex_col().gap(px(4.)).child(label(p, "Theme").mb(px(6.))).children(
            [("dark", "Dark"), ("light", "Light"), ("system", "Match the computer")].map(|(key, text)| {
                menu_choice(p, ElementId::Name(SharedString::from(format!("theme-{key}"))), text, theme == key)
                    .on_click(cx.listener(move |_, _, window, cx| {
                        update(cx, |s| s.prefs.theme = key.into());
                        set_preference(key, window, cx);
                    }))
            }),
        )
    }

    fn device_list(
        &self,
        p: &Palette,
        what: &'static str,
        list: Vec<(String, String)>,
        chosen: Option<String>,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut out = div().flex().flex_col().gap(px(2.)).child(label(p, what).mt(px(10.)).mb(px(4.)));
        if list.is_empty() {
            return out.child(div().text_size(px(13.5)).text_color(p.faint).child("None found"));
        }
        for (i, (id, name)) in list.into_iter().enumerate() {
            let on = chosen.as_deref().map_or(i == 0, |c| c == id);
            let key = ElementId::Name(SharedString::from(format!("{what}-{i}")));
            out = out.child(menu_choice(p, key, name, on).on_click(cx.listener(move |_, _, _, cx| {
                let id = Some(id.clone());
                update(cx, |s| match what {
                    "Camera" => s.prefs.camera = id,
                    "Microphone" => s.prefs.microphone = id,
                    _ => s.prefs.speaker = id,
                });
            })));
        }
        out
    }

    fn media(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let chosen = prefs(cx);
        let Some(devices) = &self.devices else {
            return div().text_color(p.faint).child("Looking for cameras and microphones…");
        };
        let cameras = devices.cameras.iter().map(|c| (c.id.clone(), c.name.clone())).collect();
        let (mics, speakers) = (devices.mics.clone(), devices.speakers.clone());
        let toggle = |f: fn(&mut room_core::accounts::Prefs)| {
            move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut gpui_kit::App| update(cx, |s| f(&mut s.prefs))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(self.device_list(p, "Camera", cameras, chosen.camera.clone(), cx))
            .child(self.device_list(p, "Microphone", mics, chosen.microphone.clone(), cx))
            .child(self.device_list(p, "Speaker", speakers, chosen.speaker.clone(), cx))
            .child(label(p, "Joining").mt(px(14.)).mb(px(4.)))
            .child(switch(
                p,
                "join-muted",
                "Join with my microphone off",
                chosen.join_muted,
                toggle(|p| p.join_muted = !p.join_muted),
            ))
            .child(switch(
                p,
                "join-video-off",
                "Join with my video off",
                chosen.join_video_off,
                toggle(|p| p.join_video_off = !p.join_video_off),
            ))
            .child(switch(p, "mirror", "Mirror my video", chosen.mirror, toggle(|p| p.mirror = !p.mirror)))
    }

    fn account_pane(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(account) = &self.account else { return div() };
        let row = |k: &str, v: String| {
            div()
                .flex()
                .gap(px(16.))
                .py(px(4.))
                .child(div().w(px(90.)).text_color(p.faint).child(k.to_owned()))
                .child(v)
        };
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .text_size(px(14.))
            .child(row("Name", account.me.name.clone()))
            .child(row("Email", account.me.email.clone()))
            .child(row("Server", account.server.url.clone()))
            .child(
                div().mt(px(16.)).flex().gap(px(10.)).child(
                    ghost(p, "settings-sign-out", "Sign out")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::SignOut))),
                ),
            )
            .child(
                div()
                    .mt(px(8.))
                    .text_size(px(13.))
                    .text_color(p.faint)
                    .child("Your name, password and picture are changed on the server's website, under Settings."),
            )
    }

    fn about(&self, p: &Palette) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .text_size(px(14.))
            .child(
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::BOLD)
                    .child(concat!("Room ", env!("CARGO_PKG_VERSION"))),
            )
            .child(div().text_color(p.muted).child("The desktop app for Room, self-hosted video meetings."))
            .child(div().text_color(p.faint).child("© Hyprlab. AGPL-3.0-or-later."))
    }
}

impl Render for SettingsDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let weak = cx.entity().downgrade();
        let close = move |_: &mut Window, cx: &mut gpui_kit::App| {
            let _ = weak.update(cx, |_, cx| cx.emit(SettingsEvent::Close));
        };
        let pane = match self.section {
            Section::Appearance => self.appearance(&p, cx),
            Section::Media => self.media(&p, cx),
            Section::Account => self.account_pane(&p, cx),
            Section::About => self.about(&p),
        };
        let body = div()
            .h(px(440.))
            .flex()
            .gap(px(20.))
            .child(self.rail(&p, cx))
            .child(div().id("settings-pane").flex_1().min_w_0().overflow_y_scroll().child(pane));
        crate::modal::dialog(&p, "Settings", 720., close, body)
    }
}
