//! Drawing by hand, as the web app's m-drawpad.js: the tool bar (tools,
//! colors, sizes, then what the surface adds) and the pad, which turns the
//! pointer on a surface into strokes on a sketch (room-core's sketch.rs),
//! drawn with GPUI's paths. The whiteboard (board.rs) and annotation on a
//! shared screen (annotate.rs) both draw with it.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, AppContext, Bounds, Context, Div, ElementId, Entity, FontWeight, Hsla, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, SharedString, Stateful, Window, canvas, div, point, px,
};
use room_core::sketch::{self, Stroke, text_of, width_of};
use serde_json::Value;

use super::MeetingView;
use crate::palette::Palette;
use crate::ui::{icon, tip};

pub const TOOLS: [(&str, &str); 8] = [
    ("pen", "Pen"),
    ("hl", "Highlighter"),
    ("line", "Line"),
    ("arrow", "Arrow"),
    ("rect", "Rectangle"),
    ("ellipse", "Ellipse"),
    ("text", "Text"),
    ("eraser", "Eraser"),
];
const SIZES: [(&str, &str, f32); 3] = [("s", "Thin", 4.), ("m", "Medium", 7.), ("l", "Thick", 11.)];

/// Which surface a pad draws on.
#[derive(Clone, PartialEq)]
pub enum Surface {
    Board,
    /// The marks on this person's shared screen.
    Marks(String),
}

/// A pad: the tool, color and size chosen, the shape being dragged, where
/// the surface is on screen, and a text box being written.
pub struct Pad {
    pub tool: &'static str,
    pub color: &'static str,
    pub size: &'static str,
    pub preview: Option<Stroke>,
    pub down: bool,
    pub bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub text: Option<([f32; 2], Entity<InputState>)>,
    pub sent_at: Option<Instant>,
    n: u64,
}

impl Pad {
    pub fn new(color: &'static str) -> Pad {
        Pad {
            tool: "pen",
            color,
            size: "m",
            preview: None,
            down: false,
            bounds: Rc::new(Cell::new(None)),
            text: None,
            sent_at: None,
            n: 0,
        }
    }

    fn stroke(&mut self, me: &str, at: [f32; 2]) -> Stroke {
        self.n += 1;
        Stroke::new(me, self.tool, self.color, self.size, at, self.n)
    }

    /// The pointer at `at` on the window, as a point on the surface.
    fn at(&self, at: Point<Pixels>) -> Option<[f32; 2]> {
        let b = self.bounds.get()?;
        let (x, y) = (
            f32::from(at.x - b.origin.x) / f32::from(b.size.width),
            f32::from(at.y - b.origin.y) / f32::from(b.size.height),
        );
        Some(sketch::point(x, y))
    }
}

/// "#RRGGBB" as a color.
pub fn color(hex: &str) -> Hsla {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0x111111);
    gpui_kit::rgb(v).into()
}

fn far(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs() > 0.002
}

/// One stroke painted on a surface at `b` (text is drawn as text over it).
fn paint_stroke(s: &Stroke, b: Bounds<Pixels>, window: &mut Window) {
    if s.pts.is_empty() || s.tool == "text" {
        return;
    }
    let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
    let at = |p: [f32; 2]| point(b.origin.x + px(p[0] * w), b.origin.y + px(p[1] * h));
    let width = (width_of(&s.size) * w * if s.tool == "hl" { 4. } else { 1. }).max(1.);
    let mut path = PathBuilder::stroke(px(width));
    let (first, last) = (s.pts[0], *s.pts.last().expect("a point"));
    match s.tool.as_str() {
        "pen" | "hl" => {
            path.move_to(at(first));
            for pair in s.pts.windows(2) {
                let (q, p) = (pair[0], pair[1]);
                path.curve_to(at([(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.]), at(q));
            }
            path.line_to(at(last));
        }
        "line" => {
            path.move_to(at(first));
            path.line_to(at(last));
        }
        "arrow" => {
            let (a, z) = (at(first), at(last));
            let angle = f32::from(z.y - a.y).atan2(f32::from(z.x - a.x));
            let head = (width * 4.).max(10.);
            let wing = |t: f32| point(z.x - px(head * (angle + t).cos()), z.y - px(head * (angle + t).sin()));
            path.move_to(a);
            path.line_to(z);
            path.move_to(wing(-0.45));
            path.line_to(z);
            path.line_to(wing(0.45));
        }
        "rect" => {
            let (x, y, bw, bh) = s.bounds();
            path.move_to(at([x, y]));
            path.line_to(at([x + bw, y]));
            path.line_to(at([x + bw, y + bh]));
            path.line_to(at([x, y + bh]));
            path.close();
        }
        "ellipse" => {
            let (x, y, bw, bh) = s.bounds();
            for i in 0..=48 {
                let t = i as f32 / 48. * std::f32::consts::TAU;
                let p = at([x + bw / 2. + t.cos() * bw / 2., y + bh / 2. + t.sin() * bh / 2.]);
                if i == 0 { path.move_to(p) } else { path.line_to(p) }
            }
        }
        _ => return,
    }
    let alpha = if s.tool == "hl" { 0.35 } else { 1. };
    if let Ok(built) = path.build() {
        window.paint_path(built, color(&s.color).opacity(alpha));
    }
}

/// A tool bar button, as the web's .iconbtn, ringed when chosen.
fn tool_button(p: &Palette, id: impl Into<ElementId>, child: AnyElement, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .size(px(36.))
        .rounded(px(9.))
        .flex()
        .items_center()
        .justify_center()
        .when(on, |d| d.bg(p.wash).border_1().border_color(p.accent))
        .hover(|s| s.bg(p.wash))
        .child(child)
}

fn group(p: &Palette, first: bool) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(2.))
        .flex_none()
        .when(!first, |d| d.ml(px(4.)).pl(px(6.)).border_l_1().border_color(p.line))
}

impl MeetingView {
    pub fn pad_mut(&mut self, on: &Surface) -> &mut Pad {
        match on {
            Surface::Board => &mut self.board.pad,
            Surface::Marks(_) => &mut self.marks.pad,
        }
    }

    fn pad_of(&self, on: &Surface) -> &Pad {
        match on {
            Surface::Board => &self.board.pad,
            Surface::Marks(_) => &self.marks.pad,
        }
    }

    fn sketch_mut(&mut self, on: &Surface) -> &mut room_core::sketch::Sketch {
        match on {
            Surface::Board => &mut self.board.sketch,
            Surface::Marks(who) => self.marks.sketches.entry(who.clone()).or_default(),
        }
    }

    pub fn strokes_of(&self, on: &Surface) -> Vec<Stroke> {
        match on {
            Surface::Board => self.board.sketch.strokes.clone(),
            Surface::Marks(who) => self.marks.sketches.get(who).map(|s| s.strokes.clone()).unwrap_or_default(),
        }
    }

    /// Sends a drawing message for the surface: the whiteboard's, or the
    /// marks on a shared screen, which name whose screen.
    pub fn send_drawing(&self, on: &Surface, mut msg: Value) {
        let Some(call) = self.call.clone() else { return };
        let topic = match on {
            Surface::Board => "wb",
            Surface::Marks(who) => {
                msg["sharer"] = Value::String(who.clone());
                "anno"
            }
        };
        room_core::rt::spawn(async move { call.send_peer(topic, &msg, true).await });
    }

    /// The tool bar: tools, colors, sizes, then `extras`.
    pub fn draw_tools(
        &self,
        p: &Palette,
        on: &Surface,
        colors: &[&'static str],
        extras: Vec<Stateful<Div>>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let pad = self.pad_of(on);
        let key = |what: &str, v: &str| {
            ElementId::Name(SharedString::from(format!(
                "{}-{what}-{v}",
                if *on == Surface::Board { "wb" } else { "an" }
            )))
        };
        let tools = TOOLS.iter().map(|(t, words)| {
            let (surface, t) = (on.clone(), *t);
            let glyph = match t {
                "hl" | "line" | "arrow" | "rect" | "ellipse" => format!("draw-{t}"),
                _ => t.to_owned(),
            };
            tip(tool_button(p, key("tool", t), icon(&glyph, 18., p.ink).into_any_element(), pad.tool == t), *words)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.pad_mut(&surface).tool = t;
                    cx.notify();
                }))
        });
        let swatches = colors.iter().map(|c| {
            let (surface, c) = (on.clone(), *c);
            let chosen = pad.color == c;
            div()
                .id(key("color", c))
                .flex_none()
                .size(px(22.))
                .mx(px(2.))
                .rounded_full()
                .bg(color(c))
                .border_2()
                .border_color(p.surface)
                .when(chosen, |d| d.shadow_md())
                .child(div().size_full().rounded_full().border_1().border_color(if chosen {
                    p.accent
                } else {
                    p.line_strong
                }))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.pad_mut(&surface).color = c;
                    cx.notify();
                }))
        });
        let sizes = SIZES.iter().map(|(v, words, dot)| {
            let (surface, v) = (on.clone(), *v);
            let mark = div().size(px(*dot)).rounded_full().bg(p.ink).into_any_element();
            tip(tool_button(p, key("size", v), mark, pad.size == v), *words).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.pad_mut(&surface).size = v;
                    cx.notify();
                },
            ))
        });
        // As the web's: too narrow a stage scrolls the bar sideways.
        div()
            .id(key("bar", "tools"))
            .max_w_full()
            .min_w_0()
            .overflow_x_scroll()
            .flex()
            .items_center()
            .gap(px(2.))
            .p(px(4.))
            .rounded(px(12.))
            .bg(p.surface)
            .border_1()
            .border_color(p.line)
            .shadow_lg()
            .child(group(p, true).children(tools))
            .child(group(p, false).children(swatches))
            .child(group(p, false).children(sizes))
            .child(group(p, false).children(extras))
    }

    /// A button for the tool bar's own end: undo, clear, close and so on.
    pub fn draw_extra(
        &self,
        p: &Palette,
        id: &'static str,
        glyph: &str,
        words: impl Into<SharedString>,
    ) -> Stateful<Div> {
        tip(tool_button(p, id, icon(glyph, 18., p.ink).into_any_element(), false), words.into())
    }

    // ———— the pad ————

    fn pad_down(&mut self, on: &Surface, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pt) = self.pad_of(on).at(at) else { return };
        let me = self.me.clone();
        match self.pad_of(on).tool {
            "text" => return self.place_text(on, pt, window, cx),
            "eraser" => self.erase_at(on, pt),
            "pen" | "hl" => {
                let s = self.pad_mut(on).stroke(&me, pt);
                let msg = self.sketch_mut(on).begin(s);
                self.send_drawing(on, msg);
            }
            _ => {
                let mut s = self.pad_mut(on).stroke(&me, pt);
                s.pts.push(pt);
                self.pad_mut(on).preview = Some(s);
            }
        }
        self.pad_mut(on).down = true;
        cx.notify();
    }

    fn erase_at(&mut self, on: &Surface, pt: [f32; 2]) {
        let ids = self.sketch_mut(on).under(pt);
        if !ids.is_empty()
            && let Some(msg) = self.sketch_mut(on).erase(&ids)
        {
            self.send_drawing(on, msg);
        }
    }

    fn pad_move(&mut self, on: &Surface, at: Point<Pixels>, cx: &mut Context<Self>) {
        if !self.pad_of(on).down {
            return;
        }
        let Some(pt) = self.pad_of(on).at(at) else { return };
        if self.pad_of(on).tool == "eraser" {
            self.erase_at(on, pt);
        } else if let Some(preview) = self.pad_mut(on).preview.as_mut() {
            preview.pts[1] = pt;
        } else {
            let sketch = self.sketch_mut(on);
            let last = sketch
                .live
                .clone()
                .and_then(|id| sketch.strokes.iter().find(|s| s.id == id))
                .and_then(|s| s.pts.last().copied());
            if last.is_some_and(|l| far(pt, l)) {
                self.sketch_mut(on).extend(pt);
                // The points go out in small batches, as the web's do.
                let due = self.pad_of(on).sent_at.is_none_or(|t| t.elapsed().as_millis() >= 40);
                if due && let Some(msg) = self.sketch_mut(on).flush() {
                    self.pad_mut(on).sent_at = Some(Instant::now());
                    self.send_drawing(on, msg);
                }
            }
        }
        cx.notify();
    }

    fn pad_up(&mut self, on: &Surface, cx: &mut Context<Self>) {
        if !self.pad_of(on).down {
            return;
        }
        self.pad_mut(on).down = false;
        if let Some(msg) = self.sketch_mut(on).finish() {
            self.send_drawing(on, msg);
        }
        if let Some(shape) = self.pad_mut(on).preview.take()
            && far(shape.pts[0], shape.pts[1])
        {
            let msg = self.sketch_mut(on).add(shape);
            self.send_drawing(on, msg);
        }
        cx.notify();
    }

    fn place_text(&mut self, on: &Surface, pt: [f32; 2], window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Text"));
        let surface = on.clone();
        self._subs.push(cx.subscribe(&input, move |this, _, ev: &InputEvent, cx| match ev {
            InputEvent::PressEnter { .. } | InputEvent::Blur => this.commit_text(&surface, true, cx),
            _ => {}
        }));
        input.update(cx, |i, cx| i.focus(window, cx));
        self.pad_mut(on).text = Some((pt, input));
        cx.notify();
    }

    fn commit_text(&mut self, on: &Surface, keep: bool, cx: &mut Context<Self>) {
        let Some((pt, input)) = self.pad_mut(on).text.take() else { return };
        let text: String = input.read(cx).value().trim().chars().take(300).collect();
        if keep && !text.is_empty() {
            let me = self.me.clone();
            let mut s = self.pad_mut(on).stroke(&me, pt);
            s.text = Some(text);
            let msg = self.sketch_mut(on).add(s);
            self.send_drawing(on, msg);
        }
        cx.notify();
    }

    /// The surface: everyone's strokes painted, the shape being dragged,
    /// text as text, and the pointer drawing when `can` says I may.
    pub fn draw_surface(&self, p: &Palette, on: &Surface, can: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let pad = self.pad_of(on);
        let mut strokes = self.strokes_of(on);
        strokes.extend(pad.preview.clone());
        let painted: Vec<Stroke> = strokes.clone();
        let bounds = pad.bounds.clone();
        let paint = canvas(
            move |b, _, _| {
                bounds.set(Some(b));
                b
            },
            move |b, _, window, _| {
                for s in &painted {
                    paint_stroke(s, b, window);
                }
            },
        )
        .absolute()
        .size_full();
        let size = pad.bounds.get().map_or((1., 1.), |b| (f32::from(b.size.width), f32::from(b.size.height)));
        let texts = strokes.iter().filter(|s| s.tool == "text").map(|s| {
            div()
                .absolute()
                .left(px(s.pts[0][0] * size.0))
                .top(px(s.pts[0][1] * size.1))
                .text_size(px((text_of(&s.size) * size.1).max(10.)))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color(&s.color))
                .whitespace_nowrap()
                .child(s.text.clone().unwrap_or_default())
        });
        let writing = pad.text.as_ref().map(|(pt, input)| {
            div()
                .absolute()
                .left(px(pt[0] * size.0))
                .top(px(pt[1] * size.1))
                .w(px(200.))
                .child(crate::ui::text_box(p, input))
        });
        let id = if *on == Surface::Board { "wb-surface" } else { "an-surface" };
        let (down, moved, up) = (on.clone(), on.clone(), on.clone());
        div().id(id).absolute().inset_0().child(paint).children(texts).children(writing).when(can, |d| {
            d.cursor_crosshair()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                        this.pad_down(&down, ev.position, window, cx)
                    }),
                )
                .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.pad_move(&moved, ev.position, cx)
                    }
                }))
                .on_mouse_up(MouseButton::Left, cx.listener(move |this, _: &MouseUpEvent, _, cx| this.pad_up(&up, cx)))
        })
    }
}
