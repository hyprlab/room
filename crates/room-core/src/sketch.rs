//! Drawing shared between computers, as the web app's m-draw.js and
//! m-sketch.js: a stroke (pen, highlighter, line, arrow, rectangle,
//! ellipse, text), the sketch that keeps everyone's strokes in step by
//! small messages, the eraser's hit test, and the whole drawing as SVG
//! (for saving it as a picture). Coordinates are fractions of the surface
//! (0 to 1), so every screen size draws the same; the messages are the web
//! app's, so a browser and this app draw on one board.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const COLORS: [&str; 6] = ["#111111", "#E5484D", "#F5A524", "#30A46C", "#3E63DD", "#8E4EC6"];
/// Annotation's colors, which a dark screen needs.
pub const MARK_COLORS: [&str; 6] = ["#E5484D", "#F5A524", "#30A46C", "#3E63DD", "#FFFFFF", "#111111"];
/// Characters a message may hold, well under LiveKit's packet size.
const LIMIT: usize = 12000;

/// A line's width, as a fraction of the surface's width.
pub fn width_of(size: &str) -> f32 {
    match size {
        "s" => 0.003,
        "l" => 0.012,
        _ => 0.006,
    }
}

/// Text's height, as a fraction of the surface's height.
pub fn text_of(size: &str) -> f32 {
    match size {
        "s" => 0.03,
        "l" => 0.07,
        _ => 0.045,
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub id: String,
    #[serde(default)]
    pub by: String,
    pub tool: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub size: String,
    pub pts: Vec<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

fn round(v: f32) -> f32 {
    (v.clamp(0., 1.) * 10000.).round() / 10000.
}

pub fn point(x: f32, y: f32) -> [f32; 2] {
    [round(x), round(y)]
}

impl Stroke {
    /// A new stroke of mine, with an id no one else's shares.
    pub fn new(me: &str, tool: &str, color: &str, size: &str, at: [f32; 2], n: u64) -> Stroke {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        Stroke {
            id: format!("{me}-{now:x}-{n}"),
            by: me.to_owned(),
            tool: tool.to_owned(),
            color: color.to_owned(),
            size: size.to_owned(),
            pts: vec![at],
            text: None,
        }
    }

    /// The corners of a shape, as x, y, width and height.
    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        let (a, b) = (self.pts[0], *self.pts.last().unwrap_or(&self.pts[0]));
        (a[0].min(b[0]), a[1].min(b[1]), (a[0] - b[0]).abs(), (a[1] - b[1]).abs())
    }

    /// What the eraser runs along: the stroke's own points, or its shape's.
    fn outline(&self) -> Vec<[f32; 2]> {
        let (a, b) = (self.pts[0], *self.pts.last().unwrap_or(&self.pts[0]));
        let (x, y, w, h) = self.bounds();
        match self.tool.as_str() {
            "pen" | "hl" => self.pts.clone(),
            "line" | "arrow" => vec![a, b],
            "text" => {
                let size = text_of(&self.size);
                let tw = self.text.as_deref().unwrap_or("").chars().count() as f32 * size * 0.33;
                let (x, y, w, h) = (a[0], a[1], tw, size * 0.6);
                vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h], [x, y]]
            }
            "ellipse" => (0..25)
                .map(|i| {
                    let t = i as f32 / 24. * std::f32::consts::TAU;
                    [x + w / 2. + t.cos() * w / 2., y + h / 2. + t.sin() * h / 2.]
                })
                .collect(),
            _ => vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h], [x, y]],
        }
    }

    /// Whether the eraser at `p`, `r` across, touches this stroke.
    pub fn hits(&self, p: [f32; 2], r: f32) -> bool {
        let pts = self.outline();
        if pts.len() == 1 {
            return near(p, pts[0], pts[0], r);
        }
        pts.windows(2).any(|w| near(p, w[0], w[1], r))
    }
}

fn near(p: [f32; 2], a: [f32; 2], b: [f32; 2], r: f32) -> bool {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx * dx + dy * dy;
    let t = if len > 0. { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len).clamp(0., 1.) } else { 0. };
    let (x, y) = (a[0] + t * dx - p[0], a[1] + t * dy - p[1]);
    x * x + y * y < r * r
}

/// A stroke small enough for one message: a long one loses every other point.
pub fn slim(mut s: Stroke) -> Stroke {
    while serde_json::to_string(&s).map_or(0, |t| t.len()) > LIMIT && s.pts.len() > 2 {
        let last = s.pts.len() - 1;
        s.pts = s.pts.iter().enumerate().filter(|(i, _)| i % 2 == 0 || *i == last).map(|(_, p)| *p).collect();
    }
    s
}

/// Strokes in groups that each fit in one message.
pub fn chunks(strokes: &[Stroke]) -> Vec<Vec<Stroke>> {
    let mut out: Vec<Vec<Stroke>> = vec![Vec::new()];
    let mut size = 0;
    for s in strokes.iter().cloned().map(slim) {
        let n = serde_json::to_string(&s).map_or(0, |t| t.len());
        if size + n > LIMIT && !out.last().is_some_and(Vec::is_empty) {
            out.push(Vec::new());
            size = 0;
        }
        out.last_mut().expect("a group").push(s);
        size += n;
    }
    out
}

/// One of my own changes, to undo.
#[derive(Clone, Debug)]
enum Change {
    Added(Vec<String>),
    Erased(Vec<Stroke>),
}

/// The strokes on one surface (the whiteboard, or the marks on one shared
/// screen), changed by my drawing, which answers the messages to send, and
/// by others' messages.
#[derive(Clone, Debug, Default)]
pub struct Sketch {
    pub strokes: Vec<Stroke>,
    history: Vec<Change>,
    /// The pen stroke being drawn, and its points not yet sent.
    pub live: Option<String>,
    pending: Vec<[f32; 2]>,
}

impl Sketch {
    fn find(&mut self, id: &str) -> Option<&mut Stroke> {
        self.strokes.iter_mut().find(|s| s.id == id)
    }

    fn remove(&mut self, ids: &[String]) -> Vec<Stroke> {
        let (gone, kept): (Vec<Stroke>, Vec<Stroke>) = self.strokes.drain(..).partition(|s| ids.contains(&s.id));
        self.strokes = kept;
        gone
    }

    fn put(&mut self, s: Stroke) {
        if !s.id.is_empty() && !self.strokes.iter().any(|x| x.id == s.id) {
            self.strokes.push(s);
        }
    }

    /// Someone else's message; false when it isn't a drawing message.
    pub fn apply(&mut self, msg: &Value) -> bool {
        let stroke = || msg.get("s").and_then(|s| serde_json::from_value::<Stroke>(s.clone()).ok());
        match msg.get("type").and_then(Value::as_str).unwrap_or("") {
            "begin" | "add" => {
                if let Some(s) = stroke() {
                    self.put(s);
                }
            }
            "pts" => {
                let id = msg.get("id").and_then(Value::as_str).unwrap_or("");
                let pts: Vec<[f32; 2]> =
                    msg.get("pts").and_then(|p| serde_json::from_value(p.clone()).ok()).unwrap_or_default();
                if let Some(s) = self.find(id) {
                    s.pts.extend(pts);
                }
            }
            "erase" => {
                let ids: Vec<String> =
                    msg.get("ids").and_then(|p| serde_json::from_value(p.clone()).ok()).unwrap_or_default();
                self.remove(&ids);
            }
            "clear" => self.strokes.clear(),
            _ => return false,
        }
        true
    }

    /// The pen's points not sent yet, as a message.
    pub fn flush(&mut self) -> Option<Value> {
        let id = self.live.clone()?;
        if self.pending.is_empty() {
            return None;
        }
        Some(json!({"type": "pts", "id": id, "pts": std::mem::take(&mut self.pending)}))
    }

    pub fn begin(&mut self, s: Stroke) -> Value {
        self.history.push(Change::Added(vec![s.id.clone()]));
        self.live = Some(s.id.clone());
        let msg = json!({"type": "begin", "s": s});
        self.strokes.push(s);
        msg
    }

    pub fn extend(&mut self, pt: [f32; 2]) {
        let Some(id) = self.live.clone() else { return };
        if let Some(s) = self.find(&id) {
            s.pts.push(pt);
            self.pending.push(pt);
        }
    }

    pub fn finish(&mut self) -> Option<Value> {
        let msg = self.flush();
        self.live = None;
        msg
    }

    pub fn add(&mut self, s: Stroke) -> Value {
        self.history.push(Change::Added(vec![s.id.clone()]));
        self.strokes.push(s.clone());
        json!({"type": "add", "s": slim(s)})
    }

    fn erase_ids(&mut self, ids: &[String], remember: bool) -> Option<Value> {
        let gone = self.remove(ids);
        if gone.is_empty() {
            return None;
        }
        let ids: Vec<String> = gone.iter().map(|s| s.id.clone()).collect();
        if remember {
            self.history.push(Change::Erased(gone));
        }
        Some(json!({"type": "erase", "ids": ids}))
    }

    pub fn erase(&mut self, ids: &[String]) -> Option<Value> {
        self.erase_ids(ids, true)
    }

    /// The strokes the eraser at `p` touches.
    pub fn under(&self, p: [f32; 2]) -> Vec<String> {
        self.strokes.iter().filter(|s| s.hits(p, 0.012)).map(|s| s.id.clone()).collect()
    }

    /// My last change undone: the messages that undo it.
    pub fn undo(&mut self) -> Vec<Value> {
        match self.history.pop() {
            Some(Change::Added(ids)) => self.erase_ids(&ids, false).into_iter().collect(),
            Some(Change::Erased(strokes)) => strokes
                .into_iter()
                .map(|s| {
                    self.put(s.clone());
                    json!({"type": "add", "s": slim(s)})
                })
                .collect(),
            None => Vec::new(),
        }
    }

    /// Everything (everyone's), or with `mine_only` what `me` drew.
    pub fn clear(&mut self, mine_only: Option<&str>) -> Option<Value> {
        if let Some(me) = mine_only {
            let ids: Vec<String> = self.strokes.iter().filter(|s| s.by == me).map(|s| s.id.clone()).collect();
            return self.erase_ids(&ids, true);
        }
        self.strokes.clear();
        self.history.clear();
        Some(json!({"type": "clear"}))
    }

    pub fn load(&mut self, strokes: Vec<Stroke>, append: bool) {
        if !append {
            self.strokes.clear();
        }
        for s in strokes {
            self.put(s);
        }
    }

    pub fn reset(&mut self) {
        *self = Sketch::default();
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// One stroke as SVG, `w` by `h`.
fn stroke_svg(s: &Stroke, w: f32, h: f32) -> String {
    let lw = (width_of(&s.size) * w * if s.tool == "hl" { 4. } else { 1. }).max(1.);
    let alpha = if s.tool == "hl" { 0.35 } else { 1. };
    let style = format!(
        r#"fill="none" stroke="{}" stroke-width="{lw}" stroke-linecap="round" stroke-linejoin="round" opacity="{alpha}""#,
        s.color
    );
    let at = |p: [f32; 2]| (p[0] * w, p[1] * h);
    let (a, b) = (at(s.pts[0]), at(*s.pts.last().unwrap_or(&s.pts[0])));
    match s.tool.as_str() {
        "pen" | "hl" => {
            let mut d = format!("M{} {}", a.0, a.1);
            for p in &s.pts[1..] {
                let p = at(*p);
                d.push_str(&format!(" L{} {}", p.0, p.1));
            }
            format!(r#"<path d="{d}" {style}/>"#)
        }
        "line" => format!(r#"<path d="M{} {} L{} {}" {style}/>"#, a.0, a.1, b.0, b.1),
        "arrow" => {
            let angle = (b.1 - a.1).atan2(b.0 - a.0);
            let head = (lw * 4.).max(10.);
            let wing = |t: f32| (b.0 - head * (angle + t).cos(), b.1 - head * (angle + t).sin());
            let (l, r) = (wing(-0.45), wing(0.45));
            format!(
                r#"<path d="M{} {} L{} {} M{} {} L{} {} L{} {}" {style}/>"#,
                a.0, a.1, b.0, b.1, l.0, l.1, b.0, b.1, r.0, r.1
            )
        }
        "rect" | "ellipse" => {
            let (x, y, bw, bh) = s.bounds();
            if s.tool == "rect" {
                format!(r#"<rect x="{}" y="{}" width="{}" height="{}" {style}/>"#, x * w, y * h, bw * w, bh * h)
            } else {
                format!(
                    r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" {style}/>"#,
                    (x + bw / 2.) * w,
                    (y + bh / 2.) * h,
                    bw * w / 2.,
                    bh * h / 2.
                )
            }
        }
        "text" => {
            let size = (text_of(&s.size) * h).max(10.);
            format!(
                r#"<text x="{}" y="{}" font-family="Inter" font-weight="600" font-size="{size}" fill="{}" dominant-baseline="hanging">{}</text>"#,
                a.0,
                a.1,
                s.color,
                escape(s.text.as_deref().unwrap_or(""))
            )
        }
        _ => String::new(),
    }
}

/// The drawing as an SVG picture, `w` by `h`, on `background`.
pub fn to_svg(strokes: &[Stroke], w: f32, h: f32, background: &str) -> String {
    let body: String = strokes.iter().filter(|s| !s.pts.is_empty()).map(|s| stroke_svg(s, w, h)).collect();
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><rect width="{w}" height="{h}" fill="{background}"/>{body}</svg>"#
    )
}

/// The drawing as a PNG, 1920 by 1080 on white, as the web app saves it;
/// text in `font` (Inter).
pub fn to_png(strokes: &[Stroke], font: &[u8]) -> Option<Vec<u8>> {
    let svg = to_svg(strokes, 1920., 1080., "#FFFFFF");
    let mut options = resvg::usvg::Options::default();
    options.fontdb_mut().load_font_data(font.to_vec());
    let tree = resvg::usvg::Tree::from_str(&svg, &options).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(1920, 1080)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::identity(), &mut pixmap.as_mut());
    pixmap.encode_png().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pen(id: &str, pts: Vec<[f32; 2]>) -> Stroke {
        Stroke {
            id: id.into(),
            by: "me".into(),
            tool: "pen".into(),
            color: "#111111".into(),
            size: "m".into(),
            pts,
            text: None,
        }
    }

    #[test]
    fn a_web_message_draws_here() {
        let mut sk = Sketch::default();
        let msg = json!({"type": "begin", "s": {"id": "a-1", "by": "a", "tool": "pen", "color": "#111111", "size": "m", "pts": [[0.1, 0.1]]}});
        assert!(sk.apply(&msg));
        sk.apply(&json!({"type": "pts", "id": "a-1", "pts": [[0.2, 0.2], [0.3, 0.3]]}));
        assert_eq!(sk.strokes[0].pts.len(), 3);
        sk.apply(&json!({"type": "erase", "ids": ["a-1"]}));
        assert!(sk.strokes.is_empty());
        assert!(!sk.apply(&json!({"type": "sync-req"})));
    }

    #[test]
    fn undo_takes_back_my_last_change() {
        let mut sk = Sketch::default();
        sk.add(pen("x", vec![[0.1, 0.1], [0.5, 0.5]]));
        let ids = sk.under([0.3, 0.3]);
        assert_eq!(ids, vec!["x".to_string()]);
        sk.erase(&ids);
        assert!(sk.strokes.is_empty());
        assert_eq!(sk.undo().len(), 1);
        assert_eq!(sk.strokes.len(), 1);
        assert_eq!(sk.undo()[0]["type"], "erase");
        assert!(sk.strokes.is_empty());
    }

    #[test]
    fn long_strokes_travel_in_pieces() {
        let long = pen("l", (0..4000).map(|i| [i as f32 / 4000., 0.5]).collect());
        assert!(serde_json::to_string(&slim(long.clone())).unwrap().len() <= LIMIT);
        let many: Vec<Stroke> =
            (0..40).map(|i| pen(&i.to_string(), (0..200).map(|j| [j as f32 / 200., 0.5]).collect())).collect();
        assert!(chunks(&many).len() > 1);
    }

    #[test]
    fn the_drawing_saves_as_a_picture() {
        let svg = to_svg(&[pen("p", vec![[0., 0.], [1., 1.]])], 100., 50., "#FFFFFF");
        assert!(svg.contains("<path") && svg.contains("L100 50"));
        assert!(to_png(&[pen("p", vec![[0., 0.], [1., 1.]])], &[]).is_some());
    }
}
