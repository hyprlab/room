//! Before and after the meeting, as the web app's prejoin.html and
//! lobby.html: the camera's preview with the microphone and camera to join
//! with, the name and the passcode; the waiting room; and the end.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, FontWeight, ImageSource, ObjectFit, Window, div, img, px};

use super::{MeetingView, Phase};
use crate::palette::Palette;
use crate::ui::{avatar, danger, error_line, field, ghost, icon, primary};

impl MeetingView {
    fn prejoin_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.name_input.is_some() {
            return;
        }
        let name = self.target.name.clone();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Your name").default_value(name));
        let needs = self.config.as_ref().is_some_and(|c| c.needs_passcode) && self.target.passcode.is_empty();
        let pass = needs.then(|| cx.new(|cx| InputState::new(window, cx).placeholder("Passcode").masked(true)));
        for i in [Some(&input), pass.as_ref()].into_iter().flatten() {
            self._subs.push(cx.subscribe(i, |this, _, ev: &InputEvent, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.join(cx);
                }
            }));
        }
        self.name_input = Some(input);
        self.pass_input = pass;
    }

    /// A round button that turns the microphone or camera on and off.
    fn round(p: &Palette, id: &'static str, glyph: &str, off: bool) -> gpui_kit::Stateful<Div> {
        div()
            .id(id)
            .size(px(48.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(if off { p.leave } else { gpui_kit::rgba(0x343438D9).into() })
            .border_1()
            .border_color(if off { p.leave } else { p.tile_line })
            .child(icon(glyph, 22., gpui_kit::white()))
    }

    fn preview(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let picture: AnyElement = match self.image("preview").filter(|_| self.want_cam) {
            Some(image) => img(ImageSource::Render(image))
                .w(px(558.))
                .h(px(313.))
                .rounded(px(15.))
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.))
                .child(avatar(&self.target.name, 88.))
                .child(div().text_size(px(13.)).text_color(p.muted).child(if self.want_cam {
                    "Starting your camera…"
                } else {
                    "Your camera is off"
                }))
                .into_any_element(),
        };
        let (mic, cam) = (self.want_mic, self.want_cam);
        let controls = div()
            .absolute()
            .bottom(px(14.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .gap(px(12.))
            .child(
                Self::round(p, "pre-mic", if mic { "mic" } else { "mic-off" }, !mic)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_mic(cx))),
            )
            .child(
                Self::round(p, "pre-cam", if cam { "video" } else { "video-off" }, !cam)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_camera(cx))),
            );
        div()
            .relative()
            .w(px(560.))
            .h(px(315.))
            .rounded(px(16.))
            .overflow_hidden()
            .bg(p.tile)
            .border_1()
            .border_color(p.tile_line)
            .child(picture)
            .child(controls)
    }

    pub fn prejoin(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        self.prejoin_inputs(window, cx);
        let Some(config) = self.config.clone() else { return div() };
        let joining = self.phase == Phase::Joining;
        let form = div()
            .w(px(360.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(div().text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(p.faint).child(
                if self.config.as_ref().is_some_and(|c| c.theater) {
                    "THEATER · READY TO JOIN?"
                } else {
                    "READY TO JOIN?"
                },
            ))
            .child(div().text_size(px(24.)).font_weight(FontWeight::EXTRA_BOLD).child(config.topic.clone()))
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(p.muted)
                    .child(format!("Hosted by {} · ID {}", config.host, config.pretty)),
            )
            .child(field(p, "Your name", self.name_input.as_ref().expect("made")))
            .children(self.pass_input.as_ref().map(|i| field(p, "Passcode", i)))
            .children(self.error.clone().map(|e| error_line(p, e)))
            .child(
                primary(
                    p,
                    "join-now",
                    match (joining, config.owner, config.theater) {
                        (true, ..) => "Joining…",
                        (false, true, true) => "Open the theater",
                        (false, true, false) => "Start meeting",
                        (false, false, true) => "Join the theater",
                        (false, false, false) => "Join",
                    },
                    joining,
                )
                .on_click(cx.listener(|this, _, _, cx| this.join(cx))),
            );
        div()
            .size_full()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .gap(px(40.))
            .p(px(30.))
            .child(self.preview(p, cx))
            .child(form)
    }

    /// A card in the middle of the window: the waiting room, or the end.
    /// The card between screens, as the web app's lobby.html and
    /// ended.html: the logo, a pulse while waiting, the title, the meeting's
    /// topic, the host's message, a hint, and what can be done.
    pub fn lobby_card(&self, p: &Palette, title: String, message: String, hint: String, cx: &mut Context<Self>) -> Div {
        let waiting = matches!(self.phase, Phase::Waiting(_) | Phase::WaitHost | Phase::Loading);
        let pulse = div()
            .size(px(64.))
            .rounded_full()
            .bg(p.wash)
            .flex()
            .items_center()
            .justify_center()
            .child(icon("clock", 30., p.accent));
        let topic = self.config.as_ref().map(|c| c.topic.clone()).unwrap_or_default();
        let actions = match &self.phase {
            Phase::Loading => div(),
            Phase::Waiting(_) | Phase::WaitHost => div().flex().gap(px(10.)).child(self.test_av_button(p, cx)).child(
                danger(p, "lobby-leave", "Leave")
                    .on_click(cx.listener(|this, _, window, cx| this.leave(false, window, cx))),
            ),
            Phase::Ended(why, _) => {
                let again = !matches!(why.as_str(), "removed" | "denied" | "error");
                div()
                    .flex()
                    .gap(px(10.))
                    .when(again, |d| {
                        d.child(
                            primary(p, "ended-rejoin", "Rejoin", false)
                                .on_click(cx.listener(|this, _, _, cx| this.rejoin(cx))),
                        )
                    })
                    .child(
                        ghost(p, "ended-back", "Back to Room")
                            .h(px(42.))
                            .on_click(|_, window, _| window.remove_window()),
                    )
            }
            _ => div(),
        };
        div().size_full().flex().items_center().justify_center().p(px(16.)).child(
            div()
                .w(px(520.))
                .max_w_full()
                .px(px(28.))
                .py(px(36.))
                .rounded(px(20.))
                .bg(p.surface)
                .border_1()
                .border_color(p.line)
                .shadow_lg()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(14.))
                .child(crate::ui::logo(24., p))
                .when(waiting, |d| d.child(pulse))
                .child(div().text_center().text_size(px(22.)).font_weight(FontWeight::EXTRA_BOLD).child(title))
                .when(!topic.is_empty(), |d| {
                    d.child(div().text_center().text_color(p.muted).font_weight(FontWeight::SEMIBOLD).child(topic))
                })
                .when(!message.is_empty(), |d| {
                    d.child(
                        div().px(px(14.)).py(px(10.)).rounded(px(10.)).bg(p.field).text_size(px(14.)).child(message),
                    )
                })
                .when(!hint.is_empty(), |d| {
                    d.child(div().text_center().text_size(px(13.)).text_color(p.faint).child(hint))
                })
                .child(actions),
        )
    }
}
