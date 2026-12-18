//! About, as the web app's section (about.html, the Hyprlab UI kit's About):
//! the wordmark, the version, the license and who built it, the server it is
//! signed in to, the app's own updates, and links to what's new, the source
//! and issues.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, FontWeight, div, px};

use super::SettingsPage;
use crate::palette::Palette;
use crate::ui::{ghost, hint, logo};

const SOURCE: &str = "https://github.com/hyprlab/room";
const RELEASES: &str = "https://github.com/hyprlab/room/releases";
const ISSUES: &str = "https://github.com/hyprlab/room/issues";
const LICENSE: &str = "https://www.gnu.org/licenses/agpl-3.0.html";

/// A link in a line of text, as the kit's `.link`: the ink, underlined in the
/// accent.
fn link(p: &Palette, id: &'static str, text: &'static str, url: &'static str) -> gpui_kit::Stateful<Div> {
    div()
        .id(id)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.ink)
        .border_b_2()
        .border_color(p.accent)
        .cursor_pointer()
        .on_click(move |_, _, cx| cx.open_url(url))
        .child(text)
}

impl SettingsPage {
    /// "Free software under the GNU AGPL-3.0. Built by Hyprlab."
    fn about_credit(&self, p: &Palette) -> Div {
        // A link and the period after it, with no gap between them.
        let then_period = |el: gpui_kit::Stateful<Div>| div().flex().child(el).child(".");
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .text_size(px(13.))
            .text_color(p.faint)
            .child("Free software under the")
            .child(then_period(link(p, "about-license", "GNU AGPL-3.0", LICENSE)))
            .child("Built by")
            .child(then_period(link(p, "about-hyprlab", "Hyprlab", "https://hyprlab.co")))
    }

    /// The web's links row: the releases, the source and issues.
    fn about_links(&self, p: &Palette) -> Div {
        let button = |id: &'static str, text: String, url: &'static str| {
            ghost(p, id, text).on_click(move |_, _, cx| cx.open_url(url))
        };
        div()
            .mt(px(14.))
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .child(button("about-releases", format!("What's new in {}", env!("CARGO_PKG_VERSION")), RELEASES))
            .child(button("about-source", "Source code".into(), SOURCE))
            .child(button("about-issues", "Report an issue".into(), ISSUES))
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
            .gap(px(6.))
            .child(div().mb(px(4.)).child(logo(32., p)))
            .child(hint(p, format!("Version {}", env!("CARGO_PKG_VERSION"))))
            .child(self.about_credit(p))
            .children(server.map(|s| hint(p, s)))
            .child(crate::update_ui::about(p, cx))
            .child(self.about_links(p))
    }
}
