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
        let pass = needs.then(|| cx.new(|cx| InputState::new(window, cx).placeholder("Meeting passcode").masked(true)));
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
        // How loud the microphone is, as the web's meter under the preview.
        let level = self.meter.as_ref().filter(|_| mic).map_or(0., |m| (m.level() * 4.).min(1.));
        let meter = div()
            .absolute()
            .bottom(px(74.))
            .left(gpui_kit::relative(0.22))
            .right(gpui_kit::relative(0.22))
            .h(px(4.))
            .rounded(px(4.))
            .bg(gpui_kit::white().opacity(0.12))
            .child(div().h_full().rounded(px(4.)).bg(p.accent).w(gpui_kit::relative(level)));
        let note = self.camera_note.clone().map(|text| {
            div()
                .absolute()
                .top(px(16.))
                .left(px(16.))
                .right(px(16.))
                .px(px(12.))
                .py(px(8.))
                .rounded(px(10.))
                .bg(gpui_kit::black().opacity(0.6))
                .text_size(px(13.))
                .text_color(p.muted)
                .child(text)
        });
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
            )
            .child(crate::ui::tip(
                Self::round(p, "pre-settings", "settings", false)
                    .on_click(cx.listener(|this, _, _, cx| this.open_settings("audio", cx))),
                "Settings",
            ));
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
            .children(note)
            .child(meter)
            .child(controls)
    }

    pub fn prejoin(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        self.prejoin_inputs(window, cx);
        let Some(config) = self.config.clone() else { return div() };
        let joining = self.phase == Phase::Joining;
        let skip = !self.choices.always_preview;
        let label = match (joining, config.owner, config.theater) {
            (true, ..) => "Joining…",
            (false, true, true) => "Open the theater",
            (false, true, false) => "Start meeting",
            (false, false, true) => "Join the theater",
            (false, false, false) => "Join meeting",
        };
        let kicker = format!("{}Meeting ID {}", if config.theater { "Theater · " } else { "" }, config.pretty);
        let sign_in = (!config.signed_in).then(|| {
            div()
                .flex()
                .gap(px(4.))
                .text_size(px(13.))
                .text_color(p.faint)
                .child("The host?")
                .child(
                    div()
                        .id("pj-sign-in")
                        .text_color(p.ink)
                        .underline()
                        .cursor_pointer()
                        .on_click(|_, _, cx| crate::app::show_sign_in(cx))
                        .child("Sign in"),
                )
                .child("to start the meeting.")
        });
        let form = div()
            .w(px(360.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(div().mb(px(4.)).child(crate::ui::logo(24., p)))
            .child(
                div().text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(p.faint).child(kicker.to_uppercase()),
            )
            .child(
                div()
                    .text_size(px(30.))
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .line_height(px(34.))
                    .child(config.topic.clone()),
            )
            .child(div().mt(px(-6.)).text_size(px(14.)).text_color(p.muted).child(format!("Hosted by {}", config.host)))
            .child(field(p, "Your name", self.name_input.as_ref().expect("made")))
            .children(self.pass_input.as_ref().map(|i| field(p, "Meeting passcode", i)))
            .children(self.error.clone().map(|e| error_line(p, e)))
            .child(primary(p, "join-now", label, joining).on_click(cx.listener(|this, _, _, cx| this.join(cx))))
            .child(crate::ui::checkbox(p, "pj-skip", "Join straight away next time", skip).on_click(
                cx.listener(move |this, _, _, cx| this.set_pref("always_preview", serde_json::json!(skip), cx)),
            ))
            .children(sign_in);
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
