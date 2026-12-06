//! The meeting's two bars, where Zoom puts them (and the web app's
//! toolbar.html and room.html): along the top the meeting's topic, its
//! timer, the view and full screen; along the foot Mute and Video with
//! their device menus, then Security, Participants, Chat, Share, Record,
//! Reactions and More, and Leave at the end.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, FontWeight, Hsla, Pixels, Stateful, Window, div, px};

use super::{MeetingView, Panel, Pop, View};
use crate::chrome::WindowBar;
use crate::palette::Palette;
use crate::ui::{icon, unbuilt};

pub const TOP_H: f32 = 44.;
pub const BAR_H: f32 = 72.;

/// A toolbar button: its icon over its name, as Zoom's.
fn tbtn(p: &Palette, id: &'static str, glyph: &str, text: &str, ink: Hsla, badge: Option<String>) -> Stateful<Div> {
    let badge = badge.map(|b| {
        div()
            .absolute()
            .top(px(-6.))
            .right(px(-12.))
            .min_w(px(18.))
            .h(px(18.))
            .px(px(5.))
            .rounded_full()
            .bg(p.live)
            .text_color(gpui_kit::white())
            .text_size(px(10.5))
            .font_weight(FontWeight::BOLD)
            .flex()
            .items_center()
            .justify_center()
            .child(b)
    });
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
        .cursor_pointer()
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
        .cursor_pointer()
        .hover(|s| s.bg(gpui_kit::white().opacity(0.07)))
        .child(icon("chevron-up", 14., p.muted))
}

impl MeetingView {
    pub fn open_pop(&mut self, pop: Pop, window: &mut Window, cx: &mut Context<Self>) {
        let at = window.mouse_position();
        self.pop = if self.pop.as_ref().is_some_and(|(open, _)| *open == pop) { None } else { Some((pop, at)) };
        cx.notify();
    }

    pub fn toggle_panel(&mut self, panel: Panel, cx: &mut Context<Self>) {
        self.panel = if self.panel == Some(panel) { None } else { Some(panel) };
        if self.panel == Some(Panel::Chat) {
            self.unread = 0;
        }
        if self.panel == Some(Panel::People) && self.is_host() {
            self.load_waiting(cx);
        }
        cx.notify();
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
            .cursor_pointer()
            .hover(|s| s.bg(gpui_kit::white().opacity(0.07)))
            .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::Info, window, cx)))
            .child(icon("shield", 16., p.online))
            .child(div().max_w(px(380.)).truncate().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child(topic));
        let view_name = if self.view == View::Gallery { "Gallery" } else { "Speaker" };
        let view = div()
            .id("view")
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(10.))
            .py(px(5.))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(|s| s.bg(gpui_kit::white().opacity(0.07)))
            .text_size(px(13.))
            .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::View, window, cx)))
            .child(icon(if self.view == View::Gallery { "gallery" } else { "speaker" }, 17., p.ink))
            .child(view_name);
        let full = div()
            .id("fullscreen")
            .size(px(32.))
            .rounded(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|s| s.bg(gpui_kit::white().opacity(0.07)))
            .on_click(|_, window, _| window.toggle_fullscreen())
            .child(icon("fullscreen", 17., p.ink));
        WindowBar::new()
            .h(px(TOP_H))
            .px(px(8.))
            .gap(px(10.))
            .bg(p.panel)
            .rounded_t(corner)
            .border_b_1()
            .border_color(p.line)
            .text_color(p.ink)
            .child(info)
            .when(self.is_theater(), |d| d.child(chip("film", "Theater", p.accent)))
            .when(self.meta.recording(), |d| d.child(chip("record", "Recording", p.live)))
            .when(self.meta.on("locked"), |d| d.child(chip("lock", "Locked", p.ink)))
            .child(div().text_size(px(13.)).text_color(p.faint).child(self.timer()))
            .child(div().flex_1())
            .child(view)
            .child(full)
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
            .child(mic_btn)
            .child(
                caret(p, "caret-mic").on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::Mic, window, cx))),
            )
            .child(cam_btn)
            .child(
                caret(p, "caret-cam")
                    .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::Camera, window, cx))),
            )
    }

    pub fn toolbar(&self, p: &Palette, corner: Pixels, cx: &mut Context<Self>) -> Div {
        let count = self.people.len().to_string();
        let waiting = (!self.waiting.is_empty() && self.is_host()).then(|| self.waiting.len().to_string());
        let unread = (self.unread > 0).then(|| self.unread.to_string());
        let sharing = self.call.as_ref().is_some_and(|c| c.sharing() || c.film().is_some());
        let share_ink = if sharing { p.live } else { gpui_kit::rgb(0x3FB950).into() };
        let middle = div()
            .flex_1()
            .flex()
            .justify_center()
            .items_center()
            .gap(px(2.))
            .when(self.is_host(), |d| {
                d.child(
                    tbtn(p, "btn-security", "shield", "Security", p.ink, None)
                        .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::Security, window, cx))),
                )
            })
            .child(
                tbtn(p, "btn-people", "people", &format!("Participants {count}"), p.ink, waiting)
                    .when(self.panel == Some(Panel::People), |d| d.text_color(p.accent))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_panel(Panel::People, cx))),
            )
            .child(
                tbtn(p, "btn-chat", "chat", "Chat", p.ink, unread)
                    .when(self.panel == Some(Panel::Chat), |d| d.text_color(p.accent))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_panel(Panel::Chat, cx))),
            )
            .child(
                tbtn(
                    p,
                    "btn-share",
                    if sharing { "share-stop" } else { "share" },
                    match (sharing, self.is_theater()) {
                        (true, _) => "Stop share",
                        (false, true) => "Share",
                        (false, false) => "Share screen",
                    },
                    share_ink,
                    None,
                )
                .on_click(cx.listener(|this, _, window, cx| this.share_clicked(window, cx))),
            )
            .child(unbuilt(tbtn(p, "btn-record", "record", "Record", p.ink, None)))
            .child(
                tbtn(p, "btn-react", "smile", "Reactions", p.ink, None)
                    .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::React, window, cx))),
            )
            .child(
                tbtn(p, "btn-more", "more", "More", p.ink, None)
                    .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::More, window, cx))),
            );
        let leave = div()
            .id("btn-leave")
            .px(px(18.))
            .py(px(9.))
            .rounded(px(10.))
            .bg(p.leave)
            .text_color(gpui_kit::white())
            .font_weight(FontWeight::BOLD)
            .text_size(px(14.))
            .cursor_pointer()
            .hover(|s| s.opacity(0.92))
            .on_click(cx.listener(|this, _, window, cx| {
                // Ask first, unless Settings says not to; a host always has End to choose.
                if this.choices.confirm_leave || this.is_host() {
                    this.open_pop(Pop::Leave, window, cx)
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
            .rounded_b(corner)
            .border_t_1()
            .border_color(p.line)
            .text_color(p.ink)
            .child(self.av_buttons(p, cx))
            .child(middle)
            .child(div().min_w(px(150.)).flex().justify_end().child(leave))
    }
}
