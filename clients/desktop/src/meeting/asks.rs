//! The meeting's small dialogs that ask something, as the web app's
//! (meeting/dialogs.html): Rename, Claim host, the host asking me to unmute
//! or start my video, and the confirm that guards what can't be undone.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{AppContext, Context, Div, Window, div, px};
use serde_json::{Value, json};

use super::MeetingView;
use super::dialogs::Dialog;
use crate::palette::Palette;
use crate::ui::{error_line, field, ghost, primary};

/// What a confirm does once answered yes.
#[derive(Clone, PartialEq)]
pub enum Confirm {
    /// A host's action on the meeting or someone in it (control.py).
    Act(&'static str, Value),
    /// Share my screen (with its sound) while someone else shares theirs.
    Share(bool),
    /// A host's step on the breakout rooms (rooms.rs).
    RoomOp(Value),
    /// Erase everyone's drawing on the whiteboard.
    ClearBoard,
    /// Stop recording on this computer (recorder.rs).
    StopRecording,
}

/// What the confirm asks: its title, its text, the yes button's words.
#[derive(Clone, PartialEq)]
pub struct Question {
    pub title: String,
    pub text: String,
    pub yes: String,
    pub then: Confirm,
}

impl MeetingView {
    /// A text box for the open dialog, holding `value`, Enter doing `submit`.
    fn dialog_box(&mut self, value: String, masked: bool, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(value).masked(masked));
        self.pop_sub = Some(cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, _, cx| {
            if let InputEvent::PressEnter { .. } = ev {
                this.submit_dialog(cx);
            }
        }));
        input.update(cx, |i, cx| i.focus(window, cx));
        self.dialog_input = Some(input);
        self.dialog_error = None;
    }

    /// Rename `identity` (or myself), in a dialog.
    pub fn open_rename(&mut self, identity: &str, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.people.iter().find(|x| x.identity == identity).map(|x| x.name.clone()).unwrap_or_default();
        self.dialog_box(name, false, window, cx);
        self.open_dialog(Dialog::Rename(identity.to_owned()), cx);
    }

    pub fn open_claim(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dialog_box(String::new(), false, window, cx);
        self.open_dialog(Dialog::Claim, cx);
    }

    /// Asks `question` before doing what it says.
    pub fn confirm(&mut self, title: String, text: String, yes: &str, then: Confirm, cx: &mut Context<Self>) {
        let q = Question { title, text, yes: yes.to_owned(), then };
        self.open_dialog(Dialog::Confirm(q), cx);
    }

    fn dialog_text(&self, cx: &Context<Self>) -> String {
        self.dialog_input.as_ref().map(|i| i.read(cx).value().trim().to_owned()).unwrap_or_default()
    }

    /// Enter, or the dialog's button: what its box holds goes to the server.
    fn submit_dialog(&mut self, cx: &mut Context<Self>) {
        let text = self.dialog_text(cx);
        let (action, data, done) = match self.dialog.clone() {
            Some(Dialog::Rename(identity)) => {
                if text.is_empty() {
                    self.dialog_error = Some("Names can't be empty.".into());
                    return cx.notify();
                }
                let data =
                    if identity == self.me { json!({"name": text}) } else { json!({"name": text, "target": identity}) };
                ("rename", data, None)
            }
            Some(Dialog::Claim) => ("claim_host", json!({"key": text}), Some("You are now the host.")),
            _ => return,
        };
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        cx.spawn(async move |this, cx| {
            let answer = room_core::rt::io(async move { server.act(&code, action, data).await }).await;
            let _ = this.update(cx, |this, cx| match answer {
                Ok(_) => {
                    this.close_dialog(cx);
                    if let Some(done) = done {
                        this.say(done, cx);
                    }
                }
                Err(err) => {
                    this.dialog_error = Some(err.to_string());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// A box with its label, its error under it, and the button that sends it.
    fn box_form(&self, p: &Palette, label: &str, button: &'static str, cx: &mut Context<Self>) -> Div {
        let Some(input) = &self.dialog_input else { return div() };
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(field(p, label.to_owned(), input))
            .children(self.dialog_error.clone().map(|e| error_line(p, e)))
            .child(
                primary(p, button, button, false)
                    .w_full()
                    .on_click(cx.listener(|this, _, _, cx| this.submit_dialog(cx))),
            )
    }

    pub fn rename_dialog(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        self.box_form(p, "New name", "Rename", cx)
    }

    pub fn claim_dialog(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .text_size(px(13.5))
                    .text_color(p.muted)
                    .child("Enter the host key from the meeting owner's account settings."),
            )
            .child(self.box_form(p, "Host key", "Claim host", cx))
    }

    /// The host asked me to unmute or start my video: who, and the answer.
    pub fn ask_dialog(&self, p: &Palette, what: &str, from: &str, cx: &mut Context<Self>) -> Div {
        let video = what == "video";
        let who = if from.is_empty() { "The host" } else { from };
        let text = format!("{who} would like to {} you.", if video { "see" } else { "hear" });
        div().flex().flex_col().gap(px(18.)).child(div().text_size(px(13.5)).text_color(p.muted).child(text)).child(
            div()
                .flex()
                .gap(px(8.))
                .child(primary(p, "ask-yes", if video { "Start video" } else { "Unmute" }, false).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.close_dialog(cx);
                        if video { this.toggle_camera(cx) } else { this.toggle_mic(cx) }
                    }),
                ))
                .child(
                    button_like(ghost(p, "ask-no", "Stay muted"))
                        .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx))),
                ),
        )
    }

    /// The confirm's main button, or Enter, as the browser's dialog takes it.
    pub fn answer_yes(&mut self, then: Confirm, cx: &mut Context<Self>) {
        self.close_dialog(cx);
        match then {
            Confirm::Act(action, data) => self.act(action, data, cx),
            Confirm::Share(sound) => self.start_share(sound, cx),
            Confirm::RoomOp(data) => self.room_op(data, cx),
            Confirm::ClearBoard => self.clear_board(),
            Confirm::StopRecording => self.stop_recording(cx),
        }
    }

    pub fn confirm_dialog(&self, p: &Palette, q: &Question, cx: &mut Context<Self>) -> Div {
        let then = q.then.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(18.))
            .when(!q.text.is_empty(), |d| d.child(div().text_size(px(13.5)).text_color(p.muted).child(q.text.clone())))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        primary(p, "confirm-yes", q.yes.clone(), false)
                            .on_click(cx.listener(move |this, _, _, cx| this.answer_yes(then.clone(), cx))),
                    )
                    .child(
                        button_like(ghost(p, "confirm-no", "Cancel"))
                            .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx))),
                    ),
            )
    }
}

/// A ghost button as tall and as large as a dialog's main one.
pub fn button_like(b: gpui_kit::Stateful<Div>) -> gpui_kit::Stateful<Div> {
    b.h(px(42.)).px(px(18.)).text_size(px(14.5)).justify_center()
}
