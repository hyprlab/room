//! Settings turning in over the portal and back. The window's structure
//! stays where it is (the sidebar's panel, the main area, the window's
//! buttons, the account at the sidebar's foot) and only what is in them
//! moves, each part in its own: opening Settings, its rail and its pane
//! slide in from the left, pushing the portal's sidebar and page out to the
//! right; closing it, the reverse. Both views are drawn for the length of it
//! (app.rs), Settings over the portal.

use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Global, Pixels, Window, div, px};

use crate::motion::progress;
use crate::portal::SIDEBAR_W;

const LENGTH: Duration = Duration::from_millis(340);

/// A turn under way: toward Settings or back from it.
#[derive(Clone, Copy)]
struct Turn {
    opening: bool,
    since: Instant,
}

impl Global for Turn {}

/// Begins a turn, unless the desktop asks for reduced motion.
pub fn start(opening: bool, cx: &mut App) {
    if !cx.reduce_motion() {
        cx.set_global(Turn { opening, since: Instant::now() });
    }
}

/// Whether a turn is under way: both views are drawn while it is.
pub fn turning(cx: &App) -> bool {
    cx.try_global::<Turn>().is_some()
}

/// Which way a turn under way goes: toward Settings, or back.
pub fn opening(cx: &App) -> Option<bool> {
    cx.try_global::<Turn>().map(|t| t.opening)
}

/// Ends a turn that has run its length, saying which way it went; while
/// one runs, asks for the next frame.
pub fn finish(window: &Window, cx: &mut App) -> Option<bool> {
    let turn = *cx.try_global::<Turn>()?;
    if turn.since.elapsed() < LENGTH {
        window.request_animation_frame();
        return None;
    }
    cx.remove_global::<Turn>();
    Some(turn.opening)
}

/// How far a view's contents sit from their place, as a share of their
/// part's width: Settings' to the left (below 0), the portal's to the right.
fn shift(settings: bool, cx: &App) -> f32 {
    let Some(turn) = cx.try_global::<Turn>() else { return 0. };
    let t = progress(turn.since, LENGTH);
    let shown = if turn.opening { t } else { 1. - t };
    if settings { shown - 1. } else { shown }
}

/// The widths of the sidebar and of the main area beside it.
fn widths(window: &Window) -> (Pixels, Pixels) {
    let whole = crate::chrome::content_bounds(window).size.width;
    (px(SIDEBAR_W), (whole - px(SIDEBAR_W)).max(px(0.)))
}

/// What is in the sidebar, or the rail, moved for the turn.
pub fn side<E: Styled>(el: E, settings: bool, window: &Window, cx: &App) -> E {
    moved(el, shift(settings, cx), widths(window).0)
}

/// What is in the main area moved for the turn: its page, and what its bar
/// holds besides the window's buttons.
pub fn main<E: Styled>(el: E, settings: bool, window: &Window, cx: &App) -> E {
    moved(el, shift(settings, cx), widths(window).1)
}

fn moved<E: Styled>(el: E, shift: f32, width: Pixels) -> E {
    if shift == 0. {
        return el;
    }
    el.relative().left(width * shift).opacity(1. - shift.abs() * 0.8)
}

/// A bar's contents in a part of their own, so they slide under the window's
/// buttons instead of over them; `sidebar` for the rail's bar.
pub fn bar_part(content: Div, settings: bool, sidebar: bool, window: &Window, cx: &App) -> Div {
    let (side_w, main_w) = widths(window);
    let content =
        moved(content.size_full().flex().items_center(), shift(settings, cx), if sidebar { side_w } else { main_w });
    div().flex_1().min_w_0().h_full().overflow_hidden().child(content)
}
