//! The recording's picture, as the browser's (m-rec-canvas.js): 1280x720,
//! a shared screen filling most of it with faces beside; in speaker view
//! the speaker filling it with faces below; otherwise the gallery, up to
//! nine. A face is the person's video, or their initials, with their name.
//! Pictures are BGRA, so colors here are written blue first.

use std::collections::HashMap;
use std::sync::Arc;

use resvg::tiny_skia::{Color, FilterQuality, Paint, Pattern, Pixmap, PixmapRef, Rect, SpreadMode, Stroke, Transform};

use crate::frames::{Feed, Frame};

pub const WIDTH: u32 = 1280;
pub const HEIGHT: u32 = 720;

#[derive(Clone)]
pub struct Face {
    pub feed: Option<Arc<Feed>>,
    pub initials: String,
    pub name: String,
    pub speaking: bool,
    /// My own picture, which the self view keeps mirrored: turned back.
    pub mirrored: bool,
}

#[derive(Clone, Default)]
pub struct Scene {
    pub screen: Option<Arc<Feed>>,
    pub speaker_view: bool,
    /// The gallery in its order, the speaker first in speaker view.
    pub faces: Vec<Face>,
}

fn bgr(rgb: u32, alpha: f32) -> Color {
    let (r, g, b) = ((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);
    Color::from_rgba8(b, g, r, (alpha * 255.) as u8)
}

fn fill(px: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, color: Color) {
    let Some(rect) = Rect::from_xywh(x, y, w, h) else { return };
    let mut paint = Paint::default();
    paint.set_color(color);
    px.fill_rect(rect, &paint, Transform::identity(), None);
}

/// A picture into the box, cropped to fill it (cover) or whole (contain).
fn picture(px: &mut Pixmap, frame: &Frame, (x, y, w, h): (f32, f32, f32, f32), contain: bool, mirror: bool) {
    let Some(src) = PixmapRef::from_bytes(&frame.bgra, frame.width, frame.height) else { return };
    let (vw, vh) = (frame.width as f32, frame.height as f32);
    let scale = if contain { (w / vw).min(h / vh) } else { (w / vw).max(h / vh) };
    let (dw, dh) = (vw * scale, vh * scale);
    let (left, top) = (x + (w - dw) / 2., y + (h - dh) / 2.);
    let shader = Pattern::new(
        src,
        SpreadMode::Pad,
        FilterQuality::Bilinear,
        1.,
        if mirror {
            Transform::from_row(-scale, 0., 0., scale, left + dw, top)
        } else {
            Transform::from_row(scale, 0., 0., scale, left, top)
        },
    );
    let paint = Paint { shader, ..Default::default() };
    let Some(rect) = Rect::from_xywh(left.max(x), top.max(y), dw.min(w), dh.min(h)) else { return };
    px.fill_rect(rect, &paint, Transform::identity(), None);
}

/// Text drawn once and kept, keyed by its words and size.
pub struct Painter {
    fonts: Vec<Vec<u8>>,
    words: HashMap<(String, u32, bool), Option<Pixmap>>,
}

impl Painter {
    pub fn new(fonts: Vec<Vec<u8>>) -> Self {
        Painter { fonts, words: HashMap::new() }
    }

    fn text(&mut self, text: &str, size: u32, bold: bool) -> Option<&Pixmap> {
        if self.words.len() > 200 {
            self.words.clear();
        }
        let fonts = &self.fonts;
        self.words.entry((text.to_owned(), size, bold)).or_insert_with(|| render_text(fonts, text, size, bold)).as_ref()
    }

    fn stamp(
        &mut self,
        px: &mut Pixmap,
        text: &str,
        (size, bold): (u32, bool),
        (x, y): (f32, f32),
        centered: bool,
    ) -> f32 {
        let Some(t) = self.text(text, size, bold) else { return 0. };
        let (w, h) = (t.width() as f32, t.height() as f32);
        let (left, top) = if centered { (x - w / 2., y - h / 2.) } else { (x, y - h / 2.) };
        px.draw_pixmap(left as i32, top as i32, t.as_ref(), &Default::default(), Transform::identity(), None);
        w
    }

    fn face(&mut self, px: &mut Pixmap, face: &Face, frame: Option<&Frame>, (x, y, w, h): (f32, f32, f32, f32)) {
        fill(px, x, y, w, h, bgr(0x1C232B, 1.));
        match frame {
            Some(f) => picture(px, f, (x, y, w, h), false, face.mirrored),
            None => {
                let r = w.min(h) * 0.18;
                if let Some(circle) = resvg::tiny_skia::PathBuilder::from_circle(x + w / 2., y + h / 2., r) {
                    let mut paint = Paint::default();
                    paint.set_color(bgr(0x2F3843, 1.));
                    px.fill_path(&circle, &paint, Default::default(), Transform::identity(), None);
                }
                let initials = if face.initials.is_empty() { "?" } else { &face.initials };
                self.stamp(px, initials, ((r * 0.8).round() as u32, true), (x + w / 2., y + h / 2.), true);
            }
        }
        if face.speaking
            && let Some(rect) = Rect::from_xywh(x + 1.5, y + 1.5, w - 3., h - 3.)
        {
            let path = resvg::tiny_skia::PathBuilder::from_rect(rect);
            let mut paint = Paint::default();
            paint.set_color(bgr(0xF7DF1E, 1.));
            px.stroke_path(&path, &paint, &Stroke { width: 3., ..Default::default() }, Transform::identity(), None);
        }
        if !face.name.is_empty() {
            let size = (h / 14.).round().clamp(11., 18.);
            let tag_w = self.text(&face.name, size as u32, false).map_or(0., |t| t.width() as f32) + size;
            fill(px, x + 6., y + h - size * 2. - 6., tag_w, size * 2., bgr(0x000000, 0.62));
            self.stamp(px, &face.name, (size as u32, false), (x + 6. + size / 2., y + h - size - 6.), false);
        }
    }

    /// The grid of 16:9 cells with the largest cells for the faces, centered.
    fn grid(&mut self, px: &mut Pixmap, faces: &[(Face, Option<Arc<Frame>>)], x: f32, y: f32, w: f32, h: f32) {
        let (n, gap) = (faces.len(), 6.);
        let Some((cols, rows, cw)) = (1..=n)
            .map(|cols| {
                let rows = n.div_ceil(cols);
                let cw = ((w - gap * (cols - 1) as f32) / cols as f32)
                    .min((h - gap * (rows - 1) as f32) / rows as f32 * 16. / 9.);
                (cols, rows, cw)
            })
            .max_by(|a, b| a.2.total_cmp(&b.2))
        else {
            return;
        };
        let ch = cw * 9. / 16.;
        let left = x + (w - cols as f32 * cw - gap * (cols - 1) as f32) / 2.;
        let top = y + (h - rows as f32 * ch - gap * (rows - 1) as f32) / 2.;
        for (i, (face, frame)) in faces.iter().enumerate() {
            let (cx, cy) = (left + (i % cols) as f32 * (cw + gap), top + (i / cols) as f32 * (ch + gap));
            self.face(px, face, frame.as_deref(), (cx, cy, cw, ch));
        }
    }

    /// The whole picture, from the newest frame of each feed.
    pub fn draw(&mut self, px: &mut Pixmap, scene: &Scene, frames: &mut Frames) {
        px.fill(bgr(0x222226, 1.));
        let mut faces: Vec<(Face, Option<Arc<Frame>>)> =
            scene.faces.iter().map(|f| (f.clone(), f.feed.as_ref().and_then(|feed| frames.of(feed)))).collect();
        let (w, h) = (WIDTH as f32, HEIGHT as f32);
        if let Some(screen) = scene.screen.as_ref().and_then(|s| frames.of(s)) {
            picture(px, &screen, (0., 0., 1040., h), true, false);
            faces.truncate(6);
            let fh = (135f32).min((h - 6. * 7.) / faces.len().max(1) as f32);
            for (i, (face, frame)) in faces.iter().enumerate() {
                self.face(px, face, frame.as_deref(), (1046., 6. + i as f32 * (fh + 6.), 228., fh));
            }
        } else if scene.speaker_view && !faces.is_empty() {
            let strip: Vec<_> = faces.drain(1..).take(6).collect();
            let main_h = if strip.is_empty() { h } else { h - 150. };
            let (face, frame) = &faces[0];
            self.face(px, face, frame.as_deref(), (0., 0., w, main_h));
            for (i, (face, frame)) in strip.iter().enumerate() {
                self.face(px, face, frame.as_deref(), (6. + i as f32 * 212., main_h + 6., 206., 138.));
            }
        } else {
            faces.truncate(9);
            self.grid(px, &faces, 6., 6., w - 12., h - 12.);
        }
    }
}

fn render_text(fonts: &[Vec<u8>], text: &str, size: u32, bold: bool) -> Option<Pixmap> {
    let esc = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let weight = if bold { 700 } else { 600 };
    let (w, h) = ((text.chars().count() as u32 + 2) * size, size * 2);
    let svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}'><text x='0' y='{}' font-family='Inter' font-size='{size}' font-weight='{weight}' fill='#FFFFFF'>{esc}</text></svg>",
        size as f32 * 1.35
    );
    let mut options = resvg::usvg::Options::default();
    for font in fonts {
        options.fontdb_mut().load_font_data(font.clone());
    }
    let tree = resvg::usvg::Tree::from_str(&svg, &options).ok()?;
    let bounds = tree.root().abs_bounding_box();
    let (tw, th) = (bounds.right().ceil().max(1.) as u32, h);
    let mut px = Pixmap::new(tw, th)?;
    resvg::render(&tree, Transform::identity(), &mut px.as_mut());
    Some(px)
}

/// The newest picture of each feed, kept between draws so a feed that
/// sends nothing new still shows its last picture.
#[derive(Default)]
pub struct Frames {
    kept: HashMap<usize, Arc<Frame>>,
}

impl Frames {
    fn of(&mut self, feed: &Arc<Feed>) -> Option<Arc<Frame>> {
        let key = Arc::as_ptr(feed) as usize;
        if let Some(new) = feed.peek() {
            self.kept.insert(key, new);
        }
        self.kept.get(&key).cloned()
    }

    /// Forgets the feeds no longer in the scene.
    pub fn keep_only(&mut self, scene: &Scene) {
        let live: Vec<usize> = scene
            .faces
            .iter()
            .filter_map(|f| f.feed.as_ref())
            .chain(scene.screen.as_ref())
            .map(|f| Arc::as_ptr(f) as usize)
            .collect();
        self.kept.retain(|k, _| live.contains(k));
    }
}
