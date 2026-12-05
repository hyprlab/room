//! Appearance, Keyboard shortcuts and About, as the web app's sections
//! (appearance.html, shortcuts.html, about.html). About's changelog is this
//! app's own CHANGELOG.md, built in.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, SharedString, div, px};
use serde_json::json;

use super::SettingsDialog;
use crate::palette::{Palette, set_preference};
use crate::store::{prefs, update};
use crate::ui::{hint, label, logo, setting_label};

const CHANGELOG: &str = include_str!("../../../../CHANGELOG.md");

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

/// A release in the changelog: its heading, and its groups of lines.
struct Release {
    heading: String,
    groups: Vec<(String, Vec<String>)>,
}

fn releases(text: &str, most: usize) -> Vec<Release> {
    let mut out: Vec<Release> = Vec::new();
    for line in text.lines() {
        if let Some(head) = line.strip_prefix("## ") {
            if out.len() == most {
                break;
            }
            let head = head.replace(['[', ']'], "");
            out.push(Release {
                heading: if head == "Unreleased" { "Coming next".into() } else { head },
                groups: Vec::new(),
            });
        } else if let (Some(group), Some(release)) = (line.strip_prefix("### "), out.last_mut()) {
            release.groups.push((group.to_owned(), Vec::new()));
        } else if let (Some(item), Some(release)) = (line.strip_prefix("- "), out.last_mut())
            && let Some((_, items)) = release.groups.last_mut()
        {
            items.push(item.to_owned());
        }
    }
    out
}

impl SettingsDialog {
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

    pub fn about_pane(&self, p: &Palette) -> Div {
        let hero = div()
            .p(px(24.))
            .rounded(px(14.))
            .bg(gpui_kit::linear_gradient(
                135.,
                gpui_kit::linear_color_stop(p.accent.opacity(0.16), 0.),
                gpui_kit::linear_color_stop(p.field, 1.),
            ))
            .border_1()
            .border_color(p.line)
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(logo(30., p))
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(concat!("Version ", env!("CARGO_PKG_VERSION"))),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(p.muted)
                    .child("Video meetings on your own server, for up to 50 people."),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(p.faint)
                    .child("Built by Hyprlab. Free software under the GNU AGPL-3.0."),
            );
        let list = releases(CHANGELOG, 8).into_iter().map(|r| {
            div()
                .py(px(12.))
                .border_b_1()
                .border_color(p.line)
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(div().text_size(px(15.)).font_weight(FontWeight::BOLD).child(r.heading))
                .children(r.groups.into_iter().map(|(group, items)| {
                    div().flex().flex_col().gap(px(4.)).child(label(p, group)).children(
                        items
                            .into_iter()
                            .map(|i| div().text_size(px(13.5)).text_color(p.muted).child(format!("•  {i}"))),
                    )
                }))
        });
        div().flex().flex_col().child(hero).child(setting_label(p, "Changelog")).children(list)
    }
}

#[cfg(test)]
mod tests {
    use super::releases;

    #[test]
    fn reads_the_changelog() {
        let text = "# Changelog\n\n## Unreleased\n\n### Added\n- One\n\n## [1.0.0] — 2026-01-01\n\n### Fixed\n- Two\n- Three\n";
        let list = releases(text, 5);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].heading, "Coming next");
        assert_eq!(list[1].heading, "1.0.0 — 2026-01-01");
        assert_eq!(list[1].groups[0].1, vec!["Two".to_owned(), "Three".to_owned()]);
    }
}
