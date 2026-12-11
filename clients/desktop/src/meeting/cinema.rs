//! A theater's full screen, as Viibestream's viewer has it: the window
//! fills the screen and the film fills the window. The View menu shows the
//! film alone, the film with everyone in a strip under it that scrolls
//! sideways, or everyone in Speaker or Gallery in place of the film.
//!
//! The sidebar floats over the film on the right, Chat and Participants,
//! on a shade that darkens toward the edge, as solid as chosen. Pinned, it
//! stays; unpinned, it slides away and comes back while the pointer is at
//! the right edge or on it, or for a few seconds when a private message
//! arrives. It can sit beside the film instead, always out on solid black,
//! the film shrinking to make room.
//!
//! The meeting's own bars come to the edges: the top bar while the pointer
//! is at the top, the toolbar (with the film's controls over it) while it
//! nears the bottom, or both always, the film fitting between them. Small
//! handles show where to point, and fade while the pointer rests. Escape,
//! or the top bar's last button, leaves full screen.

use std::time::{Duration, Instant};

use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::prelude::*;
use gpui_kit::{
    Background, Context, Div, Entity, MouseMoveEvent, Stateful, Subscription, Window, div, linear_color_stop,
    linear_gradient, px,
};

use super::bar::{BAR_H as TOOL_H, TOP_H};
use super::panels::PANEL_W;
use super::theater::STRIP_H;
use super::{MeetingView, Panel, Pop};
use crate::motion::spring_to;
use crate::palette::Palette;
use crate::popover::anchor;
use crate::store::{prefs, update};
use crate::ui::{icon_button, menu_choice, menu_heading, menu_panel, menu_separator, tip};
use room_core::call::Person;

/// The strip at the right edge that brings an unpinned chat out.
const EDGE: f32 = 24.;
/// How near the bottom the pointer brings the toolbar up.
const FOOT: f32 = 96.;
/// The same with the strip of people or the film's controls there: below
/// them, the very edge.
const EDGE_FOOT: f32 = 12.;
/// How near the top the pointer brings the top bar down.
const HEAD: f32 = 48.;
const GAP: f32 = 8.;
pub const INSET: f32 = 16.;
/// The film's controls in their pill, with its border.
const FILM_H: f32 = super::film_bar::BAR_H + 2.;
/// Under the message box in full screen, so a one-line box sits level with
/// the toolbar beside it: half of what the toolbar is taller by.
pub const COMPOSER_PB: f32 = (TOOL_H - 46.) / 2.;
const PEEK: Duration = Duration::from_secs(5);
const IDLE: Duration = Duration::from_millis(2500);

/// What a theater's full screen shows.
#[derive(Clone, Copy, PartialEq)]
pub enum Show {
    Film,
    /// The film, with everyone in a strip under it.
    FilmPeople,
    /// Everyone, in Speaker or Gallery, in place of the film.
    People,
}

pub struct Cinema {
    /// The theater is in full screen.
    pub on: bool,
    pub show: Show,
    /// The chat stays out; unpinned, it comes when pointed at.
    pub pinned: bool,
    /// The chat sits beside the film rather than over it.
    beside: bool,
    /// The bars stay out.
    controls_pinned: bool,
    /// The pointer is near the foot, or the top, and has the bar there out.
    low: bool,
    high: bool,
    /// How near the foot brings the toolbar out, and keeps it out.
    foot: f32,
    dock: f32,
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
            show: Show::Film,
            pinned: true,
            beside: false,
            controls_pinned: false,
            low: false,
            high: false,
            foot: FOOT,
            dock: FOOT,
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
        self.pinned || self.pointed || self.peeked.is_some_and(|at| at.elapsed() < PEEK)
    }

    /// A private message came: an unpinned chat comes out for a moment.
    pub fn peek(&mut self) {
        if self.on && !self.pinned && !self.beside {
            self.peeked = Some(Instant::now());
        }
    }

    fn controls_out(&self) -> bool {
        self.controls_pinned || self.low
    }

    fn top_out(&self) -> bool {
        self.controls_pinned || self.high
    }

    fn idle(&self) -> bool {
        self.moved.elapsed() > IDLE
    }

    /// The pointer moved to `x`, `y`: true when what shows changes.
    fn point(&mut self, x: f32, y: f32) -> bool {
        let state = |c: &Self| (c.controls_out(), c.top_out(), c.pointed, c.idle());
        let before = state(self);
        self.pointer = (x, y);
        self.moved = Instant::now();
        let reach = if self.pointed || self.chat_out() { PANEL_W } else { EDGE };
        self.pointed = !self.pinned && !self.beside && x > self.size.0 - reach;
        // On the sidebar, the bars stay as they are.
        if self.chat_out() && x > self.size.0 - PANEL_W {
            return before != state(self);
        }
        self.low = y > self.size.1 - if self.low { self.dock } else { self.foot };
        self.high = y < if self.high { TOP_H + GAP } else { HEAD };
        before != state(self)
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
    /// What a theater's full screen shows, when the window is in it.
    pub fn cinema_shows(&self) -> Option<Show> {
        self.cinema.on.then_some(self.cinema.show)
    }

    /// In or out of full screen, as the window is: each time in starts
    /// with the chat pinned. The cameras wanted change with it.
    pub fn sync_cinema(&mut self, window: &Window) {
        let on = self.is_theater() && window.is_fullscreen();
        if on && !self.cinema.on {
            self.cinema.pinned = true;
            self.cinema.moved = Instant::now();
        }
        let changed = on != self.cinema.on;
        self.cinema.on = on;
        if changed {
            self.want_cameras();
        }
    }

    /// Pins the sidebar, or unpins it so it slides away.
    pub fn pin_chat(&mut self, pinned: bool, cx: &mut Context<Self>) {
        self.cinema.pinned = pinned;
        self.cinema.pointed = false;
        self.cinema.peeked = None;
        if pinned && self.side_tab == Panel::Chat {
            self.unread.remove(&self.talking_to.clone());
        }
        cx.notify();
    }

    /// In the top bar: keep both bars out, the film fitting between them,
    /// or let them come and go with the pointer.
    pub fn controls_toggle(&self, p: &Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let held = self.cinema.controls_pinned;
        let glyph = if held { "footbar-collapse" } else { "footbar-expand" };
        let button = icon_button(p, "cinema-pin-bars", glyph, 17.).on_click(cx.listener(move |_, _, _, cx| {
            update(cx, |s| s.prefs.theater_controls_pinned = !held);
            cx.notify();
        }));
        tip(button, if held { "Let the controls hide" } else { "Keep the controls on screen" })
    }

    /// The film's controls, in a pill over the toolbar.
    fn film_pill(&self, p: &Palette, sharer: &Person, cx: &mut Context<Self>) -> Div {
        div()
            .w_full()
            .rounded_full()
            .px(px(8.))
            .bg(gpui_kit::black().opacity(0.72))
            .border_1()
            .border_color(gpui_kit::white().opacity(0.12))
            .shadow_lg()
            .child(self.film_bar(p, sharer, cx))
    }

    /// Everyone, in a strip under the film that scrolls sideways.
    fn people_strip(&self, p: &Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let tiles = self.tiles().into_iter().map(|t| self.tile(p, t, STRIP_H * 16. / 9., STRIP_H, cx));
        div()
            .id("cinema-strip")
            .size_full()
            .overflow_x_scroll()
            .flex()
            .items_center()
            .child(div().flex().flex_none().gap(px(GAP)).px(px(GAP)).mx_auto().children(tiles))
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

    /// The sidebar over the film or beside it: its head, Chat and
    /// Participants with its settings and the button that slides it away,
    /// then the one chosen.
    fn cinema_chat(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let look = icon_button(p, "cinema-chat-look", "settings", 15.)
            .rounded_full()
            .relative()
            .child(anchor("cinema-chat-look"))
            .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::ChatLook, "cinema-chat-look", window, cx)));
        // Pinned, it folds the sidebar away; out only while pointed at, it
        // keeps it open over the film.
        let pinned = self.cinema.pinned;
        let glyph = if pinned { "sidebar-collapse" } else { "sidebar-expand" };
        let hide = tip(
            icon_button(p, "cinema-hide-chat", glyph, 17.)
                .rounded_full()
                .on_click(cx.listener(move |this, _, _, cx| this.pin_chat(!pinned, cx))),
            if pinned { "Collapse sidebar" } else { "Keep sidebar open" },
        );
        let head = div()
            .flex_none()
            .flex()
            .items_center()
            .pl(px(12.))
            .pr(px(6.))
            .gap(px(6.))
            .child(div().flex_1().min_w_0().child(self.head(p, Some(self.side_tab), cx)))
            .child(div().pt(px(8.)).flex().child(tip(look, "Chat settings")).child(hide));
        let body = match self.side_tab {
            Panel::Chat => self.chat_body(p, window, cx),
            Panel::People => self.people_body(p, cx),
        };
        div()
            .w(px(PANEL_W))
            .h_full()
            .flex()
            .flex_col()
            .bg(self.chat_backing(cx))
            .text_color(p.ink)
            .child(head)
            .child(body)
    }

    /// Where to point: handles at the top and foot for the bars, and at the
    /// right edge for an unpinned sidebar, all gone while the pointer rests.
    /// `w` is the bars' width, `low` how far up the foot's sits.
    fn handles(&self, w: f32, h: f32, low: f32) -> Vec<Div> {
        if self.cinema.idle() {
            return Vec::new();
        }
        let handle = || div().absolute().rounded_full().bg(gpui_kit::white().opacity(0.55)).shadow_md();
        let mut all = Vec::new();
        if !self.cinema.controls_out() {
            all.push(handle().w(px(48.)).h(px(4.)).bottom(px(low + 8.)).left(px(w / 2. - 24.)));
        }
        if !self.cinema.top_out() {
            all.push(handle().w(px(48.)).h(px(4.)).top(px(8.)).left(px(w / 2. - 24.)));
        }
        // Beside the film, a collapsed sidebar comes back from the toolbar.
        if !self.cinema.chat_out() && !self.cinema.beside {
            all.push(handle().w(px(4.)).h(px(48.)).right(px(5.)).top(px(h / 2. - 24.)));
        }
        all
    }

    /// What fills the screen between the bars, `w` by `h`: the film, or
    /// everyone in its place.
    fn cinema_area(&mut self, p: &Palette, w: f32, h: f32, cx: &mut Context<Self>) -> Div {
        if self.cinema.show == Show::People {
            return self.stage(p, w, h, cx);
        }
        div()
            .size_full()
            .relative()
            .child(self.with_menu(div(), Pop::Stage, cx).size_full().child(self.screen(p, w, h, cx)))
            .children(self.theater.falling(w, h))
            .children(self.theater.pill_view())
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
        let kept = prefs(cx);
        self.cinema.size = (w, h);
        self.cinema.beside = kept.theater_chat_beside;
        self.cinema.controls_pinned = kept.theater_controls_pinned;
        let held = self.cinema.controls_pinned;
        // Beside the film, the sidebar out takes its width from the film's;
        // out over it, from the bars'.
        let pinned = self.cinema.pinned;
        let film_w = if self.cinema.beside && pinned { w - PANEL_W } else { w };
        let side = if pinned { PANEL_W } else { 0. };
        let dock_h = TOOL_H;
        let strip = self.cinema.show == Show::FilmPeople && !self.tiles().is_empty();
        let strip_h = if strip { STRIP_H + 2. * GAP } else { 0. };
        // With the strip or the film's controls along the foot, only its
        // very edge brings the toolbar, so pointing at them doesn't.
        let film_out = kept.theater_film_controls && self.sharer().is_some();
        let foot = if strip || film_out { EDGE_FOOT } else { FOOT };
        (self.cinema.foot, self.cinema.dock) = (foot, dock_h + strip_h + if film_out { FILM_H + INSET } else { 0. });
        let top = if held { TOP_H } else { 0. };
        let area_h = h - top - strip_h - if held { dock_h } else { 0. };
        // The film runs under a sidebar over it; everyone's tiles keep clear.
        let area_w = if self.cinema.show == Show::People { w - side } else { film_w };
        let area = div()
            .absolute()
            .top(px(top))
            .left_0()
            .w(px(area_w))
            .h(px(area_h))
            .child(self.cinema_area(p, area_w, area_h, cx));
        let up = |out: bool| if out { 0. } else { 1. };
        let bars_w = w - side;
        let top_bar = spring_to(
            div().absolute().left_0().w(px(bars_w)).child(self.top_bar(p, px(0.), cx).ends(false, false)),
            "cinema-top",
            up(self.cinema.top_out()),
            |el, t| el.top(px(-(TOP_H + 2.) * t)),
        );
        let low = up(self.cinema.controls_out());
        let dock = spring_to(
            div().absolute().left_0().w(px(bars_w)).child(self.toolbar(p, px(0.), cx)),
            "cinema-dock",
            low,
            move |el, t| el.bottom(px(-(dock_h + 2.) * t)),
        );
        let people = strip.then(|| {
            spring_to(
                div().absolute().left_0().w(px(bars_w)).h(px(strip_h)).child(self.people_strip(p, cx)),
                "cinema-strip",
                low,
                move |el, t| el.bottom(px(dock_h * (1. - t))),
            )
        });
        // The film's controls, when the toolbar's Film controls has them
        // out: over the film's foot, above whatever comes up under them.
        let film = self.sharer().filter(|_| film_out).map(|s| self.film_pill(p, s, cx));
        let film = film.map(|pill| {
            spring_to(
                div().absolute().left(px(INSET)).w(px(bars_w - 2. * INSET)).child(pill),
                "cinema-film",
                low,
                move |el, t| el.bottom(px(dock_h * (1. - t) + strip_h + INSET)),
            )
        });
        let chat = spring_to(
            div().absolute().top_0().bottom_0().child(self.cinema_chat(p, window, cx)),
            "cinema-chat",
            if self.cinema.chat_out() { 0. } else { 1. },
            |el, t| el.right(px(-(PANEL_W + 2.) * t)),
        );
        let toasts = (self.cinema.show != Show::People).then(|| self.toasts(p)).flatten();
        div()
            .id("cinema")
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(gpui_kit::black())
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| {
                // While a menu is open, what is out stays out and what is
                // away stays away, so the menu stays by what opened it.
                if this.pop.is_some() {
                    return;
                }
                let origin = crate::chrome::content_bounds(window).origin;
                let (x, y) = (f32::from(ev.position.x - origin.x), f32::from(ev.position.y - origin.y));
                if this.cinema.point(x, y) {
                    cx.notify();
                }
            }))
            .child(area)
            .children(self.handles(bars_w, h, strip_h))
            .children(people)
            .children(film)
            .child(dock)
            .child(top_bar)
            .child(chat)
            .children(toasts)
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
    fn the_top_bar_comes_down_at_the_top_but_not_from_the_sidebar() {
        let mut c = cinema(true);
        c.point(1800., 10.);
        assert!(!c.top_out(), "on the sidebar");
        c.point(900., 10.);
        assert!(c.top_out());
        c.point(900., 30.);
        assert!(c.top_out(), "still on the bar");
        c.point(900., 300.);
        assert!(!c.top_out());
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
