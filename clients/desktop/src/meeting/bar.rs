//! The meeting's two bars, where Zoom puts them (and the web app's
//! toolbar.html and room.html): along the top the meeting's topic, its
//! timer, the view and full screen; along the foot Mute and Video with
//! their device menus, then Security, Share, Record, Reactions, More and
//! the Sidebar (Chat and Participants, panels.rs), and Leave at the end.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, FontWeight, Hsla, Pixels, Stateful, div, px};

use super::cinema::Show;
use super::{MeetingView, Panel, Pop, View};
use crate::chrome::WindowBar;
use crate::palette::Palette;
use crate::popover::anchor;
use crate::store::{prefs, update};
use crate::ui::{count, icon, tip};

pub const TOP_H: f32 = 44.;
pub const BAR_H: f32 = 72.;

/// A toolbar button: its icon over its name, as Zoom's.
fn tbtn(p: &Palette, id: &'static str, glyph: &str, text: &str, ink: Hsla, badge: Option<usize>) -> Stateful<Div> {
    let badge = badge.map(|n| count(p, n).absolute().top(px(-6.)).right(px(-12.)));
    div()
        .id(id)
        .min_w(px(68.))
        .h(px(58.))
        .px(px(8.))
        .rounded(px(10.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(3.))
        .relative()
        .child(anchor(id))
        .hover(|s| s.bg(gpui_kit::white().opacity(0.07)))
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .child(div().relative().child(icon(glyph, 22., ink)).children(badge))
        .child(text.to_owned())
}

fn caret(p: &Palette, id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(22.))
        .h(px(58.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .relative()
        .child(anchor(id))
        .hover(|s| s.bg(gpui_kit::white().opacity(0.07)))
        .child(icon("chevron-up", 14., p.muted))
}

impl MeetingView {
    /// Opens the sidebar on `panel`, or closes it when that is showing
    /// (Alt+H and Alt+U).
    pub fn toggle_panel(&mut self, panel: Panel, cx: &mut Context<Self>) {
        let showing =
            if self.cinema.on { self.cinema.pinned && self.side_tab == panel } else { self.panel == Some(panel) };
        if showing { self.hide_sidebar(cx) } else { self.show_panel(panel, cx) }
    }

    /// The toolbar's Sidebar: opens it where it was last, or closes it; in
    /// a theater's full screen, the chat column.
    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        let open = if self.cinema.on { self.cinema.pinned } else { self.panel.is_some() };
        if open { self.hide_sidebar(cx) } else { self.show_panel(self.last_tab, cx) }
    }

    pub fn hide_sidebar(&mut self, cx: &mut Context<Self>) {
        if self.cinema.on { self.pin_chat(false, cx) } else { self.set_panel(None, cx) }
    }

    /// Shows `panel` in the sidebar; a host's Participants asks for the
    /// waiting room afresh.
    pub fn show_panel(&mut self, panel: Panel, cx: &mut Context<Self>) {
        if self.cinema.on {
            // In a theater's full screen the chat column shows it, out.
            self.side_tab = panel;
            if panel.tabbed() {
                self.last_tab = panel;
            }
            self.pin_chat(true, cx);
        } else {
            self.set_panel(Some(panel), cx);
        }
        if panel == Panel::People && self.is_host() {
            self.load_waiting(cx);
        }
    }

    /// What the sidebar has that isn't showing: messages unread, and for a
    /// host the people waiting while Participants is not in view.
    pub fn unseen(&self) -> usize {
        let people_shown = if self.cinema.on {
            self.cinema.chat_out() && self.side_tab == Panel::People
        } else {
            self.panel == Some(Panel::People)
        };
        let waiting = if self.is_host() && !people_shown { self.waiting.len() } else { 0 };
        self.unread_count() + waiting
    }

    pub fn timer(&self) -> String {
        let Some(started) = room_core::models::local(&self.meta.started) else { return "00:00".into() };
        let secs = (chrono::Local::now() - started).num_seconds().max(0);
        let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
        if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") }
    }

    pub fn top_bar(&self, p: &Palette, corner: Pixels, cx: &mut Context<Self>) -> WindowBar {
        let chip = |glyph: &str, text: &str, ink: Hsla| {
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .px(px(9.))
                .py(px(3.))
                .rounded_full()
                .bg(gpui_kit::white().opacity(0.07))
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(icon(glyph, 14., ink))
                .child(text.to_owned())
        };
        let topic = if self.meta.topic.is_empty() {
            self.config.as_ref().map(|c| c.topic.clone()).unwrap_or_default()
        } else {
            self.meta.topic.clone()
        };
        let info = div()
            .id("info")
            .flex()
            .items_center()
            .gap(px(7.))
            .px(px(8.))
            .py(px(5.))
            .rounded(px(8.))
            .hover(|s| s.bg(gpui_kit::white().opacity(0.07)))
            .on_click(cx.listener(|this, _, _, cx| this.open_dialog(super::dialogs::Dialog::Info, cx)))
            .child(icon("shield", 16., p.muted))
            .child(div().max_w(px(380.)).truncate().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child(topic));
        let (view_glyph, view_name) = self.view_label();
        let view = div()
            .id("view")
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(10.))
            .py(px(5.))
            .rounded(px(8.))
            .hover(|s| s.bg(gpui_kit::white().opacity(0.07)))
            .text_size(px(13.))
            .relative()
            .child(anchor("view"))
            .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::View, "view", window, cx)))
            .child(icon(view_glyph, 17., p.ink))
            .child(view_name);
        let full = div()
            .id("fullscreen")
            .size(px(32.))
            .rounded(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .hover(|s| s.bg(gpui_kit::white().opacity(0.07)))
            .on_click(|_, window, _| window.toggle_fullscreen())
            .child(icon(if self.cinema.on { "fullscreen-exit" } else { "fullscreen" }, 17., p.ink));
        let full = tip(full, if self.cinema.on { "Exit full screen (Esc)" } else { "Full screen (Alt+F)" });
        WindowBar::new()
            .h(px(TOP_H))
            .px(px(8.))
            .gap(px(10.))
            .bg(p.panel)
            .border_b_1()
            .border_color(p.line_strong)
            .rounded_t(corner)
            .text_color(p.ink)
            .child(tip(info, "Meeting information"))
            .when(self.is_theater(), |d| d.child(chip("film", "Theater", p.accent)))
            .when(self.meta.recording(), |d| d.child(chip("record", "Recording", p.live)))
            .when(self.meta.on("locked"), |d| d.child(chip("lock", "Locked", p.ink)))
            .children(self.my_room().map(|room| {
                div()
                    .px(px(9.))
                    .py(px(3.))
                    .rounded_full()
                    .bg(gpui_kit::white().opacity(0.07))
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(room.name)
            }))
            .child(div().text_size(px(13.)).text_color(p.faint).child(self.timer()))
            .child(div().flex_1())
            .when(self.reconnecting, |d| {
                d.child(
                    div()
                        .px(px(9.))
                        .py(px(3.))
                        .rounded_full()
                        .bg(gpui_kit::white().opacity(0.12))
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Reconnecting…"),
                )
            })
            .child(view)
            .children(self.cinema.on.then(|| self.controls_toggle(p, cx)))
            .child(full)
    }

    /// In a theater's full screen with something playing: shows the film's
    /// controls over its foot, to stay there, or puts them away.
    fn film_controls_button(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        if !self.cinema.on || self.sharer().is_none() {
            return None;
        }
        let shown = prefs(cx).theater_film_controls;
        let button = tbtn(p, "btn-film", "film", "Film controls", p.ink, None)
            .when(shown, |d| d.text_color(p.accent))
            .on_click(cx.listener(move |_, _, _, cx| {
                update(cx, |s| s.prefs.theater_film_controls = !shown);
                cx.notify();
            }));
        Some(button)
    }

    /// The view button's icon and name: in a theater's full screen, what
    /// the screen shows.
    fn view_label(&self) -> (&'static str, &'static str) {
        match (self.cinema_shows(), self.view) {
            (Some(Show::Film), _) => ("film", "Film"),
            (Some(Show::FilmPeople), _) => ("film", "Film and people"),
            (_, View::Gallery) => ("gallery", "Gallery"),
            (_, View::Speaker) => ("speaker", "Speaker"),
        }
    }

    fn av_buttons(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let (mic, cam) = match &self.call {
            Some(call) => (call.mic_on(), call.camera_on()),
            None => (self.want_mic, self.want_cam),
        };
        let mic_btn = tbtn(
            p,
            "btn-mic",
            if mic { "mic" } else { "mic-off" },
            if mic { "Mute" } else { "Unmute" },
            if mic { p.ink } else { p.live },
            None,
        )
        .on_click(cx.listener(|this, _, _, cx| this.toggle_mic(cx)));
        let cam_btn = tbtn(
            p,
            "btn-cam",
            if cam { "video" } else { "video-off" },
            if cam { "Stop video" } else { "Start video" },
            if cam { p.ink } else { p.live },
            None,
        )
        .on_click(cx.listener(|this, _, _, cx| this.toggle_camera(cx)));
        div()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(tip(mic_btn, "Mute (Alt+A)"))
            .child(tip(
                caret(p, "caret-mic")
                    .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::Mic, "caret-mic", window, cx))),
                "Audio options",
            ))
            .child(tip(cam_btn, "Video (Alt+V)"))
            .child(tip(
                caret(p, "caret-cam")
                    .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::Camera, "caret-cam", window, cx))),
                "Video options",
            ))
    }

    pub fn toolbar(&self, p: &Palette, corner: Pixels, cx: &mut Context<Self>) -> Div {
        let unseen = self.unseen();
        let sharing = self.call.as_ref().is_some_and(|c| c.sharing() || c.film().is_some());
        let share_ink = if sharing { p.live } else { p.ink };
        let middle = div()
            .flex_1()
            .flex()
            .justify_center()
            .items_center()
            .gap(px(2.))
            .when(self.is_host(), |d| {
                d.child(tbtn(p, "btn-security", "shield", "Security", p.ink, None).on_click(
                    cx.listener(|this, _, window, cx| this.open_pop(Pop::Security, "btn-security", window, cx)),
                ))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(tip(
                        tbtn(
                            p,
                            "btn-share",
                            if sharing { "share-stop" } else { "share" },
                            if sharing { "Stop share" } else { "Share" },
                            share_ink,
                            None,
                        )
                        .on_click(cx.listener(|this, _, window, cx| this.share_clicked(window, cx))),
                        "Share screen (Alt+S)",
                    ))
                    .child(tip(
                        caret(p, "caret-share").on_click(
                            cx.listener(|this, _, window, cx| this.open_pop(Pop::Share, "caret-share", window, cx)),
                        ),
                        "Sharing options",
                    )),
            )
            .child({
                let on = self.recording();
                let ink = if !on {
                    p.ink
                } else if self.record_blink() {
                    gpui_kit::transparent_black()
                } else {
                    p.live
                };
                tip(
                    tbtn(p, "btn-record", "record", if on { "Stop recording" } else { "Record" }, ink, None)
                        .when(on, |d| d.text_color(p.accent))
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_record(cx))),
                    "Record (Alt+R)",
                )
            })
            .child(
                tbtn(p, "btn-react", "smile", "Reactions", p.ink, None)
                    .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::React, "btn-react", window, cx))),
            )
            .child(
                tbtn(p, "btn-more", "more", "More", p.ink, None)
                    .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::More, "btn-more", window, cx))),
            )
            .children(self.film_controls_button(p, cx))
            .child(tip(
                tbtn(p, "btn-sidebar", "sidebar", "Sidebar", p.ink, (unseen > 0).then_some(unseen))
                    .when(if self.cinema.on { self.cinema.pinned } else { self.panel.is_some() }, |d| {
                        d.text_color(p.accent)
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx))),
                "Sidebar: Chat (Alt+H) and Participants (Alt+U)",
            ));
        let leave = div()
            .id("btn-leave")
            .px(px(18.))
            .py(px(9.))
            .rounded(px(10.))
            .bg(p.leave)
            .text_color(gpui_kit::white())
            .font_weight(FontWeight::BOLD)
            .text_size(px(14.))
            .relative()
            .child(anchor("btn-leave"))
            .hover(|s| s.opacity(0.92))
            .on_click(cx.listener(|this, _, window, cx| {
                // Ask first, unless Settings says not to; a host always has End to choose.
                if this.choices.confirm_leave || this.is_host() {
                    this.open_dialog(super::dialogs::Dialog::Leave, cx)
                } else {
                    this.leave(false, window, cx)
                }
            }))
            .child(if self.is_owner_host() { "End" } else { "Leave" });
        div()
            .h(px(BAR_H))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(14.))
            .bg(p.panel)
            .border_t_1()
            .border_color(p.line_strong)
            .rounded_b(corner)
            .text_color(p.ink)
            .child(self.av_buttons(p, cx))
            .child(middle)
            .child(div().min_w(px(150.)).flex().justify_end().child(leave))
    }
}
