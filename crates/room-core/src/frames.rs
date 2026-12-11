//! A video's newest picture, handed from the thread that decodes or
//! captures it to the window that draws it. Only the newest frame is kept:
//! a slow window skips frames rather than falling behind. Pictures are BGRA,
//! the order GPUI draws, and no wider than they are ever shown.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use livekit::webrtc::native::yuv_helper;
use livekit::webrtc::video_frame::{I420Buffer, VideoBuffer};
use parking_lot::Mutex;

/// The widest picture kept for a tile; a shared screen keeps more.
pub const TILE_WIDTH: u32 = 960;
pub const SCREEN_WIDTH: u32 = 1920;

/// While a recording runs, every feed also keeps its newest picture for it
/// (record/scene.rs), as the window takes its own.
pub static TAP: AtomicBool = AtomicBool::new(false);

pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

#[derive(Default)]
pub struct Feed {
    newest: Mutex<Option<Frame>>,
    count: AtomicU64,
    tapped: Mutex<Option<Arc<Frame>>>,
}

impl Feed {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// How many frames have arrived: a window redraws when it changes.
    pub fn count(&self) -> u64 {
        self.count.load(Ordering::Acquire)
    }

    /// The newest frame, if one came since the last take.
    pub fn take(&self) -> Option<Frame> {
        self.newest.lock().take()
    }

    /// The newest frame for a recording, if one came since it last looked.
    pub fn peek(&self) -> Option<Arc<Frame>> {
        self.tapped.lock().take()
    }

    pub fn put(&self, frame: Frame) {
        if TAP.load(Ordering::Relaxed) {
            let copy = Frame { width: frame.width, height: frame.height, bgra: frame.bgra.clone() };
            *self.tapped.lock() = Some(Arc::new(copy));
        }
        *self.newest.lock() = Some(frame);
        self.count.fetch_add(1, Ordering::Release);
    }

    /// An I420 picture into the feed, scaled down to `widest`, and mirrored
    /// for a self view.
    pub fn put_i420(&self, buffer: &mut I420Buffer, widest: u32, mirror: bool) {
        let (w, h) = (buffer.width(), buffer.height());
        if w == 0 || h == 0 {
            return;
        }
        let scaled;
        let src: &I420Buffer = if w > widest {
            let nh = ((h as u64 * widest as u64 / w as u64) as i32).max(2) & !1;
            scaled = buffer.scale(widest as i32, nh);
            &scaled
        } else {
            buffer
        };
        let (fw, fh) = (src.width(), src.height());
        let (sy, su, sv) = src.strides();
        let (y, u, v) = src.data();
        let mut bgra = vec![0u8; (fw * fh * 4) as usize];
        // libyuv's "ARGB" is B, G, R, A in memory: GPUI's order.
        yuv_helper::i420_to_argb(y, sy, u, su, v, sv, &mut bgra, fw * 4, fw as i32, fh as i32);
        if mirror {
            flip(&mut bgra, fw as usize);
        }
        self.put(Frame { width: fw, height: fh, bgra });
    }
}

/// Each row of a BGRA picture reversed, left for right.
fn flip(bgra: &mut [u8], width: usize) {
    for row in bgra.chunks_exact_mut(width * 4) {
        for i in 0..width / 2 {
            let (a, b) = (i * 4, (width - 1 - i) * 4);
            for k in 0..4 {
                row.swap(a + k, b + k);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::flip;

    #[test]
    fn mirrors_rows() {
        let mut px = vec![1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3];
        flip(&mut px, 3);
        assert_eq!(px, vec![3, 3, 3, 3, 2, 2, 2, 2, 1, 1, 1, 1]);
    }
}
