//! The way in, as the web app plays it after a sign-in (signin-warp.js): a
//! tunnel walled with video tiles, some with a person in them, rushing past
//! faster and faster toward the light at its end, which then floods the
//! window. The web app draws it with a WebGL shader; GPUI runs no shaders of
//! an app's, so this is the same shader on the CPU, at a fraction of the
//! window's pixels (the tunnel is soft and moving), its rows shared between
//! threads, each frame handed to the window as a picture.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use room_core::frames::{Feed, Frame};

/// Whether a sign-in plays the way in; off for now, as on the web
/// (signin.js, WAY_IN).
pub const PLAYS: bool = false;
/// When the light floods the tunnel, when the window fades to the next
/// screen, and when the next screen shows, in seconds, as on the web.
pub const FLOOD_AT: f32 = 1.3;
pub const FADE_AT: f32 = 1.65;
pub const END: f32 = 2.05;
/// The share of the window's pixels drawn.
pub const SCALE: f32 = 0.4;

const TAU: f32 = std::f32::consts::TAU;
const COLS: f32 = 16.;
/// #1B2128, the tunnel's dark, and #29313B, a tile's picture.
const BASE: [f32; 3] = [0.106, 0.129, 0.157];
const TILE: [f32; 3] = [0.161, 0.192, 0.231];

pub struct Warp {
    pub started: Instant,
    pub feed: Arc<Feed>,
    stop: Arc<AtomicBool>,
}

impl Warp {
    pub fn elapsed(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }
}

impl Drop for Warp {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Starts drawing a `width` by `height` tunnel in `accent` (0..1 channels).
pub fn start(width: u32, height: u32, accent: [f32; 3]) -> Warp {
    let (feed, stop, started) = (Feed::new(), Arc::new(AtomicBool::new(false)), Instant::now());
    let (out, halt) = (feed.clone(), stop.clone());
    let (w, h) = (width.max(2), height.max(2));
    let _ = std::thread::Builder::new().name("room-warp".into()).spawn(move || {
        while !halt.load(Ordering::Relaxed) {
            let t = started.elapsed().as_secs_f32();
            if t > END + 0.2 {
                return;
            }
            let flood = if t > FLOOD_AT { ((t - FLOOD_AT) / 0.5).min(1.) } else { 0. };
            let begun = Instant::now();
            out.put(Frame { width: w, height: h, bgra: draw(w, h, t, flood, accent) });
            if let Some(rest) = Duration::from_millis(16).checked_sub(begun.elapsed()) {
                std::thread::sleep(rest);
            }
        }
    });
    Warp { started, feed, stop }
}

/// One frame, BGRA, its rows shared between the computer's cores.
fn draw(w: u32, h: u32, t: f32, flood: f32, accent: [f32; 3]) -> Vec<u8> {
    let mut out = vec![255u8; (w * h * 4) as usize];
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8);
    let rows_each = (h as usize).div_ceil(threads);
    std::thread::scope(|s| {
        for (part, chunk) in out.chunks_mut(rows_each * w as usize * 4).enumerate() {
            s.spawn(move || {
                for (i, px) in chunk.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let (x, y) = (i as u32 % w, (part * rows_each) as u32 + i as u32 / w);
                    // GL counts rows from the bottom.
                    let frag = [x as f32 + 0.5, (h - 1 - y) as f32 + 0.5];
                    let c = pixel(frag, [w as f32, h as f32], t, flood, accent);
                    px[0] = (c[2].clamp(0., 1.) * 255.) as u8;
                    px[1] = (c[1].clamp(0., 1.) * 255.) as u8;
                    px[2] = (c[0].clamp(0., 1.) * 255.) as u8;
                }
            });
        }
    });
    out
}

fn fract(v: f32) -> f32 {
    v - v.floor()
}

fn hash(p: [f32; 2]) -> f32 {
    fract((p[0] * 127.1 + p[1] * 311.7).sin() * 43758.547)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn fill(d: f32, soft: f32) -> f32 {
    1. - smoothstep(-soft, soft, d)
}

fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}

fn len(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

fn rounded_box(p: [f32; 2], size: [f32; 2], r: f32) -> f32 {
    let q = [p[0].abs() - size[0] + r, p[1].abs() - size[1] + r];
    len(q[0].max(0.), q[1].max(0.)) + q[0].max(q[1]).min(0.) - r
}

/// One tile of the gallery: a dark picture in an accent frame, and when its
/// camera is on, a person in the accent.
fn tile(f: [f32; 2], h: f32, accent: [f32; 3]) -> [f32; 3] {
    let frame = rounded_box(f, [0.42, 0.36], 0.1);
    let inside = fill(frame, 0.015);
    let edge = fill(frame.abs() - 0.012, 0.012);
    let on = if h >= 0.4 { 1. } else { 0. };
    let head = fill(len(f[0], f[1] - 0.06) - 0.1, 0.012);
    let body = fill(len(f[0], (f[1] + 0.32) * 1.6) - 0.24, 0.012);
    let col = mix(BASE, mix(BASE, TILE, 0.45 + 0.55 * on), inside);
    let col = mix(col, accent, head.max(body) * inside * on);
    mix(col, accent, edge)
}

fn tunnel(uv: [f32; 2], travel: f32, accent: [f32; 3]) -> [f32; 3] {
    let r = len(uv[0], uv[1]);
    let depth = 0.3 / r.max(0.001);
    let g = [uv[1].atan2(uv[0]) / TAU * COLS, (depth + travel) * 2.4];
    let id = [g[0].floor().rem_euclid(COLS), g[1].floor()];
    let far = 1. - smoothstep(3.5, 9., depth);
    if far <= 0. {
        return BASE;
    }
    mix(BASE, tile([fract(g[0]) - 0.5, fract(g[1]) - 0.5], hash(id), accent), far)
}

fn pixel(frag: [f32; 2], res: [f32; 2], t: f32, flood: f32, accent: [f32; 3]) -> [f32; 3] {
    let uv = [(frag[0] - 0.5 * res[0]) / res[1], (frag[1] - 0.5 * res[1]) / res[1]];
    let spin = 0.16 * t * t;
    let (s, c) = spin.sin_cos();
    let uv = [c * uv[0] + s * uv[1], -s * uv[0] + c * uv[1]];
    let travel = 0.6 * t + 0.5 * t * t * t;
    let split = 0.004 + 0.008 * t + 0.03 * flood;
    let at = |k: f32| tunnel([uv[0] * k, uv[1] * k], travel, accent);
    let col = [at(1. + split)[0], at(1.)[1], at(1. - split)[2]];
    // The light at the end of the tunnel, growing, then flooding everything.
    let r = len(uv[0], uv[1]);
    let flooding = if flood > 0.001 { fill(r - flood * 1.4, 0.04) } else { 0. };
    let light = fill(r - (0.05 + 0.11 * t), 0.02).max(flooding);
    mix(col, accent, light)
}

#[cfg(test)]
mod tests {
    use super::draw;

    #[test]
    fn the_light_floods_the_tunnel() {
        let accent = [0.97, 0.87, 0.12];
        let early = draw(40, 30, 0.1, 0., accent);
        let flooded = draw(40, 30, 1.9, 1., accent);
        let center = (15 * 40 + 20) * 4;
        // The middle is the light from the start; every corner is lit once flooded.
        assert!(early[center + 2] > 200);
        assert!(flooded[2] > 200 && flooded[flooded.len() - 2] > 200);
    }
}
