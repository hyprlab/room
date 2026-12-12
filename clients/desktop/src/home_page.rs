//! Home, as the web app's (home.html) and Zoom's: four large buttons (New
//! meeting, Join, Schedule, Copy my room link) and a wide one (New theater),
//! and beside them the time and a list switched between the meetings in
//! progress on the server (first, so one can be joined at once) and the
//! account's scheduled ones: the next seven days and those always available.

use chrono::Local;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Div, ElementId, FontWeight, Hsla, SharedString, Stateful, Window, div, px,
};
use room_core::models::{LiveMeeting, Meeting, local};

use crate::motion::ease_bg;
use crate::palette::Palette;
use crate::portal::{Page, Portal, PortalEvent};
use crate::ui::{card, clickable, icon, icon_button, label, segment, segmented, tip};

/// A second action inside a tile: a pill of its own, so it reads as a
/// separate thing to click, dark on the yellow tile and light on the grey.
/// Its click stays its own, not the tile's too.
fn pill(
    p: &Palette,
    id: &'static str,
    text: &'static str,
    lit: bool,
    click: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let (rest, over) = if lit {
        (gpui_kit::black().opacity(0.1), gpui_kit::black().opacity(0.18))
    } else {
        (gpui_kit::white().opacity(0.08), gpui_kit::white().opacity(0.15))
    };
    div()
        .id(id)
        .flex_none()
        .px(px(12.))
        .py(px(6.))
        .rounded_full()
        .bg(rest)
        .hover(move |s| s.bg(over))
        .text_size(px(12.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if lit { p.accent_ink } else { p.ink })
        .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            click(window, cx);
        })
        .child(text)
        .into_any_element()
}

/// The shade a Home tile eases to under the pointer.
fn lifted(p: &Palette, lit: bool) -> (Hsla, Hsla) {
    if lit { (p.accent, p.accent.blend(gpui_kit::white().opacity(0.14))) } else { (p.surface, p.raised) }
}

impl Portal {
    /// Notes the tile under the pointer, so it eases to its hover shade.
    fn hover_tile(&self, id: &'static str, el: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        el.on_hover(cx.listener(move |this, over: &bool, _, cx| {
            if *over {
                this.hovered = Some(id);
            } else if this.hovered == Some(id) {
                this.hovered = None;
            }
            cx.notify();
        }))
    }

    /// A click that sends `event` up, to the app.
    fn emits(&self, event: PortalEvent, cx: &mut Context<Self>) -> impl Fn(&mut Window, &mut App) + 'static {
        let me = cx.entity().downgrade();
        move |_, cx| {
            let _ = me.update(cx, |_, cx| cx.emit(event.clone()));
        }
    }

    fn tile(
        &self,
        p: &Palette,
        id: &'static str,
        (glyph, title, alt): (&str, &str, Option<AnyElement>),
        lit: bool,
        click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (ink, chip) = if lit { (p.accent_ink, p.accent_ink.opacity(0.08)) } else { (p.ink, p.field) };
        let (rest, raised) = lifted(p, lit);
        let tile = div()
            .id(id)
            .w(px(196.))
            .h(px(166.))
            .p(px(18.))
            .rounded(px(14.))
            .on_click(click)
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
            .children(alt.map(|alt| div().mt(px(10.)).flex().child(alt)));
        let on = self.hovered == Some(id);
        ease_bg(self.hover_tile(id, tile, cx), SharedString::from(format!("{id}-shade")), on, rest, raised)
            .into_any_element()
    }

    /// New theater: the width of two tiles, a meeting for watching a video
    /// together, started now; or scheduled. The whole card lifts on hover.
    fn theater_tile(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let on = self.hovered == Some("tile-theater");
        let card = div()
            .id("theater-card")
            .w_full()
            .rounded(px(14.))
            .child(
                div()
                    .id("tile-theater")
                    .p(px(18.))
                    .pb(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(16.))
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
                                "Watch a video together with high quality playback, group chat and fun reactions.",
                            )),
                    ),
            )
            .child(div().flex().px(px(18.)).pt(px(4.)).pb(px(16.)).child(pill(
                p,
                "schedule-theater",
                "Schedule a theater",
                false,
                self.emits(PortalEvent::ScheduleTheater(self.account.clone()), cx),
            )));
        let (rest, raised) = lifted(p, false);
        ease_bg(self.hover_tile("tile-theater", card, cx), "tile-theater-shade", on, rest, raised).into_any_element()
    }

    fn tiles(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let personal = self.home.as_ref().map(|h| h.personal.clone());
        let copy = personal.clone();
        let mine = personal.clone().map(|room| {
            let me = cx.entity().downgrade();
            pill(p, "tile-new-personal", "Use my personal room", true, move |_, cx| {
                let _ = me.update(cx, |this, cx| this.start(&room, cx));
            })
        });
        let anytime = pill(
            p,
            "tile-schedule-anytime",
            "Create with no set time",
            false,
            self.emits(PortalEvent::ScheduleAnytime(self.account.clone()), cx),
        );
        div()
            .flex()
            .flex_wrap()
            .gap(px(14.))
            .w(px(406.))
            .flex_none()
            .child(self.tile(
                p,
                "tile-new",
                ("video", "New meeting", mine),
                true,
                cx.listener(|this, _, _, cx| this.new_meeting(cx)),
                cx,
            ))
            .child(self.tile(
                p,
                "tile-join",
                ("plus", "Join", None),
                false,
                cx.listener(|_, _, _, cx| cx.emit(PortalEvent::Join(None))),
                cx,
            ))
            .child(self.tile(
                p,
                "tile-schedule",
                ("calendar", "Schedule", Some(anytime)),
                false,
                cx.listener(|this, _, _, cx| cx.emit(PortalEvent::Schedule(this.account.clone()))),
                cx,
            ))
            .child(self.tile(
                p,
                "tile-copy",
                ("link", "Copy my room link", None),
                false,
                cx.listener(move |this, _, _, cx| {
                    if let Some(room) = &copy {
                        this.copy_link(room, cx);
                    }
                }),
                cx,
            ))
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
            gpui_kit::linear_color_stop(p.raised, 0.),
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

    /// A row of a meeting list: when, over its day (or what stands in for
    /// one), then what and its facts. The caller adds the actions.
    fn row(&self, p: &Palette, day: &str, when: String, topic: impl IntoElement, facts: impl IntoElement) -> Div {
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
            .child(div().flex_1().min_w_0().flex().flex_col().child(topic).child(facts))
    }

    /// A row's Start or Join.
    fn go_button(&self, p: &Palette, id: ElementId, text: &'static str) -> Stateful<Div> {
        clickable(div().id(id), p.hover)
            .px(px(11.))
            .py(px(5.))
            .rounded(px(8.))
            .border_1()
            .border_color(p.line_strong)
            .text_size(px(13.))
            .font_weight(FontWeight::BOLD)
            .child(text)
    }

    /// Under a meeting's topic, as the web app's .mrow-sub: its ID, how
    /// long, how it repeats, a theater, and Live while it runs.
    pub fn meeting_facts(&self, p: &Palette, m: &Meeting, timed: bool) -> Div {
        let mut line = div().flex().items_center().gap(px(4.)).text_size(px(12.5)).text_color(p.faint);
        let mut words = format!("ID {}", m.pretty);
        if timed {
            words.push_str(&format!(" · {}", crate::lists::minutes(m.duration * 60)));
        }
        line = line.child(words);
        if m.recurrence != "none" && !m.recurrence.is_empty() {
            let mut how = m.recurrence.clone();
            how[..1].make_ascii_uppercase();
            line = line.child(" · ").child(icon("repeat", 13., p.faint)).child(how);
        }
        if m.theater {
            line = line.child(" · ").child(icon("film", 13., p.faint)).child("Theater");
        }
        line.when(m.live, |d| d.child(div().ml(px(4.)).child(crate::ui::chip(p, "Live"))))
    }

    /// One meeting in a list, as the web app's meeting_row: when, what (its
    /// page), and Start or Join, Copy invitation, Edit and Delete.
    pub fn meeting_row(&self, p: &Palette, key: &str, m: &Meeting, deletable: bool, cx: &mut Context<Self>) -> Div {
        let start = m.starts().filter(|_| m.kind == "scheduled");
        let (when, day) = match start {
            Some(t) => (t.format("%-I:%M %p").to_string(), t.format("%a, %b %-d").to_string()),
            None => ("Any time".into(), "No set time".into()),
        };
        let id = |what: &str| ElementId::Name(SharedString::from(format!("{key}-{what}-{}", m.id)));
        let (go, gone, meeting_id) = (m.clone(), m.clone(), m.id);
        let title = topic_line(&m.topic, format!("{key}-title-{}", m.id))
            .cursor_pointer()
            .hover(|s| s.underline())
            .on_click(cx.listener(move |this, _, _, cx| this.go(Page::Meeting(meeting_id), cx)));
        self.row(p, &day, when, title, self.meeting_facts(p, m, start.is_some()))
            .child(
                self.go_button(p, id("start"), if m.live { "Join" } else { "Start" })
                    .on_click(cx.listener(move |this, _, _, cx| this.start(&go, cx))),
            )
            .child(
                tip(icon_button(p, id("copy"), "copy", 16.), "Copy invitation")
                    .on_click(cx.listener(move |this, _, _, cx| this.copy_invitation(meeting_id, cx))),
            )
            .child(
                tip(icon_button(p, id("edit"), "edit", 16.), "Edit")
                    .on_click(cx.listener(move |this, _, _, cx| this.edit(meeting_id, cx))),
            )
            .when(deletable && m.kind != "personal", |d| {
                d.child(
                    tip(icon_button(p, id("delete"), "delete", 16.), "Delete")
                        .on_click(cx.listener(move |this, _, _, cx| this.delete(&gone, cx))),
                )
            })
    }

    /// A meeting running on the server: since when, what, whose and how
    /// many are in it, and Join, which asks for the passcode of one the
    /// account doesn't host.
    fn live_row(&self, p: &Palette, live: &LiveMeeting, cx: &mut Context<Self>) -> Div {
        let since = local(&live.started).map(|t| t.format("%-I:%M %p").to_string()).unwrap_or_default();
        let people = if live.present == 1 { "1 person".to_owned() } else { format!("{} people", live.present) };
        let facts = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(12.5))
            .text_color(p.faint)
            .child(format!("{} · {people}", live.host))
            .when(live.theater, |d| d.child(" · ").child(icon("film", 13., p.faint)).child("Theater"));
        let (code, passcode, meeting_id) = (live.code.clone(), live.passcode.clone(), live.meeting_id);
        let id = ElementId::Name(SharedString::from(format!("live-join-{}", live.id)));
        let title = topic_line(&live.topic, format!("live-title-{}", live.id)).when(live.mine, |d| {
            d.cursor_pointer()
                .hover(|s| s.underline())
                .on_click(cx.listener(move |this, _, _, cx| this.go(Page::Meeting(meeting_id), cx)))
        });
        self.row(p, "Since", since, title, facts).child(
            self.go_button(p, id, "Join").on_click(cx.listener(move |this, _, _, cx| this.enter(&code, &passcode, cx))),
        )
    }

    pub fn empty(&self, p: &Palette, title: &str, text: &str) -> Div {
        div()
            .py(px(36.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .child(div().text_size(px(17.)).font_weight(FontWeight::EXTRA_BOLD).child(title.to_owned()))
            // As the web's .empty-text, about 42 characters wide.
            .child(div().max_w(px(360.)).text_size(px(14.)).text_color(p.muted).text_center().child(text.to_owned()))
    }

    /// In progress or Scheduled, over Home's list.
    fn agenda_switch(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let live = self.home.as_ref().map_or(0, |h| h.live.len());
        let now = if live > 0 { format!("In progress · {live}") } else { "In progress".to_owned() };
        let tab = |id: &'static str, text: String, on: bool| {
            segment(p, id, text, self.agenda_live == on).on_click(cx.listener(move |this, _, _, cx| {
                this.agenda_live = on;
                cx.notify();
            }))
        };
        segmented(
            p,
            "home-agenda",
            usize::from(!self.agenda_live),
            vec![tab("agenda-live", now, true), tab("agenda-scheduled", "Scheduled".into(), false)],
        )
        .mt(px(14.))
    }

    /// Every meeting running on the server, or that none is.
    fn live_list(&self, p: &Palette, side: Div, cx: &mut Context<Self>) -> Div {
        match &self.home {
            Some(home) if home.live.is_empty() => side.child(self.empty(
                p,
                "No meetings in progress",
                "Meetings on this server show here while they run.",
            )),
            Some(home) => home.live.clone().iter().fold(side, |side, live| side.child(self.live_row(p, live, cx))),
            None => side.child(div().text_color(p.faint).child(self.error.clone().unwrap_or("Loading…".into()))),
        }
    }

    /// The account's meetings of the next seven days, and those always
    /// available.
    fn scheduled_list(&self, p: &Palette, mut side: Div, cx: &mut Context<Self>) -> Div {
        side = side.child(label(p, "Next 7 days"));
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
        side
    }

    pub fn home_page(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let side = div()
            .flex_1()
            .min_w(px(320.))
            .max_w(px(520.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(self.clock(p))
            .child(self.agenda_switch(p, cx));
        let side = if self.agenda_live { self.live_list(p, side, cx) } else { self.scheduled_list(p, side, cx) };
        div().flex().flex_wrap().gap(px(48.)).items_start().child(self.tiles(p, cx)).child(side)
    }
}

/// A meeting's topic in a row, cut short to fit.
fn topic_line(topic: &str, id: String) -> Stateful<Div> {
    div()
        .id(ElementId::Name(SharedString::from(id)))
        .truncate()
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(topic.to_owned())
}
