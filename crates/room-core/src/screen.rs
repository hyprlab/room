//! Sharing the screen: WebRTC's desktop capturer, which on Wayland asks the
//! desktop (xdg-desktop-portal) which screen or window to share, and on X11
//! takes the first screen. Frames go to a screencast video source at up to
//! 15 a second, as the web app shares; in a theater at up to 60.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use livekit::webrtc::desktop_capturer::{
    CaptureError, DesktopCaptureSourceType, DesktopCapturer, DesktopCapturerOptions, DesktopFrame,
};
use livekit::webrtc::native::yuv_helper;
use livekit::webrtc::video_frame::{I420Buffer, VideoFrame, VideoRotation};
use livekit::webrtc::video_source::VideoResolution;
use livekit::webrtc::video_source::native::NativeVideoSource;

use crate::frames::{Feed, SCREEN_WIDTH, TAP};

/// A running share; dropping it stops the capture.
pub struct Share {
    source: NativeVideoSource,
    stop: Arc<AtomicBool>,
    /// Set when the capture ended on its own: the picker was cancelled or
    /// the shared window closed.
    pub ended: Arc<AtomicBool>,
    /// My screen's picture, for a recording only (record/scene.rs): the
    /// window never shows a screen to itself.
    pub picture: Arc<Feed>,
}

impl Share {
    pub fn source(&self) -> NativeVideoSource {
        self.source.clone()
    }
}

impl Drop for Share {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub fn start(fps: u32) -> Share {
    let _runtime = crate::rt::runtime().enter();
    let source = NativeVideoSource::new(VideoResolution { width: 1920, height: 1080 }, true);
    let (stop, ended) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let picture = Feed::new();
    let (s, st, en, pic) = (source.clone(), stop.clone(), ended.clone(), picture.clone());
    let every = Duration::from_millis(1000 / fps.clamp(1, 60) as u64);
    let _ = std::thread::Builder::new().name("room-screen".into()).spawn(move || run(s, st, en, pic, every));
    Share { source, stop, ended, picture }
}

fn run(source: NativeVideoSource, stop: Arc<AtomicBool>, ended: Arc<AtomicBool>, picture: Arc<Feed>, every: Duration) {
    let wayland = std::env::var("WAYLAND_DISPLAY").is_ok_and(|v| !v.is_empty());
    #[cfg(target_os = "linux")]
    let kind = if wayland { DesktopCaptureSourceType::Generic } else { DesktopCaptureSourceType::Screen };
    #[cfg(not(target_os = "linux"))]
    let kind = DesktopCaptureSourceType::Screen;
    let mut options = DesktopCapturerOptions::new(kind);
    options.set_include_cursor(true);
    let Some(mut capturer) = DesktopCapturer::new(options) else {
        ended.store(true, Ordering::Relaxed);
        return;
    };
    let chosen = if wayland { None } else { capturer.get_source_list().into_iter().next() };
    let started = Instant::now();
    let (on_frame, gone) = (source.clone(), ended.clone());
    capturer.start_capture(chosen, move |result: Result<DesktopFrame, CaptureError>| match result {
        Ok(frame) => send(&on_frame, &picture, &frame, started),
        Err(CaptureError::Permanent) => gone.store(true, Ordering::Relaxed),
        Err(CaptureError::Temporary) => {}
    });
    while !stop.load(Ordering::Relaxed) && !ended.load(Ordering::Relaxed) {
        capturer.capture_frame();
        std::thread::sleep(every);
    }
}

fn send(source: &NativeVideoSource, picture: &Feed, frame: &DesktopFrame, started: Instant) {
    let (w, h) = (frame.width().max(0) as u32 & !1, frame.height().max(0) as u32 & !1);
    if w < 2 || h < 2 {
        return;
    }
    let mut i420 = I420Buffer::new(w, h);
    let (sy, su, sv) = i420.strides();
    let (y, u, v) = i420.data_mut();
    // The capturer's pixels are B, G, R, A in memory: libyuv's "ARGB".
    yuv_helper::argb_to_i420(frame.data(), frame.stride(), y, sy, u, su, v, sv, w as i32, h as i32);
    if TAP.load(Ordering::Relaxed) {
        picture.put_i420(&mut i420, SCREEN_WIDTH, false);
    }
    let frame = VideoFrame {
        rotation: VideoRotation::VideoRotation0,
        timestamp_us: started.elapsed().as_micros() as i64,
        frame_metadata: None,
        buffer: i420,
    };
    source.capture_frame(&frame);
}
