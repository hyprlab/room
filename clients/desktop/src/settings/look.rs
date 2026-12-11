//! Keyboard shortcuts, as the web app's section (shortcuts.html), and
//! About, as Flaq's: the app's mark, its version and license, the server it
//! is signed in to, and what is new.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, FontWeight, div, px};

use super::SettingsPage;
use crate::palette::Palette;
use crate::ui::{ghost, hint, mark};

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
            .child(hint(p, "Free software under the GNU AGPL-3.0. Built by Hyprlab."))
            .children(server.map(|s| div().mt(px(8.)).text_size(px(14.)).child(s)))
            .child(crate::update_ui::about(p, cx))
            .child(
                div().mt(px(14.)).flex().gap(px(8.)).child(
                    ghost(p, "about-notes", format!("What's new in {version}"))
                        .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&notes))),
                ),
            )
    }
}
