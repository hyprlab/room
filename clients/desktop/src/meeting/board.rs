//! The whiteboard, as the web app's (m-board.js): a shared drawing surface
//! that takes the stage like a shared screen. Opening it opens it for
//! everyone; whoever opened it or a host closes it for everyone, anyone
//! else only hides it for themselves. A host can make it view-only.
//! Someone who joins later gets the whole board from whoever has been here
//! longest. Its messages are the web's, on the topic "wb".

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, FontWeight, div, px};
use room_core::sketch::{COLORS, Sketch, Stroke, chunks};
use serde_json::{Value, json};

use super::MeetingView;
use super::drawpad::{Pad, Surface};
use crate::palette::Palette;

pub struct BoardUi {
    pub open: bool,
    pub by: String,
    pub locked: bool,
    pub hidden: bool,
    pub sketch: Sketch,
    pub pad: Pad,
}

impl Default for BoardUi {
    fn default() -> Self {
        BoardUi {
            open: false,
            by: String::new(),
            locked: false,
            hidden: false,
            sketch: Sketch::default(),
            pad: Pad::new(COLORS[0]),
        }
    }
}

impl MeetingView {
    /// Whether the board is on my stage.
    pub fn board_shown(&self) -> bool {
        self.board.open && !self.board.hidden
    }

    fn can_draw(&self) -> bool {
        self.board.open && (!self.board.locked || self.is_host() || self.board.by == self.me)
    }

    fn can_close(&self) -> bool {
        self.board.by == self.me || self.is_host()
    }

    fn send_board(&self, msg: Value) {
        self.send_drawing(&Surface::Board, msg);
    }

    fn open_board(&mut self, by: String, announce: bool) {
        self.board.open = true;
        self.board.by = by;
        self.board.hidden = false;
        if announce {
            self.send_board(json!({"type": "open", "by": self.me}));
        }
    }

    fn close_board(&mut self, announce: bool) {
        if !self.board.open {
            return;
        }
        self.board.open = false;
        self.board.locked = false;
        self.board.by.clear();
        self.board.sketch.reset();
        if announce {
            self.send_board(json!({"type": "close"}));
        }
    }

    /// The Whiteboard item in More and Share, and Alt+W.
    pub fn toggle_board(&mut self, cx: &mut Context<Self>) {
        if self.call.is_none() {
            return;
        }
        if !self.board.open {
            if !self.is_host() && self.meta.state.get("whiteboard").and_then(Value::as_bool) == Some(false) {
                self.say("The host has turned the whiteboard off.", cx);
            } else {
                let me = self.me.clone();
                self.open_board(me, true);
            }
        } else if self.board.hidden {
            self.board.hidden = false;
        } else if self.can_close() {
            self.close_board(true);
        } else {
            self.board.hidden = true;
            self.say("The whiteboard is hidden for you. Open it again from More.", cx);
        }
        cx.notify();
    }

    fn ask_clear(&mut self, cx: &mut Context<Self>) {
        let then = super::asks::Confirm::ClearBoard;
        self.confirm("Clear the whiteboard?".into(), "Everyone's drawing is erased.".into(), "Clear", then, cx);
    }

    pub fn clear_board(&mut self) {
        if let Some(msg) = self.board.sketch.clear(None) {
            self.send_board(msg);
        }
    }

    fn toggle_lock(&mut self, cx: &mut Context<Self>) {
        self.board.locked = !self.board.locked;
        self.send_board(json!({"type": "lock", "on": self.board.locked}));
        cx.notify();
    }

    fn save_board(&mut self, cx: &mut Context<Self>) {
        let font = crate::assets::Assets::get("fonts/Inter-SemiBold.ttf")
            .or_else(|| {
                crate::assets::Assets::iter()
                    .find(|p| p.starts_with("fonts/"))
                    .and_then(|p| crate::assets::Assets::get(&p))
            })
            .map(|f| f.data.into_owned())
            .unwrap_or_default();
        let Some(png) = room_core::sketch::to_png(&self.board.sketch.strokes, &font) else { return };
        let name = format!("whiteboard-{}.png", chrono::Local::now().format("%Y-%m-%d-%H-%M"));
        match crate::downloads::save(&name, &png) {
            Ok(path) => self.say(format!("Saved to {}", path.display()), cx),
            Err(err) => self.say(err, cx),
        }
    }

    /// Whether I answer a newcomer's ask for the board: the person here
    /// longest, not counting the one asking.
    pub fn first_to_answer(&self, asker: &str) -> bool {
        let mut here: Vec<_> = self.people.iter().filter(|p| p.identity != asker).collect();
        here.sort_by(|a, b| a.joined_at.cmp(&b.joined_at).then(a.identity.cmp(&b.identity)));
        here.first().is_some_and(|p| p.local)
    }

    fn answer_board(&self, asker: &str) {
        if !self.board.open || !self.first_to_answer(asker) {
            return;
        }
        let Some(call) = self.call.clone() else { return };
        let parts = chunks(&self.board.sketch.strokes);
        let total = parts.len();
        let (by, locked, to) = (self.board.by.clone(), self.board.locked, vec![asker.to_owned()]);
        room_core::rt::spawn(async move {
            for (i, strokes) in parts.into_iter().enumerate() {
                let msg =
                    json!({"type": "sync", "by": by, "locked": locked, "strokes": strokes, "part": i, "of": total});
                call.send_peer_to("wb", &msg, &to).await;
            }
        });
    }

    /// A whiteboard message from someone else.
    pub fn board_news(&mut self, from: &str, msg: &Value) {
        let who = if from.is_empty() { msg.get("who").and_then(Value::as_str).unwrap_or("") } else { from };
        if who.is_empty() {
            return;
        }
        let trusted = matches!(self.meta.role(who), "host" | "cohost") || who == self.board.by;
        match msg.get("type").and_then(Value::as_str).unwrap_or("") {
            "open" if !self.board.open => {
                let by = msg.get("by").and_then(Value::as_str).unwrap_or(who).to_owned();
                self.open_board(by, false);
            }
            "close" if trusted => self.close_board(false),
            "lock" if matches!(self.meta.role(who), "host" | "cohost") => {
                self.board.locked = msg.get("on").and_then(Value::as_bool).unwrap_or(false);
            }
            "sync-req" => self.answer_board(who),
            "sync" => {
                if !self.board.open {
                    let by = msg.get("by").and_then(Value::as_str).unwrap_or("").to_owned();
                    self.open_board(by, false);
                }
                self.board.locked = msg.get("locked").and_then(Value::as_bool).unwrap_or(false);
                let strokes: Vec<Stroke> =
                    msg.get("strokes").and_then(|s| serde_json::from_value(s.clone()).ok()).unwrap_or_default();
                let more = msg.get("part").and_then(Value::as_u64).unwrap_or(0) > 0;
                self.board.sketch.load(strokes, more);
            }
            "clear" if self.board.open && trusted => {
                self.board.sketch.apply(msg);
            }
            "open" | "close" | "lock" | "clear" => {}
            _ if self.board.open => {
                self.board.sketch.apply(msg);
            }
            _ => {}
        }
    }

    /// Just joined: ask for a board in progress a few times, in case the
    /// first ask beats my own arrival on the others' screens.
    pub fn ask_for_board(&mut self, cx: &mut Context<Self>) {
        for wait in [800, 3000, 7000] {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(wait)).await;
                let _ = this.update(cx, |this, _| {
                    if !this.board.open && this.call.is_some() {
                        let me = this.me.clone();
                        this.send_board(json!({"type": "sync-req", "who": me}));
                    }
                });
            })
            .detach();
        }
    }

    /// The board on the stage, `w` by `h`: the tool bar over a white 16:9
    /// surface, as large as fits.
    pub fn board_view(&self, p: &Palette, w: f32, h: f32, cx: &mut Context<Self>) -> Div {
        let mut extras = vec![self.draw_extra(p, "wb-undo", "undo", "Undo").on_click(cx.listener(|this, _, _, cx| {
            for msg in this.board.sketch.undo() {
                this.send_board(msg);
            }
            cx.notify();
        }))];
        if self.can_close() {
            extras.push(
                self.draw_extra(p, "wb-clear", "delete", "Clear the whiteboard")
                    .on_click(cx.listener(|this, _, _, cx| this.ask_clear(cx))),
            );
        }
        if self.is_host() {
            let (glyph, words) =
                if self.board.locked { ("unlock", "Let everyone draw") } else { ("lock", "Make view-only") };
            extras.push(
                self.draw_extra(p, "wb-lock", glyph, words)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_lock(cx))),
            );
        }
        extras.push(
            self.draw_extra(p, "wb-save", "download", "Save as an image")
                .on_click(cx.listener(|this, _, _, cx| this.save_board(cx))),
        );
        let close = if self.can_close() { "Close the whiteboard for everyone" } else { "Hide the whiteboard" };
        extras.push(
            self.draw_extra(p, "wb-close", "close", close)
                .on_click(cx.listener(|this, _, _, cx| this.toggle_board(cx))),
        );
        let tools = self.draw_tools(p, &Surface::Board, &COLORS, extras, cx);
        let can = self.can_draw();
        let (aw, ah) = {
            let room_h = (h - 68.).max(40.);
            let aw = (w - 16.).min(room_h * 16. / 9.);
            (aw, aw * 9. / 16.)
        };
        let note = (!can).then(|| {
            div().absolute().bottom(px(10.)).left_0().right_0().flex().justify_center().child(
                div()
                    .px(px(12.))
                    .py(px(4.))
                    .rounded_full()
                    .bg(gpui_kit::black().opacity(0.7))
                    .text_color(gpui_kit::white())
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("View only: the host has locked the whiteboard."),
            )
        });
        let area = div()
            .relative()
            .w(px(aw))
            .h(px(ah))
            .rounded(px(6.))
            .overflow_hidden()
            .bg(gpui_kit::white())
            .shadow_lg()
            .child(self.draw_surface(p, &Surface::Board, can, cx));
        div()
            .size_full()
            .rounded(px(10.))
            .bg(gpui_kit::rgb(0x2E2E32))
            .flex()
            .flex_col()
            .items_center()
            .child(div().m(px(8.)).max_w(px((w - 16.).max(40.))).flex().child(tools))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(area)
                    .children(note),
            )
    }
}
