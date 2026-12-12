//! The meeting window as a whole: the frame, then by phase the preview, the
//! waiting room or the end, or the meeting itself (top bar, stage and side
//! panel, toolbar), with whatever menu is open above it.

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, KeyDownEvent, KeyUpEvent, Window, div, px};

use super::bar::{BAR_H, TOP_H};
use super::panels::PANEL_W;
use super::{MeetingView, Panel, Phase};
use crate::chrome::{WindowBar, radius};
use crate::palette::palette;

impl MeetingView {
    /// Zoom's shortcuts, which the web app has too: Alt+A mute, Alt+V video,
    /// Alt+S share, Alt+H chat, Alt+U participants, Alt+Y raise hand, Alt+C
    /// captions, Alt+F full screen, Alt+Q leave; and hold Space to talk.
    fn shortcut(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &ev.keystroke;
        if keys.key == "escape" && self.pop.is_some() {
            self.close_pop(cx);
            return cx.stop_propagation();
        }
        if keys.key == "enter"
            && let Some(super::dialogs::Dialog::Confirm(q)) = &self.dialog
        {
            let then = q.then.clone();
            self.answer_yes(then, cx);
            return cx.stop_propagation();
        }
        if keys.key == "escape" && self.cinema.on {
            window.toggle_fullscreen();
            return cx.stop_propagation();
        }
        // Hold Space to talk while muted, when Settings says so; not while
        // typing in a box.
        let plain = !keys.modifiers.alt && !keys.modifiers.control && !keys.modifiers.platform;
        if self.phase == Phase::In && keys.key == "space" && plain && self.focus.is_focused(window) {
            let muted = !self.call.as_ref().is_some_and(|c| c.mic_on());
            if self.choices.push_to_talk && muted && !ev.is_held && !self.talking {
                self.talking = true;
                self.toggle_mic(cx);
            }
            return cx.stop_propagation();
        }
        if self.phase != Phase::In || !keys.modifiers.alt || keys.modifiers.control || keys.modifiers.platform {
            return;
        }
        match keys.key.as_str() {
            "a" => self.toggle_mic(cx),
            "v" => self.toggle_camera(cx),
            "s" => self.toggle_share(cx),
            "h" => self.toggle_panel(Panel::Chat, cx),
            "u" => self.toggle_panel(Panel::People, cx),
            "c" => {
                let on = self.captions.shown;
                self.set_captions(!on, cx)
            }
            "y" => {
                let up = !self.my_hand();
                self.act("hand", serde_json::json!({"value": up}), cx);
            }
            "f" => window.toggle_fullscreen(),
            "q" => self.open_dialog(super::dialogs::Dialog::Leave, cx),
            "w" => self.toggle_board(cx),
            "r" => self.toggle_record(cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}

/// Under the waiting card: why it is fine to wait here.
const WATCHING: &str = "This window checks every few seconds. Keep it open.";

/// The ended card's title and hint, by why, as the web app's m-prejoin.js
/// ENDED; "error" says what went wrong.
fn ended_text(why: &str, detail: &str) -> (String, String) {
    let (title, hint) = match why {
        "left" => ("You left the meeting.", ""),
        "ended" => ("The host has ended this meeting.", "Thanks for joining."),
        "removed" => ("The host removed you from this meeting.", ""),
        "denied" => ("The host didn't let you in.", "You can ask the host for a new invitation."),
        "elsewhere" => ("You joined from another window.", "This window is no longer in the meeting."),
        "error" => ("This meeting can't be opened.", detail),
        _ => ("The connection to the meeting was lost.", "Check your network, then rejoin."),
    };
    (title.to_owned(), hint.to_owned())
}

impl Render for MeetingView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let corner = radius(window);
        if window.focused(cx).is_none() {
            self.focus.focus(window, cx);
        }
        // What the view is given, inside the window's frame, not the
        // viewport: on Linux the frame's shadow takes 20 pixels a side.
        let size = crate::chrome::content_bounds(window).size;
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        let framed_bar = || WindowBar::new().h(px(TOP_H)).px(px(8.)).text_color(p.ink);
        self.sync_cinema(window);
        let body: AnyElement = match self.phase.clone() {
            Phase::In if self.cinema.on => self.cinema_view(&p, w, h, window, cx).into_any_element(),
            Phase::In => {
                let panel = self.panel_view(&p, window, cx);
                let stage_w = w - PANEL_W * self.panel_share();
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(self.top_bar(&p, crate::chrome::inner_radius(window), cx))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .bg(p.stage)
                            .child(self.stage(&p, stage_w, h - TOP_H - BAR_H, cx))
                            .children(panel),
                    )
                    .child(self.toolbar(&p, crate::chrome::inner_radius(window), cx))
                    .into_any_element()
            }
            Phase::Loading => div()
                .size_full()
                .flex()
                .flex_col()
                .child(framed_bar())
                .child(self.lobby_card(&p, "Opening the meeting…".into(), String::new(), String::new(), cx))
                .into_any_element(),
            Phase::Prejoin | Phase::Joining => div()
                .size_full()
                .flex()
                .flex_col()
                .child(framed_bar())
                .child(div().flex_1().min_h_0().child(self.prejoin(&p, window, cx)))
                .into_any_element(),
            Phase::Waiting(message) => div()
                .size_full()
                .flex()
                .flex_col()
                .child(framed_bar())
                .child(self.lobby_card(
                    &p,
                    "Please wait, the host will let you in soon.".into(),
                    message,
                    WATCHING.into(),
                    cx,
                ))
                .into_any_element(),
            Phase::WaitHost => div()
                .size_full()
                .flex()
                .flex_col()
                .child(framed_bar())
                .child(self.lobby_card(
                    &p,
                    "Waiting for the host to start this meeting.".into(),
                    String::new(),
                    WATCHING.into(),
                    cx,
                ))
                .into_any_element(),
            Phase::Ended(why, detail) => {
                let (title, hint) = ended_text(&why, &detail);
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(framed_bar())
                    .child(self.lobby_card(&p, title, String::new(), hint, cx))
                    .into_any_element()
            }
        };
        crate::assets::emoji_fallback(div())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| this.shortcut(ev, window, cx)))
            .on_key_up(cx.listener(|this, ev: &KeyUpEvent, _, cx| {
                // Space let go: muted again.
                if ev.keystroke.key == "space" && this.talking {
                    this.talking = false;
                    if this.call.as_ref().is_some_and(|c| c.mic_on()) {
                        this.toggle_mic(cx);
                    }
                }
            }))
            .relative()
            .size_full()
            .font_family("Inter")
            .text_color(p.ink)
            .bg(if self.phase == Phase::In { p.stage } else { p.bg })
            .rounded(corner)
            .overflow_hidden()
            .when(corner > px(0.), |d| d.border_1().border_color(p.line_strong))
            .child(body)
            .children(self.render_pop(&p, window, cx))
            .children(self.dialog_layer(&p, window, cx))
    }
}
