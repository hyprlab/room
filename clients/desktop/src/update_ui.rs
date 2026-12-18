//! Where the app says there's a newer Room (updates.rs): a round button, as
//! T3 Code has one, at the sidebar's foot beside Settings (and on the first
//! screen, beside the version), there only while an update is found; and
//! Settings > About, with a button to look now and where updates stand beside
//! it.

use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Stateful, div, px};

use crate::palette::Palette;
use crate::ui::{clickable, ghost, icon, tip};
use crate::updates::{self, Step};

/// What the button says, under the pointer, and its glyph.
fn describe(step: &Step, version: &str) -> (String, &'static str) {
    match step {
        Step::Getting(done) => (format!("Downloading Room {version}: {done}%"), "loading"),
        Step::Ready => (format!("Restart to update to Room {version}"), "update"),
        Step::Installing => (format!("Updating to Room {version}"), "loading"),
        Step::Failed(_) => ("The update didn't finish: see Settings > About".to_owned(), "about"),
        _ => (format!("Update to Room {version}"), "update"),
    }
}

/// The update button, while a newer Room is found: a click restarts into
/// it, fetching it first if it isn't here yet.
pub fn button(p: &Palette, id: &'static str, cx: &App) -> Option<Stateful<Div>> {
    let u = updates::state(cx);
    let version = u.found.as_ref()?.version.clone();
    let (text, glyph) = describe(&u.step, &version);
    let ready = u.step == Step::Ready;
    let el = clickable(div().id(id), p.line_strong)
        .size(px(34.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(p.raised)
        .when(ready, |d| d.border_1().border_color(p.accent))
        .child(icon(glyph, 19., p.ink))
        .on_click(|_, _, cx| updates::install(cx));
    Some(tip(el, text))
}

/// About's part on updates: where they stand, and what to do.
pub fn about(p: &Palette, cx: &App) -> Div {
    let u = updates::state(cx);
    let version = u.found.as_ref().map(|f| f.version.clone());
    let (line, action) = status(&u.step, version.as_deref());
    let line = if updates::can_install() || version.is_none() {
        line
    } else {
        format!("{line} This copy of Room doesn't update itself: the button opens room.hyprlab.co.")
    };
    let act = action.map(|label| {
        ghost(p, "about-update", label).on_click(move |_, _, cx| {
            if version.is_some() {
                updates::install(cx);
            } else {
                updates::check(cx);
            }
        })
    });
    // As the kit's About: the button, and where updates stand beside it, so
    // the button never moves.
    div()
        .mt(px(14.))
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.))
        .children(act)
        .child(div().ml(px(4.)).text_size(px(14.)).text_color(p.muted).child(line))
}

/// A line saying where updates stand, and the button's label if there is one.
fn status(step: &Step, found: Option<&str>) -> (String, Option<&'static str>) {
    match (step, found) {
        (Step::Checking, _) => ("Looking for a newer Room…".into(), None),
        (Step::Getting(done), Some(v)) => (format!("Downloading Room {v}: {done}%."), None),
        (Step::Ready, Some(v)) => (format!("Room {v} is ready."), Some("Restart to update")),
        (Step::Installing, Some(v)) => (format!("Updating to Room {v}…"), None),
        (Step::Failed(why), Some(_)) => (why.clone(), Some("Try again")),
        (_, Some(v)) => (format!("Room {v} is available."), Some("Update")),
        (Step::UpToDate, None) => ("Room is up to date.".into(), Some("Check for updates")),
        (Step::CheckFailed(why), None) => (why.clone(), Some("Check again")),
        _ => ("Room looks for updates on its own every few hours.".into(), Some("Check for updates")),
    }
}

#[cfg(test)]
mod tests {
    use super::{Step, status};

    #[test]
    fn about_says_where_updates_stand() {
        assert_eq!(status(&Step::UpToDate, None).0, "Room is up to date.");
        assert_eq!(
            status(&Step::Idle, Some("1.0.0-beta.2")),
            ("Room 1.0.0-beta.2 is available.".into(), Some("Update"))
        );
        assert_eq!(status(&Step::Getting(40), Some("1.0.0-beta.2")).0, "Downloading Room 1.0.0-beta.2: 40%.");
        assert_eq!(status(&Step::Ready, Some("1.0.0-beta.2")).1, Some("Restart to update"));
    }
}
