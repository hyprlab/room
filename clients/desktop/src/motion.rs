//! How things move, the same way everywhere: what arrives fades in and
//! settles into place, what leaves fades out, and a hovered surface eases to
//! its hover color instead of snapping to it. GPUI holds these still when
//! the desktop asks for reduced motion.

use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::{
    Animation, AnimationElement, AnimationExt, Div, ElementId, Hsla, SpringAnimation, SpringAnimationElement,
    SpringConfig, Stateful, div, px,
};

/// A menu, a tooltip-sized thing: quick, so it never feels in the way.
pub const QUICK: Duration = Duration::from_millis(150);
/// A panel, a dialog, a page: long enough to be seen.
pub const SMOOTH: Duration = Duration::from_millis(240);

/// Fast at first, gently at the end (a cubic ease-out).
pub fn ease_out(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

/// How far along a move begun at `since` and lasting `length` is, eased.
pub fn progress(since: Instant, length: Duration) -> f32 {
    ease_out(since.elapsed().as_secs_f32() / length.as_secs_f32())
}

/// An element arriving: it fades in while it slides `rise` pixels up into
/// place (down, when `rise` is negative). It plays once each time the
/// element appears under `id`.
pub fn arrive(el: Div, id: impl Into<ElementId>, rise: f32, length: Duration) -> AnimationElement<Div> {
    el.with_animation(id, Animation::new(length).with_easing(ease_out), move |el, t| {
        el.opacity(t).mt(px(rise * (1. - t))).mb(px(-rise * (1. - t)))
    })
}

/// A dialog's card arriving: it fades in and grows the last few pixels.
pub fn pop_in(el: Div, id: impl Into<ElementId>) -> AnimationElement<Div> {
    el.with_animation(id, Animation::new(SMOOTH).with_easing(ease_out), |el, t| el.opacity(t).mt(px(14. * (1. - t))))
}

/// A soft spring for hovering: settles in about a fifth of a second with no
/// bounce.
fn soft() -> SpringConfig {
    SpringConfig::new(420., 41., 1.)
}

/// A quick spring for something that slides into place: settles in about
/// a tenth of a second with no bounce.
fn brisk() -> SpringConfig {
    SpringConfig::new(1600., 80., 1.)
}

/// A surface that eases between `rest` and `lit` as `on` changes (hover,
/// open, chosen). `id` keeps its place between frames.
pub fn ease_bg(
    el: Stateful<Div>,
    id: impl Into<ElementId>,
    on: bool,
    rest: Hsla,
    lit: Hsla,
) -> SpringAnimationElement<Stateful<Div>> {
    el.with_spring(id, SpringAnimation::new(soft()).to(on), move |el, phase| {
        el.bg(phase.interpolate_clamped(rest, lit))
    })
}

/// `el` springing briskly to `at` (a segmented control's choice); `place`
/// sets it where the spring has reached.
pub fn spring_to(
    el: Div,
    id: impl Into<ElementId>,
    at: f32,
    place: impl FnOnce(Div, f32) -> Div + 'static,
) -> SpringAnimationElement<Div> {
    el.with_spring(id, SpringAnimation::new(brisk()).to(at), place)
}

/// Something that is leaving: kept a moment so it can fade out.
pub struct Leaving<T> {
    pub what: T,
    pub since: Instant,
}

impl<T> Leaving<T> {
    pub fn new(what: T) -> Self {
        Leaving { what, since: Instant::now() }
    }

    /// How much of it still shows, 1 down to 0.
    pub fn left(&self, length: Duration) -> f32 {
        1. - progress(self.since, length)
    }

    pub fn gone(&self, length: Duration) -> bool {
        self.since.elapsed() >= length
    }
}

/// A cover over something leaving, so a click meant for what is under it
/// can't reach a menu that is only fading out.
pub fn inert() -> Div {
    div().absolute().inset_0().occlude()
}
