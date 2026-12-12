//! About, as the web app's section (about.html) with the app's own
//! updates: the logo, version and tagline, who built it, its license, what
//! the app is built with, the server it is signed in to, updates, links to
//! the releases, source and issues, and the changelog (CHANGELOG.md, built
//! in).

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, SharedString, div, img, px};

use super::SettingsPage;
use crate::palette::Palette;
use crate::ui::{card, chip, ghost, hint, icon, label, logo};

const SOURCE: &str = "https://github.com/hyprlab/room";
const RELEASES: &str = "https://github.com/hyprlab/room/releases";
const ISSUES: &str = "https://github.com/hyprlab/room/issues";
const LICENSE: &str = "https://www.gnu.org/licenses/agpl-3.0.html";

/// What the desktop app is built with: (name, icon, link).
const STACK: [(&str, &str, &str); 6] = [
    ("Rust", "tech-rust", "https://www.rust-lang.org/"),
    ("GPUI", "tech-zedindustries", "https://www.gpui.rs/"),
    ("WebRTC", "tech-webrtc", "https://webrtc.org/"),
    ("FFmpeg", "tech-ffmpeg", "https://ffmpeg.org/"),
    ("MediaPipe", "tech-mediapipe", "https://ai.google.dev/edge/mediapipe"),
    ("Flatpak", "tech-flatpak", "https://flatpak.org/"),
];

/// A release in the changelog: its version, date, and sections of items.
struct Release {
    version: String,
    date: String,
    sections: Vec<(String, Vec<String>)>,
}

/// "## [1.0.0-beta.3] — 2026-12-11" and what follows, as about_docs.py
/// reads CHANGELOG.md; Unreleased is left out.
fn releases(text: &str) -> Vec<Release> {
    let mut out: Vec<Release> = Vec::new();
    for line in text.lines() {
        if let Some(head) = line.strip_prefix("## ") {
            let version = head.trim_start_matches('[').split(']').next().unwrap_or("").trim().to_owned();
            if !version.starts_with(|c: char| c.is_ascii_digit()) {
                out.push(Release { version: String::new(), date: String::new(), sections: Vec::new() });
                continue;
            }
            let date = head
                .split_whitespace()
                .find_map(|w| chrono::NaiveDate::parse_from_str(w, "%Y-%m-%d").ok())
                .map(|d| d.format("%b %-d, %Y").to_string())
                .unwrap_or_default();
            out.push(Release { version, date, sections: Vec::new() });
        } else if let Some(section) = line.strip_prefix("### ")
            && let Some(r) = out.last_mut()
        {
            r.sections.push((section.trim().to_owned(), Vec::new()));
        } else if let Some(item) = line.strip_prefix("- ")
            && let Some((_, items)) = out.last_mut().and_then(|r| r.sections.last_mut())
        {
            items.push(item.replace('`', ""));
        }
    }
    out.retain(|r| !r.version.is_empty());
    out
}

fn link(p: &Palette, id: &'static str, text: &'static str, url: &'static str) -> gpui_kit::Stateful<Div> {
    div()
        .id(id)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.ink)
        .border_b_1()
        .border_color(p.accent)
        .cursor_pointer()
        .on_click(move |_, _, cx| cx.open_url(url))
        .child(text)
}

impl SettingsPage {
    fn about_hero(&self, p: &Palette) -> Div {
        let version = env!("CARGO_PKG_VERSION");
        let brand = div()
            .w(px(220.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(logo(30., p))
            .child(
                div()
                    .mt(px(8.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.muted)
                    .child(format!("Version {version}")),
            )
            .child(div().text_size(px(13.)).text_color(p.muted).child("Self-hosted video meetings"))
            .child(
                div()
                    .mt(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(12.5))
                    .text_color(p.muted)
                    .child("Built by")
                    .child(img("img/icon_hyprlab.png").size(px(16.)))
                    .child(link(p, "about-hyprlab", "Hyprlab", "https://hyprlab.co")),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(4.))
                    .text_size(px(12.5))
                    .text_color(p.muted)
                    .child("Free software under the")
                    .child(link(p, "about-license", "GNU AGPL-3.0", LICENSE)),
            );
        let tiles = STACK.iter().map(|(name, glyph, url)| {
            let url = *url;
            div()
                .id(ElementId::Name(SharedString::from(format!("tech-{name}"))))
                // Three to a row, as the web's grid.
                .w(gpui_kit::relative(0.31))
                .h(px(70.))
                .rounded(px(10.))
                .bg(p.field.opacity(0.7))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .hover(|s| s.bg(p.hover))
                .on_click(move |_, _, cx| cx.open_url(url))
                .child(icon(glyph, 24., p.ink))
                .child(div().text_size(px(11.5)).text_color(p.muted).child(*name))
        });
        let stack = div()
            .flex_1()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(label(p, "Built with"))
            .child(div().flex().flex_wrap().gap(px(8.)).children(tiles));
        card(p).bg(p.panel).p(px(20.)).flex().gap(px(22.)).child(brand).child(stack)
    }

    /// The web's row under Updates: the releases, the source and issues.
    fn about_links(&self, p: &Palette) -> Div {
        let button = |id: &'static str, text: String, url: &'static str| {
            ghost(p, id, text).on_click(move |_, _, cx| cx.open_url(url))
        };
        div()
            .mt(px(4.))
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .child(button("about-releases", format!("What's new in {}", env!("CARGO_PKG_VERSION")), RELEASES))
            .child(button("about-source", "Source code".into(), SOURCE))
            .child(button("about-issues", "Report an issue".into(), ISSUES))
    }

    fn changelog(&self, p: &Palette) -> Div {
        let list = releases(include_str!("../../../../CHANGELOG.md"));
        let cards = list.into_iter().enumerate().map(|(i, r)| {
            let mut c = card(p).p(px(14.)).flex().flex_col().gap(px(6.)).child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().text_size(px(15.)).font_weight(FontWeight::BOLD).child(r.version))
                    .when(i == 0, |d| d.child(chip(p, "latest"))),
            );
            if !r.date.is_empty() {
                c = c.child(div().text_size(px(12.5)).text_color(p.faint).child(r.date));
            }
            for (section, items) in r.sections {
                c = c.child(label(p, section).mt(px(6.))).children(items.into_iter().map(|item| {
                    div()
                        .flex()
                        .gap(px(8.))
                        .text_size(px(13.5))
                        .text_color(p.muted)
                        .child("◦")
                        .child(div().flex_1().min_w_0().child(item))
                }));
            }
            c
        });
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(div().text_size(px(15.)).font_weight(FontWeight::BOLD).child("Changelog"))
            .children(cards)
    }

    pub fn about_pane(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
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
            .gap(px(16.))
            .child(self.about_hero(p))
            .children(server.map(|s| hint(p, s)))
            .child(crate::update_ui::about(p, cx))
            .child(self.about_links(p))
            .child(self.changelog(p))
    }
}

#[cfg(test)]
mod tests {
    use super::releases;

    #[test]
    fn reads_the_releases_not_unreleased() {
        let text =
            "# Changelog\n\n## Unreleased\n\n### Added\n- soon\n\n## [1.0.0] — 2026-12-20\n\n### Fixed\n- a `thing`\n";
        let list = releases(text);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].version, "1.0.0");
        assert_eq!(list[0].date, "Dec 20, 2026");
        assert_eq!(list[0].sections[0], ("Fixed".to_owned(), vec!["a thing".to_owned()]));
    }
}
