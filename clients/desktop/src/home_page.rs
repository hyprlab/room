//! Home, as the web app's (home.html) and Zoom's: four large buttons (New
//! meeting, Join, Schedule, Copy my room link) and a wide one (New theater),
//! and beside them the time, the meetings of the next seven days and those
//! always available.

use chrono::Local;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, SharedString, Stateful, div, px};
use room_core::models::Meeting;

use crate::palette::Palette;
use crate::portal::{Portal, PortalEvent};
use crate::ui::{card, clickable, icon, icon_button, label, tip};

impl Portal {
    fn tile(
        &self,
        p: &Palette,
        id: &'static str,
        glyph: &str,
        title: &str,
        note: Option<&str>,
        lit: bool,
    ) -> Stateful<Div> {
        let (bg, ink, chip) =
            if lit { (p.accent, p.accent_ink, p.accent_ink.opacity(0.08)) } else { (p.surface, p.ink, p.field) };
        div()
            .id(id)
            .w(px(196.))
            .h(px(166.))
            .p(px(18.))
            .rounded(px(14.))
            .bg(bg)
            .when(!lit, |d| d.border_1().border_color(p.line).hover(|s| s.bg(p.hover)))
            .cursor_pointer()
            .flex()
            .flex_col()
            .text_color(ink)
            .child(
                div()
                    .size(px(46.))
                    .rounded(px(12.))
                    .bg(chip)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(glyph, 21., ink)),
            )
            .child(div().flex_1())
            .child(div().text_size(px(16.)).font_weight(FontWeight::BOLD).child(title.to_owned()))
            .children(note.map(|n| {
                div().mt(px(10.)).text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).opacity(0.8).child(n.to_owned())
            }))
    }

    /// New theater: the width of two tiles, a meeting for watching a video
    /// together, started now; or scheduled.
    fn theater_tile(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        div()
            .w_full()
            .rounded(px(14.))
            .bg(p.surface)
            .border_1()
            .border_color(p.line)
            .child(
                div()
                    .id("tile-theater")
                    .p(px(18.))
                    .pb(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| this.new_theater(cx)))
                    .child(
                        div()
                            .size(px(46.))
                            .flex_none()
                            .rounded(px(12.))
                            .bg(p.field)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon("film", 21., p.ink)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(div().text_size(px(16.)).font_weight(FontWeight::BOLD).child("New theater"))
                            .child(div().text_size(px(13.)).text_color(p.muted).child(
                                "Watch a video together: the picture large and smooth, chat and reactions beside it",
                            )),
                    ),
            )
            .child(
                div()
                    .id("schedule-theater")
                    .px(px(18.))
                    .pb(px(14.))
                    .cursor_pointer()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .hover(|s| s.text_color(p.ink))
                    .on_click(cx.listener(|this, _, _, cx| cx.emit(PortalEvent::ScheduleTheater(this.account.clone()))))
                    .child("Schedule a theater"),
            )
    }

    fn tiles(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let personal = self.home.as_ref().map(|h| h.personal.clone());
        let copy = personal.clone();
        div()
            .flex()
            .flex_wrap()
            .gap(px(14.))
            .w(px(406.))
            .flex_none()
            .child(
                self.tile(p, "tile-new", "video", "New meeting", Some("Starts now, with its own link"), true)
                    .on_click(cx.listener(|this, _, _, cx| this.new_meeting(cx))),
            )
            .child(
                self.tile(p, "tile-join", "plus", "Join", None, false)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PortalEvent::Join(None)))),
            )
            .child(
                self.tile(p, "tile-schedule", "calendar", "Schedule", Some("Or create with no set time"), false)
                    .on_click(cx.listener(|this, _, _, cx| cx.emit(PortalEvent::Schedule(this.account.clone())))),
            )
            .child(self.tile(p, "tile-copy", "link", "Copy my room link", None, false).on_click(cx.listener(
                move |this, _, _, cx| {
                    if let Some(room) = &copy {
                        this.copy_link(room, cx);
                    }
                },
            )))
            .child(self.theater_tile(p, cx))
            .children(personal.map(|room| {
                let started = room.clone();
                div()
                    .w_full()
                    .mt(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(13.))
                    .text_color(p.faint)
                    .child(format!("My personal room · ID {}", room.pretty))
                    .child(
                        div()
                            .id("start-personal")
                            .cursor_pointer()
                            .text_color(p.ink)
                            .font_weight(FontWeight::SEMIBOLD)
                            .on_click(cx.listener(move |this, _, _, cx| this.start(&started, cx)))
                            .child("Start"),
                    )
            }))
    }

    fn clock(&self, p: &Palette) -> Div {
        let now = Local::now();
        let glow = gpui_kit::linear_gradient(
            110.,
            gpui_kit::linear_color_stop(p.accent.opacity(0.16), 0.),
            gpui_kit::linear_color_stop(p.surface, 1.),
        );
        card(p)
            .p(px(22.))
            .bg(glow)
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div().text_size(px(46.)).font_weight(FontWeight::EXTRA_BOLD).child(now.format("%-I:%M %p").to_string()),
            )
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.faint)
                    .child(now.format("%A, %B %-d").to_string()),
            )
    }

    /// One meeting in a list: when, what, and Start, Copy link, Delete.
    pub fn meeting_row(&self, p: &Palette, key: &str, m: &Meeting, deletable: bool, cx: &mut Context<Self>) -> Div {
        let (when, day) = match m.starts() {
            Some(t) if m.kind == "scheduled" => (t.format("%-I:%M %p").to_string(), t.format("%a, %b %-d").to_string()),
            _ if m.kind == "personal" => ("Personal".into(), "ALWAYS ON".into()),
            _ => ("Any time".into(), "NO SET TIME".into()),
        };
        let id = |what: &str| ElementId::Name(SharedString::from(format!("{key}-{what}-{}", m.id)));
        let (start, copy, gone) = (m.clone(), m.clone(), m.clone());
        card(p)
            .px(px(16.))
            .py(px(12.))
            .flex()
            .items_center()
            .gap(px(16.))
            .child(
                div()
                    .w(px(110.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.faint)
                            .child(day.to_uppercase()),
                    )
                    .child(div().text_size(px(14.5)).font_weight(FontWeight::BOLD).child(when)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().truncate().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(m.topic.clone()))
                    .child(div().text_size(px(12.5)).text_color(p.faint).child(format!(
                        "ID {}{}",
                        m.pretty,
                        if m.theater { " · Theater" } else { "" }
                    ))),
            )
            .child(
                clickable(div().id(id("start")), p.hover)
                    .px(px(11.))
                    .py(px(5.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(p.line_strong)
                    .text_size(px(13.))
                    .font_weight(FontWeight::BOLD)
                    .child(if m.live { "Join" } else { "Start" })
                    .on_click(cx.listener(move |this, _, _, cx| this.start(&start, cx))),
            )
            .child(
                tip(icon_button(p, id("copy"), "copy", 16.), "Copy link")
                    .on_click(cx.listener(move |this, _, _, cx| this.copy_link(&copy, cx))),
            )
            .when(deletable, |d| {
                d.child(
                    tip(icon_button(p, id("delete"), "delete", 16.), "Delete")
                        .on_click(cx.listener(move |this, _, _, cx| this.delete(&gone, cx))),
                )
            })
    }

    pub fn empty(&self, p: &Palette, title: &str, text: &str) -> Div {
        div()
            .py(px(36.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .child(div().text_size(px(16.)).font_weight(FontWeight::BOLD).child(title.to_owned()))
            .child(div().text_size(px(14.)).text_color(p.muted).text_center().child(text.to_owned()))
    }

    pub fn home_page(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut side =
            div().flex_1().min_w(px(320.)).max_w(px(520.)).flex().flex_col().gap(px(14.)).child(self.clock(p));
        side = side.child(label(p, "Next 7 days").mt(px(14.)));
        match &self.home {
            Some(home) if home.upcoming.is_empty() => {
                side = side.child(self.empty(
                    p,
                    "No meetings scheduled",
                    "Schedule one, or start a meeting now and share its link.",
                ))
            }
            Some(home) => {
                for m in home.upcoming.clone() {
                    side = side.child(self.meeting_row(p, "up", &m, false, cx));
                }
            }
            None => side = side.child(div().text_color(p.faint).child(self.error.clone().unwrap_or("Loading…".into()))),
        }
        if let Some(home) = self.home.as_ref().filter(|h| !h.anytime.is_empty()) {
            side = side.child(label(p, "Always available").mt(px(14.)));
            for m in home.anytime.clone() {
                side = side.child(self.meeting_row(p, "any", &m, true, cx));
            }
        }
        div().flex().flex_wrap().gap(px(48.)).items_start().child(self.tiles(p, cx)).child(side)
    }
}
