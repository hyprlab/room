//! Appearance and Keyboard shortcuts, as the web app's sections
//! (appearance.html, shortcuts.html), and About, as Flaq's: the app's mark,
//! its version and license, the server it is signed in to, and what is new.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, SharedString, div, px};
use serde_json::json;

use super::SettingsPage;
use crate::palette::{Palette, set_preference};
use crate::store::{prefs, update};
use crate::ui::{ghost, hint, label, mark};

/// The shortcuts the app has, as the web app lists them.
const SHORTCUTS: [(&str, &str); 7] = [
    ("Alt A", "Mute or unmute"),
    ("Alt V", "Start or stop video"),
    ("Alt S", "Share the screen"),
    ("Alt H", "Chat"),
    ("Alt U", "Participants"),
    ("Alt Y", "Raise or lower your hand"),
    ("Alt F", "Full screen"),
];

impl SettingsPage {
    pub fn appearance_pane(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let theme =
            self.data.as_ref().map(|d| d.account.theme.clone()).filter(|t| !t.is_empty()).unwrap_or(prefs(cx).theme);
        let chip = |key: &'static str, words: &'static str| {
            let on = theme == key;
            let swatch = match key {
                "light" => gpui_kit::rgb(0xF6F6F6).into(),
                "dark" => gpui_kit::rgb(0x212830).into(),
                _ => p.field,
            };
            div()
                .id(ElementId::Name(SharedString::from(format!("theme-{key}"))))
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(14.))
                .py(px(10.))
                .rounded(px(10.))
                .border_1()
                .border_color(if on { p.accent } else { p.line_strong })
                .when(on, |d| d.bg(p.selected))
                .cursor_pointer()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(14.))
                .on_click(cx.listener(move |this, _, window, cx| {
                    update(cx, |s| s.prefs.theme = key.into());
                    set_preference(key, window, cx);
                    if let Some(data) = &mut this.data {
                        data.account.theme = key.into();
                        this.post("/settings".into(), json!({"theme": key}), cx, |_, _, _| {});
                    }
                    cx.notify();
                }))
                .child(div().size(px(16.)).rounded_full().bg(swatch).border_1().border_color(p.line_strong))
                .child(words)
        };
        div()
            .flex()
            .flex_col()
            .child(label(p, "Theme").mb(px(10.)))
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(chip("system", "System"))
                    .child(chip("light", "Light"))
                    .child(chip("dark", "Dark")),
            )
            .child(div().mt(px(14.)).child(hint(p, "The meeting window is always dark, so video stands out.")))
    }

    pub fn shortcuts_pane(&self, p: &Palette) -> Div {
        let key = |k: &str| {
            div()
                .px(px(7.))
                .py(px(2.))
                .rounded(px(6.))
                .border_1()
                .border_color(p.line_strong)
                .bg(p.field)
                .text_size(px(12.5))
                .font_weight(FontWeight::BOLD)
                .child(k.to_owned())
        };
        div().flex().flex_col().gap(px(10.)).child(hint(p, "In a meeting.")).children(SHORTCUTS.iter().map(
            |(keys, what)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .child(div().w(px(110.)).flex().gap(px(4.)).children(keys.split(' ').map(key)))
                    .child(div().text_size(px(14.5)).child(*what))
            },
        ))
    }

    pub fn about_pane(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let version = env!("CARGO_PKG_VERSION");
        // A beta's release page goes when the next beta ships; the list stays.
        let notes = if version.contains('-') {
            "https://github.com/hyprlab/room/releases".to_owned()
        } else {
            format!("https://github.com/hyprlab/room/releases/tag/v{version}")
        };
        let server = self.host().map(|host| {
            let runs = self.data.as_ref().map(|d| d.version.clone()).filter(|v| !v.is_empty());
            match runs {
                Some(v) => format!("Signed in to {host}, which runs Room {v}."),
                None => format!("Signed in to {host}."),
            }
        });
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(mark(56.))
            .child(div().mt(px(8.)).text_size(px(18.)).font_weight(FontWeight::EXTRA_BOLD).child("Room for desktop"))
            .child(hint(p, format!("Version {version}")))
            .child(hint(p, "Self-hosted video meetings. Free software under the GNU AGPL-3.0. Built by Hyprlab."))
            .children(server.map(|s| div().mt(px(8.)).text_size(px(14.)).child(s)))
            .child(
                div().mt(px(14.)).flex().gap(px(8.)).child(
                    ghost(p, "about-notes", format!("What's new in {version}"))
                        .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&notes))),
                ),
            )
    }
}
