//! What moves in the meeting window: the side panel slides in and out, a
//! menu fades as it closes, and notices come and go as GNOME's toasts,
//! round pills at the foot of the stage. The window's tick (mod.rs) redraws
//! while any of it is moving.

use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, FontWeight, div, px};

use super::{MeetingView, Panel, Pop};
use crate::motion::{Leaving, SMOOTH, ease_out, progress};
use crate::palette::Palette;
use crate::popover::{LEAVE, bounds_of};

/// How long a notice shows, and how long it takes to come and to go.
pub const TOAST_LIFE: Duration = Duration::from_millis(5000);
const TOAST_IN: f32 = 0.28;
const TOAST_OUT: f32 = 0.35;

impl MeetingView {
    /// Opens `pop` beside the control drawn under `key`; closes it when it
    /// is the one open.
    pub fn open_pop(&mut self, pop: Pop, key: &str, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        if self.pop.as_ref().is_some_and(|(open, _)| *open == pop) {
            return self.close_pop(cx);
        }
        self.pop_leaving = None;
        self.pop = Some((pop, bounds_of(key, window, cx)));
        cx.notify();
    }

    pub fn close_pop(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = self.pop.take() {
            self.pop_leaving = Some(Leaving::new(open));
        }
        cx.notify();
    }

    /// Shows `panel` (or none), sliding it in or out; one panel replaces
    /// another in place.
    pub fn set_panel(&mut self, panel: Option<Panel>, cx: &mut Context<Self>) {
        match (self.panel, panel) {
            (None, Some(_)) => {
                self.panel_since = Instant::now();
                self.panel_leaving = None;
            }
            (Some(old), None) => self.panel_leaving = Some(Leaving::new(old)),
            _ => {}
        }
        self.panel = panel;
        if panel == Some(Panel::Chat) {
            self.unread = 0;
        }
        cx.notify();
    }

    /// The panel showing, or the one sliding out.
    pub fn panel_shown(&self) -> Option<Panel> {
        self.panel.or(self.panel_leaving.as_ref().map(|l| l.what))
    }

    /// How much of the panel's width shows, 0 to 1.
    pub fn panel_share(&self) -> f32 {
        match (&self.panel, &self.panel_leaving) {
            (Some(_), _) => progress(self.panel_since, SMOOTH),
            (None, Some(leaving)) => leaving.left(SMOOTH),
            _ => 0.,
        }
    }

    /// True while something is moving, so the tick redraws; what has
    /// finished leaving goes.
    pub fn in_motion(&mut self) -> bool {
        if self.pop_leaving.as_ref().is_some_and(|l| l.gone(LEAVE)) {
            self.pop_leaving = None;
        }
        if self.panel_leaving.as_ref().is_some_and(|l| l.gone(SMOOTH)) {
            self.panel_leaving = None;
        }
        let sliding = self.panel.is_some() && self.panel_since.elapsed() < SMOOTH;
        let toasting = self.notices.iter().any(|(_, at)| {
            let t = at.elapsed().as_secs_f32();
            t < TOAST_IN || t > TOAST_LIFE.as_secs_f32() - TOAST_OUT
        });
        self.pop_leaving.is_some() || self.panel_leaving.is_some() || sliding || toasting
    }

    /// The notices, newest lowest, as GNOME's toasts: dark round pills that
    /// rise in at the foot of the stage and fade away.
    pub fn toasts(&self, p: &Palette) -> Option<Div> {
        let life = TOAST_LIFE.as_secs_f32();
        let pills = self.notices.iter().filter(|(_, at)| at.elapsed().as_secs_f32() < life).map(|(text, at)| {
            let t = at.elapsed().as_secs_f32();
            let shown = ease_out(t / TOAST_IN).min(((life - t) / TOAST_OUT).clamp(0., 1.));
            div()
                .mt(px(8. * (1. - shown)))
                .opacity(shown)
                .min_h(px(40.))
                .max_w(px(560.))
                .px(px(20.))
                .py(px(10.))
                .rounded_full()
                .bg(gpui_kit::rgb(0x3C3C40))
                .shadow_lg()
                .flex()
                .items_center()
                .text_color(p.ink)
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .child(crate::assets::emoji_fallback(div()).child(text.clone()))
        });
        let pills: Vec<Div> = pills.collect();
        (!pills.is_empty()).then(|| {
            div()
                .absolute()
                .bottom(px(18.))
                .left_0()
                .right_0()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.))
                .children(pills)
        })
    }
}
