//! Keyboard shortcuts, as the web app's section (shortcuts.html). About is
//! in about.rs.

use gpui_kit::prelude::*;
use gpui_kit::{Div, FontWeight, div, px};

use super::SettingsPage;
use crate::palette::Palette;
use crate::ui::hint;

/// The shortcuts, as the web app lists them (shortcuts.html).
const SHORTCUTS: [(&str, &str); 12] = [
    ("Alt A", "Mute or unmute"),
    ("Space", "Hold to talk while muted"),
    ("Alt V", "Start or stop video"),
    ("Alt S", "Share the screen"),
    ("Alt H", "Chat"),
    ("Alt U", "Participants"),
    ("Alt Y", "Raise or lower your hand"),
    ("Alt R", "Start or stop recording"),
    ("Alt W", "Whiteboard"),
    ("Alt C", "Captions"),
    ("Alt F", "Full screen"),
    ("Alt Q", "Leave the meeting"),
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
        // Keys left, what they do right, a line between, as the web's.
        let rows = SHORTCUTS.iter().enumerate().map(|(i, (keys, what))| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .py(px(9.))
                .when(i > 0, |d| d.border_t_1().border_color(p.line))
                .child(div().flex().gap(px(4.)).children(keys.split(' ').map(key)))
                .child(div().text_size(px(14.5)).text_color(p.muted).child(*what))
        });
        div()
            .flex()
            .flex_col()
            .child(hint(p, "In a meeting, on a computer. On a Mac, Option stands in for Alt.").mb(px(10.)))
            .children(rows)
    }
}
