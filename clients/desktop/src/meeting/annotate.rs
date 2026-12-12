//! Annotating someone's shared screen, as the web app's m-annotate.js: an
//! Annotate button over the share opens the drawing tools, and a clear
//! surface lies exactly over the picture of the screen, so marks stay where
//! they were drawn whatever the window's size. Marks are kept per sharer
//! and go when their share stops. Messages are the web's, on "anno".

use std::collections::HashMap;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, div, px};
use room_core::sketch::{MARK_COLORS, Sketch, Stroke, chunks};
use serde_json::{Value, json};

use super::MeetingView;
use super::drawpad::{Pad, Surface};
use crate::palette::Palette;

pub struct MarksUi {
    pub sketches: HashMap<String, Sketch>,
    pub drawing: bool,
    pub pad: Pad,
    /// Whose share I asked the marks of already.
    asked: Option<String>,
}

impl Default for MarksUi {
    fn default() -> Self {
        MarksUi { sketches: HashMap::new(), drawing: false, pad: Pad::new(MARK_COLORS[0]), asked: None }
    }
}

impl MeetingView {
    fn marks_allowed(&self) -> bool {
        self.meta.state.get("annotation").and_then(Value::as_bool) != Some(false)
    }

    fn sharing(&self, who: &str) -> bool {
        self.people.iter().any(|p| p.identity == who && p.screen.is_some())
    }

    /// A message about the marks on someone's screen.
    pub fn marks_news(&mut self, from: &str, msg: &Value) {
        let who = if from.is_empty() { msg.get("who").and_then(Value::as_str).unwrap_or("") } else { from };
        let Some(sharer) = msg.get("sharer").and_then(Value::as_str).map(str::to_owned) else { return };
        if who.is_empty() || !self.sharing(&sharer) {
            return;
        }
        match msg.get("type").and_then(Value::as_str).unwrap_or("") {
            "sync-req" => self.answer_marks(&sharer, who),
            "sync" => {
                let strokes: Vec<Stroke> =
                    msg.get("strokes").and_then(|s| serde_json::from_value(s.clone()).ok()).unwrap_or_default();
                let more = msg.get("part").and_then(Value::as_u64).unwrap_or(0) > 0;
                self.marks.sketches.entry(sharer).or_default().load(strokes, more);
            }
            "clear" => {}
            _ => {
                self.marks.sketches.entry(sharer).or_default().apply(msg);
            }
        }
    }

    fn answer_marks(&self, sharer: &str, asker: &str) {
        let Some(sk) = self.marks.sketches.get(sharer).filter(|s| !s.strokes.is_empty()) else { return };
        if !self.first_to_answer(asker) {
            return;
        }
        let Some(call) = self.call.clone() else { return };
        let (parts, sharer, to) = (chunks(&sk.strokes), sharer.to_owned(), vec![asker.to_owned()]);
        room_core::rt::spawn(async move {
            for (i, strokes) in parts.into_iter().enumerate() {
                call.send_peer_to(
                    "anno",
                    &json!({"type": "sync", "sharer": sharer, "strokes": strokes, "part": i}),
                    &to,
                )
                .await;
            }
        });
    }

    /// Shares come and go: their marks go with them, and a share newly on
    /// screen asks for the marks already on it.
    pub fn marks_follow(&mut self, showing: Option<&str>) {
        let gone: Vec<String> = self.marks.sketches.keys().filter(|id| !self.sharing(id)).cloned().collect();
        for id in gone {
            self.marks.sketches.remove(&id);
        }
        let Some(who) = showing else {
            self.marks.drawing = false;
            self.marks.asked = None;
            return;
        };
        if self.marks.asked.as_deref() != Some(who) {
            self.marks.asked = Some(who.to_owned());
            if self.marks.sketches.get(who).is_none_or(|s| s.strokes.is_empty()) {
                let me = self.me.clone();
                self.send_drawing(&Surface::Marks(who.to_owned()), json!({"type": "sync-req", "who": me}));
            }
        }
    }

    /// Over the picture of `sharer`'s screen at `rect` (x, y, w, h in the
    /// frame): the marks, the Annotate button, and while drawing the tools.
    pub fn marks_layer(
        &self,
        p: &Palette,
        sharer: &str,
        rect: (f32, f32, f32, f32),
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if !self.marks_allowed() {
            return None;
        }
        let on = Surface::Marks(sharer.to_owned());
        let drawing = self.marks.drawing;
        let surface = div()
            .absolute()
            .left(px(rect.0))
            .top(px(rect.1))
            .w(px(rect.2))
            .h(px(rect.3))
            .child(self.draw_surface(p, &on, drawing, cx));
        let button = (!drawing).then(|| {
            div().absolute().top(px(10.)).right(px(10.)).child(
                div()
                    .id("annotate")
                    .px(px(10.))
                    .h(px(28.))
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .bg(gpui_kit::rgba(0x141414C7))
                    .border_1()
                    .border_color(gpui_kit::white().opacity(0.18))
                    .text_color(gpui_kit::white())
                    .text_size(px(12.5))
                    .hover(|s| s.bg(gpui_kit::rgba(0x292929E6)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.marks.drawing = true;
                        cx.notify();
                    }))
                    .child("Annotate"),
            )
        });
        let tools = drawing.then(|| {
            let (undo_on, clear_on) = (on.clone(), on.clone());
            let extras = vec![
                self.draw_extra(p, "an-undo", "undo", "Undo").on_click(cx.listener(move |this, _, _, cx| {
                    let Surface::Marks(who) = &undo_on else { return };
                    let msgs = this.marks.sketches.entry(who.clone()).or_default().undo();
                    for msg in msgs {
                        this.send_drawing(&undo_on, msg);
                    }
                    cx.notify();
                })),
                self.draw_extra(p, "an-clear", "delete", "Clear my marks").on_click(cx.listener(
                    move |this, _, _, cx| {
                        let Surface::Marks(who) = &clear_on else { return };
                        let me = this.me.clone();
                        if let Some(msg) = this.marks.sketches.entry(who.clone()).or_default().clear(Some(&me)) {
                            this.send_drawing(&clear_on, msg);
                        }
                        cx.notify();
                    },
                )),
                self.draw_extra(p, "an-close", "close", "Stop annotating").on_click(cx.listener(|this, _, _, cx| {
                    this.marks.drawing = false;
                    cx.notify();
                })),
            ];
            div().absolute().bottom(px(10.)).left_0().right_0().flex().justify_center().child(self.draw_tools(
                p,
                &on,
                &MARK_COLORS,
                extras,
                cx,
            ))
        });
        Some(div().absolute().inset_0().child(surface).children(button).children(tools))
    }
}
