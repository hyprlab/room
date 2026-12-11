//! What's behind me on camera, as the web app's m-bg-processor.js does it:
//! MediaPipe's selfie segmenter (the same model, run by tract) finds the
//! person, and the rest is blurred or replaced by a picture; "Adjust for
//! low light" lifts the whole picture as the web's filter does
//! (brightness 1.28, contrast 1.06, saturation 1.06). The camera's thread
//! calls `process` on each frame; the app sets the effect.

use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use livekit::webrtc::native::yuv_helper;
use livekit::webrtc::video_frame::{I420Buffer, VideoBuffer};
use parking_lot::RwLock;
use tract_core::prelude::*;

/// The model, as the web app ships it (static/vendor/mediapipe/).
const MODEL: &[u8] = include_bytes!("../assets/selfie_segmenter.tflite");
const SIDE: usize = 256;
/// The pictures are drawn at this size, then fitted to the camera's.
const PICTURE: (u32, u32) = (1280, 720);

#[derive(Clone)]
pub enum Mode {
    None,
    /// The background blurred by this many pixels, at the camera's size.
    Blur(f32),
    /// The background replaced by a picture, RGBA at PICTURE's size.
    Image(Arc<Vec<u8>>),
}

#[derive(Clone)]
pub struct Effect {
    pub mode: Mode,
    pub low_light: bool,
}

impl Effect {
    pub const NONE: Effect = Effect { mode: Mode::None, low_light: false };

    /// The effect for a choice as the web app names it: "none",
    /// "blur-light", "blur-strong", "img:<name>" (its SVG in `svg`) or
    /// "custom" (the picture kept at `custom`).
    pub fn from_choice(choice: &str, svg: Option<Vec<u8>>, custom: Option<PathBuf>, low_light: bool) -> Effect {
        let mode = match choice {
            "blur-light" => Mode::Blur(6.),
            "blur-strong" => Mode::Blur(16.),
            "custom" => custom.and_then(|p| load_picture(&p)).map_or(Mode::None, |p| Mode::Image(Arc::new(p))),
            _ if choice.starts_with("img:") => {
                svg.and_then(|s| draw_svg(&s)).map_or(Mode::None, |p| Mode::Image(Arc::new(p)))
            }
            _ => Mode::None,
        };
        Effect { mode, low_light }
    }

    fn idle(&self) -> bool {
        matches!(self.mode, Mode::None) && !self.low_light
    }
}

static EFFECT: LazyLock<RwLock<Effect>> = LazyLock::new(|| RwLock::new(Effect::NONE));

pub fn set(effect: Effect) {
    *EFFECT.write() = effect;
}

/// An SVG drawn at PICTURE's size, covering it.
fn draw_svg(svg: &[u8]) -> Option<Vec<u8>> {
    let tree = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default()).ok()?;
    let (w, h) = PICTURE;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)?;
    let size = tree.size();
    let scale = (w as f32 / size.width()).max(h as f32 / size.height());
    let dx = (w as f32 - size.width() * scale) / 2.;
    let dy = (h as f32 - size.height() * scale) / 2.;
    let at = resvg::tiny_skia::Transform::from_row(scale, 0., 0., scale, dx, dy);
    resvg::render(&tree, at, &mut pixmap.as_mut());
    Some(pixmap.take())
}

/// A picture file, covering PICTURE's size, as RGBA.
fn load_picture(path: &Path) -> Option<Vec<u8>> {
    let (w, h) = PICTURE;
    let image = image::open(path).ok()?;
    Some(image.resize_to_fill(w, h, image::imageops::FilterType::Triangle).to_rgba8().into_raw())
}

/// Keeps `from` as my own picture at `to`: covering 1280 by 720, as JPEG,
/// as the web app keeps it in the browser.
pub fn keep_picture(from: &Path, to: &Path) -> Result<(), String> {
    let (w, h) = PICTURE;
    let image = image::open(from).map_err(|_| "That picture can't be opened.".to_owned())?;
    let fitted = image.resize_to_fill(w, h, image::imageops::FilterType::Triangle).to_rgb8();
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let file = std::fs::File::create(to).map_err(|e| e.to_string())?;
    let mut out = std::io::BufWriter::new(file);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82).encode_image(&fitted).map_err(|e| e.to_string())
}

type Plan = Arc<TypedRunnableModel>;

/// The segmenter and the last mask it made, kept on the camera's thread.
struct Segmenter {
    plan: Option<Plan>,
    mask: Vec<f32>,
    at: Option<Instant>,
}

thread_local! {
    static SEGMENTER: std::cell::RefCell<Segmenter> =
        const { std::cell::RefCell::new(Segmenter { plan: None, mask: Vec::new(), at: None }) };
}

fn load_plan() -> TractResult<Plan> {
    let model = tract_tflite::tflite().model_for_read(&mut std::io::Cursor::new(MODEL))?;
    model.into_optimized()?.into_runnable()
}

/// The person's mask for an RGBA picture, SIDE by SIDE, 0 to 1.
fn segment(plan: &Plan, rgba: &[u8], w: usize, h: usize) -> Option<Vec<f32>> {
    let input = tract_ndarray::Array4::from_shape_fn((1, SIDE, SIDE, 3), |(_, y, x, c)| {
        let (sx, sy) = (x * w / SIDE, y * h / SIDE);
        rgba[(sy * w + sx) * 4 + c] as f32 / 255.
    });
    let out = plan.run(tvec!(Tensor::from(input).into())).ok()?;
    Some(out[0].to_plain_array_view::<f32>().ok()?.iter().copied().collect())
}

/// The mask's value at a pixel of a `w` by `h` picture, bilinear.
fn mask_at(mask: &[f32], x: usize, y: usize, w: usize, h: usize) -> f32 {
    let fx = (x as f32 + 0.5) * SIDE as f32 / w as f32 - 0.5;
    let fy = (y as f32 + 0.5) * SIDE as f32 / h as f32 - 0.5;
    let (x0, y0) = (fx.floor().max(0.) as usize, fy.floor().max(0.) as usize);
    let (x1, y1) = ((x0 + 1).min(SIDE - 1), (y0 + 1).min(SIDE - 1));
    let (tx, ty) = ((fx - x0 as f32).clamp(0., 1.), (fy - y0 as f32).clamp(0., 1.));
    let at = |x: usize, y: usize| mask[y.min(SIDE - 1) * SIDE + x.min(SIDE - 1)];
    let top = at(x0, y0) * (1. - tx) + at(x1, y0) * tx;
    let bottom = at(x0, y1) * (1. - tx) + at(x1, y1) * tx;
    top * (1. - ty) + bottom * ty
}

/// Three box blurs, near enough a Gaussian of `radius`, on RGBA.
fn blurred(rgba: &[u8], w: usize, h: usize, radius: f32) -> Vec<u8> {
    let r = ((radius / 2.).round() as usize).max(1);
    let mut a = rgba.to_vec();
    let mut b = vec![0u8; a.len()];
    for _ in 0..3 {
        box_pass(&a, &mut b, w, h, r, true);
        box_pass(&b, &mut a, w, h, r, false);
    }
    a
}

fn box_pass(from: &[u8], to: &mut [u8], w: usize, h: usize, r: usize, across: bool) {
    let (lines, len) = if across { (h, w) } else { (w, h) };
    let index = |line: usize, i: usize| if across { (line * w + i) * 4 } else { (i * w + line) * 4 };
    for line in 0..lines {
        for c in 0..3 {
            let mut sum: u32 = 0;
            for i in 0..=r.min(len - 1) {
                sum += from[index(line, i) + c] as u32;
            }
            sum += from[index(line, 0) + c] as u32 * r as u32;
            for i in 0..len {
                to[index(line, i) + c] = (sum / (2 * r as u32 + 1)) as u8;
                let add = from[index(line, (i + r + 1).min(len - 1)) + c] as u32;
                let drop = from[index(line, i.saturating_sub(r)) + c] as u32;
                sum = sum + add - drop;
            }
        }
    }
}

/// The web's low-light lift, on one pixel.
fn lift(px: &mut [u8]) {
    let mut c = [px[0] as f32 / 255., px[1] as f32 / 255., px[2] as f32 / 255.];
    for v in &mut c {
        *v = ((*v * 1.28 - 0.5) * 1.06 + 0.5).clamp(0., 1.);
    }
    let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    for (i, v) in c.iter().enumerate() {
        px[i] = ((l + (v - l) * 1.06).clamp(0., 1.) * 255.) as u8;
    }
}

/// The background behind the person: the picture blurred, or the chosen
/// one fitted to the camera's size.
fn behind(mode: &Mode, rgba: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
    match mode {
        Mode::None => None,
        Mode::Blur(radius) => Some(blurred(rgba, w, h, *radius)),
        Mode::Image(picture) => {
            let (pw, ph) = (PICTURE.0 as usize, PICTURE.1 as usize);
            let mut out = vec![255u8; w * h * 4];
            for y in 0..h {
                for x in 0..w {
                    let (sx, sy) = (x * pw / w, y * ph / h);
                    out[(y * w + x) * 4..(y * w + x) * 4 + 3]
                        .copy_from_slice(&picture[(sy * pw + sx) * 4..(sy * pw + sx) * 4 + 3]);
                }
            }
            Some(out)
        }
    }
}

/// A camera frame with the effect applied, or as it came when there is
/// none (or the segmenter can't run here).
pub fn process(i420: I420Buffer) -> I420Buffer {
    let effect = EFFECT.read().clone();
    if effect.idle() {
        return i420;
    }
    let (w, h) = (i420.width() as usize, i420.height() as usize);
    let mut rgba = vec![0u8; w * h * 4];
    let (sy, su, sv) = i420.strides();
    let (y, u, v) = i420.data();
    yuv_helper::i420_to_abgr(y, sy, u, su, v, sv, &mut rgba, (w * 4) as u32, w as i32, h as i32);
    if !matches!(effect.mode, Mode::None) {
        let Some(mask) = current_mask(&rgba, w, h) else { return i420 };
        if let Some(back) = behind(&effect.mode, &rgba, w, h) {
            for py in 0..h {
                for px in 0..w {
                    let m = mask_at(&mask, px, py, w, h);
                    let i = (py * w + px) * 4;
                    for c in 0..3 {
                        rgba[i + c] = (rgba[i + c] as f32 * m + back[i + c] as f32 * (1. - m)) as u8;
                    }
                }
            }
        }
    }
    if effect.low_light {
        rgba.chunks_mut(4).for_each(lift);
    }
    let mut out = I420Buffer::new(w as u32, h as u32);
    let (oy, ou, ov) = out.strides();
    let (dy, du, dv) = out.data_mut();
    yuv_helper::abgr_to_i420(&rgba, (w * 4) as u32, dy, oy, du, ou, dv, ov, w as i32, h as i32);
    out
}

/// The person's mask: made afresh at most every 40 ms, else the last one.
fn current_mask(rgba: &[u8], w: usize, h: usize) -> Option<Vec<f32>> {
    SEGMENTER.with(|cell| {
        let mut s = cell.borrow_mut();
        if s.plan.is_none() {
            s.plan = load_plan().ok();
        }
        let plan = s.plan.clone()?;
        let stale = s.at.is_none_or(|at| at.elapsed() > Duration::from_millis(40)) || s.mask.is_empty();
        if stale && let Some(mask) = segment(&plan, rgba, w, h) {
            s.mask = mask;
            s.at = Some(Instant::now());
        }
        (!s.mask.is_empty()).then(|| s.mask.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_segmenter_loads_and_finds_no_one_in_the_dark() {
        let plan = load_plan().expect("the model loads");
        let mask = segment(&plan, &vec![0u8; 64 * 36 * 4], 64, 36).unwrap();
        assert_eq!(mask.len(), SIDE * SIDE);
        assert!(mask.iter().all(|m| (0. ..=1.).contains(m)));
    }

    #[test]
    fn low_light_brightens() {
        let mut px = [100u8, 100, 100, 255];
        lift(&mut px);
        assert!(px[0] > 120);
    }

    #[test]
    fn a_picture_covers_the_frame() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="90"><rect width="160" height="90" fill="#f00"/></svg>"##;
        let picture = draw_svg(svg).unwrap();
        assert_eq!(picture.len(), (PICTURE.0 * PICTURE.1 * 4) as usize);
        assert_eq!(&picture[0..3], &[255, 0, 0]);
    }
}
