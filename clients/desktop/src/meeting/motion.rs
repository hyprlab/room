//! What moves in the meeting window: the side panel slides in and out, a
//! menu fades as it closes, and notices come and go as GNOME's toasts,
//! round pills at the top of the stage. The window's tick (mod.rs) redraws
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
        if let Some(tab) = panel {
            self.side_tab = tab;
            if tab.tabbed() {
                self.last_tab = tab;
            }
        }
        if panel == Some(Panel::Chat) {
            self.unread.remove(&self.talking_to.clone());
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
        let toasting = self.notices.iter().map(|n| n.at).any(|at| {
            let t = at.elapsed().as_secs_f32();
            t < TOAST_IN || t > TOAST_LIFE.as_secs_f32() - TOAST_OUT
        });
        self.pop_leaving.is_some() || self.panel_leaving.is_some() || sliding || toasting
    }

    /// The notices, newest lowest, as GNOME's toasts: dark round pills that
    /// drop in at the top of the stage and fade away.
    pub fn toasts(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        let life = TOAST_LIFE.as_secs_f32();
        let live = self.notices.iter().enumerate().filter(|(_, n)| n.at.elapsed().as_secs_f32() < life);
        let pills: Vec<Div> = live
            .map(|(i, n)| {
                let t = n.at.elapsed().as_secs_f32();
                let shown = ease_out(t / TOAST_IN).min(((life - t) / TOAST_OUT).clamp(0., 1.));
                let action = n.action.clone().map(|(label, then)| {
                    div()
                        .id(("toast-action", i))
                        .ml(px(12.))
                        .text_color(p.accent)
                        .text_size(px(13.))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, window, cx| this.notice_then(then.clone(), window, cx)))
                        .child(label.to_uppercase())
                });
                crate::ui::toast(p, n.text.clone()).children(action).mt(px(-8. * (1. - shown))).opacity(shown)
            })
            .collect();
        (!pills.is_empty()).then(|| {
            div()
                .absolute()
                .top(px(18.))
                .left_0()
                .right_0()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.))
                .children(pills)
        })
    }

    /// A notice's button was pressed: do what it offered, and let it go.
    fn notice_then(&mut self, then: Then, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        self.notices.retain(|n| n.action.as_ref().map(|a| &a.1) != Some(&then));
        match then {
            Then::Admit(identity) => self.admit(&identity, cx),
            Then::People => self.show_panel(super::Panel::People, cx),
            Then::Chat(key) => self.start_private(&key, "", window, cx),
        }
        cx.notify();
    }
}

/// A notice: its words, when it came, and the button it may carry.
pub struct Notice {
    pub text: String,
    pub at: Instant,
    pub action: Option<(&'static str, Then)>,
}

/// What a notice's button does.
#[derive(Clone, PartialEq)]
pub enum Then {
    /// Let someone in from the waiting room.
    Admit(String),
    /// Show Participants.
    People,
    /// Show the chat, in this conversation.
    Chat(String),
}

/// A banner across the top of the stage, as the web app's (m-ui.js
/// banner): a line of text and its buttons, for a while or until answered.
#[derive(Clone)]
pub struct Banner {
    pub text: String,
    pub actions: Vec<(&'static str, bool, BannerDo)>,
    pub since: Instant,
    /// How long it stays; None until a button is pressed.
    pub lasts: Option<Duration>,
}

/// What a banner's button does.
#[derive(Clone, PartialEq)]
pub enum BannerDo {
    /// Only put the banner away.
    Close,
    /// Go to a breakout room, or back to the main one.
    Room(Option<i64>),
    /// Show a panel.
    Panel(super::Panel),
    /// Leave the closing breakout room at once.
    ReturnNow,
}

impl MeetingView {
    pub fn banner(&mut self, text: String, actions: Vec<(&'static str, bool, BannerDo)>, lasts: Option<Duration>) {
        self.banner = Some(Banner { text, actions, since: Instant::now(), lasts });
    }

    /// The banner, while it lasts.
    pub fn banner_view(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        let b = self.banner.as_ref().filter(|b| b.lasts.is_none_or(|l| b.since.elapsed() < l))?;
        let buttons = b.actions.iter().enumerate().map(|(i, (label, primary, then))| {
            let then = then.clone();
            let el = if *primary {
                crate::ui::primary(p, ("banner-do", i), *label, false).h(px(28.)).px(px(10.)).text_size(px(12.5))
            } else {
                crate::ui::ghost(p, ("banner-do", i), *label)
            };
            el.on_click(cx.listener(move |this, _, window, cx| {
                this.banner = None;
                this.banner_then(then.clone(), window, cx);
                cx.notify();
            }))
        });
        Some(
            div().absolute().top(px(10.)).left_0().right_0().flex().justify_center().child(
                div()
                    .max_w(px(720.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(14.))
                    .py(px(10.))
                    .rounded(px(12.))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.line)
                    .shadow_lg()
                    .text_size(px(14.))
                    .child(div().min_w_0().child(b.text.clone()))
                    .children(buttons),
            ),
        )
    }

    fn banner_then(&mut self, then: BannerDo, _window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        self.room_banner_then(&then, cx);
    }
}
