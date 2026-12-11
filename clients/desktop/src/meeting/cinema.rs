//! A theater's full screen, as Viibestream's viewer has it: the window
//! fills the screen and the film fills the window, with nothing else drawn
//! around it. The chat floats over the film on the right, on a shade that
//! darkens toward the edge, as solid as chosen. Pinned, it stays; unpinned,
//! it slides away and comes back while the pointer is at the right edge or
//! on it, or for a few seconds when a private message arrives. It can sit
//! beside the film instead, always out on solid black, the film shrinking
//! to make room. The film's controls float
//! in a pill at the foot, out of the way until the pointer nears the
//! bottom, or pinned there. Small handles show where to point, and fade while the pointer
//! rests. Escape, or the pill's last button, leaves full screen.

use std::time::{Duration, Instant};

use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::prelude::*;
use gpui_kit::{
    Background, Context, Div, Entity, FontWeight, MouseMoveEvent, Stateful, Subscription, Window, div,
    linear_color_stop, linear_gradient, px,
};

use super::film_bar::{BAR_H, button};
use super::panels::PANEL_W;
use super::{MeetingView, Pop};
use crate::motion::spring_to;
use crate::palette::Palette;
use crate::popover::anchor;
use crate::store::{prefs, update};
use crate::ui::{count, icon_button, menu_choice, menu_heading, menu_panel, menu_separator, tip};

/// The strip at the right edge that brings an unpinned chat out.
const EDGE: f32 = 24.;
/// How near the bottom the pointer brings the controls up.
const FOOT: f32 = 96.;
pub const INSET: f32 = 16.;
const PEEK: Duration = Duration::from_secs(5);
const IDLE: Duration = Duration::from_millis(2500);

pub struct Cinema {
    /// The theater is in full screen.
    pub on: bool,
    /// The chat stays out; unpinned, it comes when pointed at.
    pub pinned: bool,
    /// The chat sits beside the film rather than over it.
    beside: bool,
    /// The controls stay up.
    controls_pinned: bool,
    /// Where the pointer is in the window, and when it last moved.
    pointer: (f32, f32),
    moved: Instant,
    /// The window's size, as last drawn.
    size: (f32, f32),
    /// The pointer brought the unpinned chat out and is still on it.
    pointed: bool,
    /// When a private message last brought the chat out for a moment.
    peeked: Option<Instant>,
}

impl Default for Cinema {
    fn default() -> Self {
        Cinema {
            on: false,
            pinned: true,
            beside: false,
            controls_pinned: false,
            pointer: (0., 0.),
            moved: Instant::now(),
            size: (0., 0.),
            pointed: false,
            peeked: None,
        }
    }
}

impl Cinema {
    pub fn chat_out(&self) -> bool {
        self.beside || self.pinned || self.pointed || self.peeked.is_some_and(|at| at.elapsed() < PEEK)
    }

    /// A private message came: an unpinned chat comes out for a moment.
    pub fn peek(&mut self) {
        if self.on && !self.pinned && !self.beside {
            self.peeked = Some(Instant::now());
        }
    }

    fn controls_out(&self) -> bool {
        self.controls_pinned || self.pointer.1 > self.size.1 - FOOT
    }

    fn idle(&self) -> bool {
        self.moved.elapsed() > IDLE
    }

    /// The pointer moved to `x`, `y`: true when what shows changes.
    fn point(&mut self, x: f32, y: f32) -> bool {
        let before = (self.controls_out(), self.pointed, self.idle());
        self.pointer = (x, y);
        self.moved = Instant::now();
        let reach = if self.pointed || self.chat_out() { PANEL_W } else { EDGE };
        self.pointed = !self.pinned && !self.beside && x > self.size.0 - reach;
        before != (self.controls_out(), self.pointed, self.idle())
    }
}

/// The slider for how solid the chat's background is, from what this
/// computer keeps, and what keeps its every change.
pub fn shade_slider(cx: &mut Context<MeetingView>) -> (Entity<SliderState>, Subscription) {
    let kept = prefs(cx).theater_chat_shade.clamp(0.1, 1.);
    let slider = cx.new(|_| SliderState::new().min(0.1).max(1.).step(0.05).default_value(kept));
    let sub = cx.subscribe(&slider, |_: &mut MeetingView, _, event: &SliderEvent, cx| {
        let SliderEvent::Change(value) = event else { return };
        let shade = value.start();
        update(cx, |s| s.prefs.theater_chat_shade = shade);
        cx.notify();
    });
    (slider, sub)
}

impl MeetingView {
    /// In or out of full screen, as the window is: each time in starts
    /// with the chat pinned.
    pub fn sync_cinema(&mut self, window: &Window) {
        let on = self.is_theater() && window.is_fullscreen();
        if on && !self.cinema.on {
            self.cinema.pinned = true;
            self.cinema.moved = Instant::now();
        }
        self.cinema.on = on;
    }

    /// Pins the chat, or unpins it so it slides away.
    fn pin_chat(&mut self, pinned: bool, cx: &mut Context<Self>) {
        self.cinema.pinned = pinned;
        self.cinema.pointed = false;
        self.cinema.peeked = None;
        if pinned {
            self.unread.remove(&self.talking_to.clone());
        }
        cx.notify();
    }

    /// The pill at the foot: the film's controls, then the chat and the
    /// way out of full screen.
    fn cinema_bar(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let row = match self.sharer() {
            Some(sharer) => self.film_bar(p, sharer, cx),
            None => div().h(px(BAR_H)).px(px(6.)).flex().items_center().gap(px(6.)).child(
                div()
                    .flex_1()
                    .pl(px(10.))
                    .text_size(px(13.))
                    .text_color(p.muted)
                    .child("The show starts when the host plays something."),
            ),
        };
        let pinned = self.cinema.pinned;
        let unread = self.unread_count();
        let chat = (!self.cinema.beside).then(|| {
            let glyph = if pinned { "sidebar-collapse" } else { "sidebar-expand" };
            let chat = button(p, "cinema-chat", glyph)
                .relative()
                .children(
                    (!self.cinema.chat_out() && unread > 0)
                        .then(|| div().absolute().top(px(-4.)).right(px(-4.)).child(count(p, unread))),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.pin_chat(!pinned, cx)));
            tip(chat, if pinned { "Collapse chat" } else { "Keep chat open" })
        });
        let held = self.cinema.controls_pinned;
        let glyph = if held { "footbar-collapse" } else { "footbar-expand" };
        let pin = button(p, "cinema-pin-bar", glyph).on_click(cx.listener(move |_, _, _, cx| {
            update(cx, |s| s.prefs.theater_controls_pinned = !held);
            cx.notify();
        }));
        let pin = tip(pin, if held { "Let the controls hide" } else { "Keep the controls on screen" });
        let exit = button(p, "cinema-exit", "fullscreen-exit").on_click(|_, window, _| window.toggle_fullscreen());
        div()
            .rounded_full()
            .px(px(8.))
            .bg(gpui_kit::black().opacity(0.72))
            .border_1()
            .border_color(gpui_kit::white().opacity(0.12))
            .shadow_lg()
            .child(row.children(chat).child(pin).child(tip(exit, "Exit full screen (Esc)")))
    }

    /// Under the chat: over the film, a shade that darkens toward the edge,
    /// as solid as chosen; beside it, solid black.
    fn chat_backing(&self, cx: &mut Context<Self>) -> Background {
        if self.cinema.beside {
            return gpui_kit::black().into();
        }
        let shade = self.chat_shade.read(cx).value().start();
        linear_gradient(
            90.,
            linear_color_stop(gpui_kit::black().opacity(shade * 0.7), 0.),
            linear_color_stop(gpui_kit::black().opacity(shade), 1.),
        )
    }

    /// Where the chat sits in full screen, and how solid its background is.
    pub fn chat_look_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let beside = self.cinema.beside;
        let place = |id: &'static str, text: &'static str, on: bool| {
            menu_choice(p, id, text, on == beside).on_click(cx.listener(move |this, _, _, cx| {
                update(cx, |s| s.prefs.theater_chat_beside = on);
                this.cinema.pinned = true;
                this.close_pop(cx);
            }))
        };
        menu_panel(p, Pop::ChatLook.width())
            .child(menu_heading(p, "Chat in full screen"))
            .child(place("look-over", "Over the film", false))
            .child(place("look-beside", "Beside the film", true))
            .child(menu_separator(p))
            .child(
                div().when(beside, |d| d.opacity(0.45)).child(menu_heading(p, "Background")).child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .px(px(10.))
                        .pb(px(8.))
                        .text_size(px(12.5))
                        .text_color(p.muted)
                        .child("Clear")
                        .child(div().flex_1().child(Slider::new(&self.chat_shade).disabled(beside)))
                        .child("Solid"),
                ),
            )
    }

    /// The chat over the film or beside it: its head, with its settings and
    /// the button that slides it away, then the conversations, the messages
    /// and the message box.
    fn cinema_chat(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let look = icon_button(p, "cinema-chat-look", "settings", 15.)
            .rounded_full()
            .relative()
            .child(anchor("cinema-chat-look"))
            .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::ChatLook, "cinema-chat-look", window, cx)));
        // Pinned, it folds the chat away; out only while pointed at, it
        // keeps the chat open over the film.
        let pinned = self.cinema.pinned;
        let hide = (!self.cinema.beside).then(|| {
            let glyph = if pinned { "sidebar-collapse" } else { "sidebar-expand" };
            tip(
                icon_button(p, "cinema-hide-chat", glyph, 17.)
                    .rounded_full()
                    .on_click(cx.listener(move |this, _, _, cx| this.pin_chat(!pinned, cx))),
                if pinned { "Collapse chat" } else { "Keep chat open" },
            )
        });
        let head = div()
            .flex_none()
            .flex()
            .items_center()
            .px(px(16.))
            .pt(px(14.))
            .pb(px(4.))
            .gap(px(2.))
            .child(div().flex_1().text_size(px(15.)).font_weight(FontWeight::BOLD).child("Chat"))
            .child(tip(look, "Chat settings"))
            .children(hide);
        div()
            .w(px(PANEL_W))
            .h_full()
            .flex()
            .flex_col()
            .bg(self.chat_backing(cx))
            .text_color(p.ink)
            .child(head)
            .child(self.chat_body(p, window, cx))
    }

    /// Where to point: a handle at the foot for the controls, and at the
    /// right edge for an unpinned chat, both gone while the pointer rests.
    fn handles(&self, w: f32, h: f32) -> Vec<Div> {
        if self.cinema.idle() {
            return Vec::new();
        }
        let handle = || div().absolute().rounded_full().bg(gpui_kit::white().opacity(0.55)).shadow_md();
        let mut all = Vec::new();
        if !self.cinema.controls_out() {
            all.push(handle().w(px(48.)).h(px(4.)).bottom(px(8.)).left(px(w / 2. - 24.)));
        }
        if !self.cinema.chat_out() {
            all.push(handle().w(px(4.)).h(px(48.)).right(px(5.)).top(px(h / 2. - 24.)));
        }
        all
    }

    /// The theater in full screen, `w` by `h`.
    pub fn cinema_view(
        &mut self,
        p: &Palette,
        w: f32,
        h: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.cinema.size = (w, h);
        let kept = prefs(cx);
        self.cinema.beside = kept.theater_chat_beside;
        self.cinema.controls_pinned = kept.theater_controls_pinned;
        // Beside the film, the chat takes its width from the film's.
        let film_w = if self.cinema.beside { w - PANEL_W } else { w };
        let screen = self
            .with_menu(div(), Pop::Stage, cx)
            .absolute()
            .top_0()
            .left_0()
            .w(px(film_w))
            .h(px(h))
            .child(self.screen(p, film_w, h, cx));
        let chat_out = self.cinema.chat_out();
        let chat = spring_to(
            div().absolute().top_0().bottom_0().child(self.cinema_chat(p, window, cx)),
            "cinema-chat",
            if chat_out { 0. } else { 1. },
            |el, t| el.right(px(-(PANEL_W + 2.) * t)),
        );
        // A menu open from the pill keeps it up.
        let bar_out = self.cinema.controls_out() || self.pop.is_some();
        let right = INSET + if self.cinema.pinned || self.cinema.beside { PANEL_W } else { 0. };
        let bar = spring_to(
            div().absolute().left(px(INSET)).right(px(right)).child(self.cinema_bar(p, cx)),
            "cinema-bar",
            if bar_out { 0. } else { 1. },
            |el, t| el.bottom(px(INSET - (BAR_H + INSET + 24.) * t)),
        );
        div()
            .id("cinema")
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(gpui_kit::black())
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| {
                let origin = crate::chrome::content_bounds(window).origin;
                let (x, y) = (f32::from(ev.position.x - origin.x), f32::from(ev.position.y - origin.y));
                if this.cinema.point(x, y) {
                    cx.notify();
                }
            }))
            .child(screen)
            .children(self.theater.falling(film_w, h))
            .children(self.theater.pill_view())
            .children(self.handles(film_w, h))
            .child(bar)
            .child(chat)
            .children(self.toasts(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cinema(pinned: bool) -> Cinema {
        Cinema { on: true, pinned, size: (1920., 1080.), ..Cinema::default() }
    }

    #[test]
    fn the_controls_come_up_near_the_bottom() {
        let mut c = cinema(true);
        c.point(900., 500.);
        assert!(!c.controls_out());
        assert!(c.point(900., 1060.));
        assert!(c.controls_out());
    }

    #[test]
    fn pinned_controls_stay_up() {
        let mut c = Cinema { controls_pinned: true, ..cinema(true) };
        c.point(900., 500.);
        assert!(c.controls_out());
    }

    #[test]
    fn an_unpinned_chat_comes_out_at_the_edge_and_stays_while_pointed_at() {
        let mut c = cinema(false);
        c.point(900., 500.);
        assert!(!c.chat_out());
        c.point(1910., 500.);
        assert!(c.chat_out());
        c.point(1700., 500.);
        assert!(c.chat_out(), "still on the chat");
        c.point(1500., 500.);
        assert!(!c.chat_out());
    }

    #[test]
    fn a_private_message_brings_out_only_an_unpinned_chat() {
        let mut c = cinema(false);
        c.peek();
        assert!(c.chat_out());
        let mut off = Cinema { pinned: false, ..Cinema::default() };
        off.peek();
        assert!(!off.chat_out(), "not in full screen");
    }
}
