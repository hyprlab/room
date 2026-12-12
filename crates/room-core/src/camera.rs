//! The camera, read on its own thread through Video4Linux on Linux and
//! Media Foundation on Windows (camera_mf.rs): each picture goes to the
//! video source LiveKit sends (I420), and a smaller, mirrored copy to the
//! self view. On Linux MJPEG is asked for first (most webcams give 720p
//! at 30 frames only so), YUYV otherwise. ROOM_FAKE_CAMERA=1 draws a test
//! picture instead, for machines with no camera.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use livekit::webrtc::native::yuv_helper;
use livekit::webrtc::video_frame::{I420Buffer, VideoBuffer, VideoFrame, VideoRotation};
use livekit::webrtc::video_source::VideoResolution;
use livekit::webrtc::video_source::native::NativeVideoSource;

use crate::frames::{Feed, TILE_WIDTH};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CameraInfo {
    pub id: String,
    pub name: String,
}

const FAKE: &str = "fake";

fn fake_wanted() -> bool {
    std::env::var("ROOM_FAKE_CAMERA").is_ok_and(|v| v == "1")
}

/// The cameras on this computer, the system's first first.
pub fn list() -> Vec<CameraInfo> {
    let mut found: Vec<CameraInfo> = Vec::new();
    #[cfg(target_os = "linux")]
    for node in v4l::context::enum_devices() {
        let path = node.path().to_string_lossy().into_owned();
        let Ok(dev) = v4l::Device::with_path(&path) else { continue };
        let Ok(caps) = dev.query_caps() else { continue };
        if caps.capabilities.contains(v4l::capability::Flags::VIDEO_CAPTURE) && formats(&dev).is_some() {
            found.push(CameraInfo { id: path, name: caps.card });
        }
    }
    #[cfg(target_os = "linux")]
    found.sort_by(|a, b| a.id.cmp(&b.id));
    #[cfg(windows)]
    found.extend(crate::camera_mf::list());
    if fake_wanted() {
        found.insert(0, CameraInfo { id: FAKE.into(), name: "Test camera".into() });
    }
    found
}

/// The format to ask for: MJPEG at 1280x720, else YUYV at 640x480.
#[cfg(target_os = "linux")]
fn formats(dev: &v4l::Device) -> Option<(v4l::FourCC, u32, u32)> {
    use v4l::video::Capture;
    let offered = dev.enum_formats().ok()?;
    let has = |code: &[u8; 4]| offered.iter().any(|f| f.fourcc == v4l::FourCC::new(code));
    if has(b"MJPG") {
        Some((v4l::FourCC::new(b"MJPG"), 1280, 720))
    } else if has(b"YUYV") {
        Some((v4l::FourCC::new(b"YUYV"), 640, 480))
    } else {
        None
    }
}

/// A running camera. Stopping it (or dropping it) ends the thread.
pub struct Camera {
    pub id: String,
    source: NativeVideoSource,
    stop: Arc<AtomicBool>,
    pub mirror: Arc<AtomicBool>,
}

impl Camera {
    pub fn source(&self) -> NativeVideoSource {
        self.source.clone()
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Starts the camera `id` (the first one when None) into `preview`.
/// Without `hd`, pictures are sent no wider than 640, as the web app sends.
pub fn start(id: Option<&str>, preview: Arc<Feed>, mirror: bool, hd: bool) -> Result<Camera, String> {
    // A video source starts a task of its own on the runtime.
    let _runtime = crate::rt::runtime().enter();
    let cameras = list();
    let chosen = id.and_then(|id| cameras.iter().find(|c| c.id == id)).or(cameras.first());
    let Some(chosen) = chosen.cloned() else {
        return Err("No camera was found on this computer.".into());
    };
    let stop = Arc::new(AtomicBool::new(false));
    let mirror = Arc::new(AtomicBool::new(mirror));
    let source = NativeVideoSource::new(VideoResolution { width: 1280, height: 720 }, false);
    let run = Runner { source: source.clone(), preview, stop: stop.clone(), mirror: mirror.clone(), hd };
    if chosen.id == FAKE {
        std::thread::Builder::new().name("room-camera".into()).spawn(move || run.fake()).map_err(|e| e.to_string())?;
    } else {
        #[cfg(target_os = "linux")]
        {
            let opened = v4l_open(&chosen.id)?;
            std::thread::Builder::new()
                .name("room-camera".into())
                .spawn(move || run.v4l(opened))
                .map_err(|e| e.to_string())?;
        }
        #[cfg(windows)]
        {
            // Opened on the thread that reads it: Media Foundation's
            // objects stay on the thread that made them.
            let (opened, told) = std::sync::mpsc::sync_channel(1);
            let id = chosen.id.clone();
            std::thread::Builder::new()
                .name("room-camera".into())
                .spawn(move || match crate::camera_mf::open(&id) {
                    Ok(reader) => {
                        let _ = opened.send(Ok(()));
                        run.media_foundation(reader);
                    }
                    Err(why) => {
                        let _ = opened.send(Err(why));
                    }
                })
                .map_err(|e| e.to_string())?;
            told.recv().map_err(|e| e.to_string())??;
        }
    }
    Ok(Camera { id: chosen.id, source, stop, mirror })
}

struct Runner {
    source: NativeVideoSource,
    preview: Arc<Feed>,
    stop: Arc<AtomicBool>,
    mirror: Arc<AtomicBool>,
    hd: bool,
}

/// The widest picture sent without HD video.
const SD_WIDTH: u32 = 640;

impl Runner {
    fn send(&self, mut i420: I420Buffer, started: Instant) {
        if !self.hd && i420.width() > SD_WIDTH {
            let height = ((i420.height() * SD_WIDTH / i420.width()) & !1).max(2);
            i420 = i420.scale(SD_WIDTH as i32, height as i32);
        }
        // What's behind me, blurred or replaced, and the low-light lift.
        let mut i420 = crate::background::process(i420);
        self.preview.put_i420(&mut i420, TILE_WIDTH, self.mirror.load(Ordering::Relaxed));
        let frame = VideoFrame {
            rotation: VideoRotation::VideoRotation0,
            timestamp_us: started.elapsed().as_micros() as i64,
            frame_metadata: None,
            buffer: i420,
        };
        self.source.capture_frame(&frame);
    }

    /// Moving bands of color, 640x360 at 30 frames a second.
    fn fake(self) {
        let started = Instant::now();
        let (w, h) = (640u32, 360u32);
        let mut n = 0u32;
        while !self.stop.load(Ordering::Relaxed) {
            let mut rgba = vec![255u8; (w * h * 4) as usize];
            for (i, px) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = (i as u32 % w, i as u32 / w);
                let band = ((x + n * 4) / 80) % 6;
                let lit = if (y / 40) % 2 == 0 { 200 } else { 140 };
                px[0] = if band & 1 == 1 { lit } else { 40 };
                px[1] = if band & 2 == 2 { lit } else { 40 };
                px[2] = if band & 4 == 4 { lit } else { 90 };
            }
            let mut i420 = I420Buffer::new(w, h);
            let (sy, su, sv) = i420.strides();
            let (y, u, v) = i420.data_mut();
            yuv_helper::abgr_to_i420(&rgba, w * 4, y, sy, u, su, v, sv, w as i32, h as i32);
            self.send(i420, started);
            n += 1;
            std::thread::sleep(Duration::from_millis(33));
        }
    }

    #[cfg(windows)]
    fn media_foundation(self, mut reader: crate::camera_mf::Reader) {
        let started = Instant::now();
        while !self.stop.load(Ordering::Relaxed) {
            let Some(i420) = reader.next() else { return };
            self.send(i420, started);
        }
    }

    #[cfg(target_os = "linux")]
    fn v4l(self, opened: Opened) {
        use v4l::io::traits::CaptureStream;
        let started = Instant::now();
        let Opened { dev, fourcc, width, height } = opened;
        let Ok(mut stream) = v4l::io::mmap::Stream::with_buffers(&dev, v4l::buffer::Type::VideoCapture, 4) else {
            return;
        };
        while !self.stop.load(Ordering::Relaxed) {
            let Ok((buf, meta)) = stream.next() else { return };
            let bytes = &buf[..(meta.bytesused as usize).min(buf.len())];
            let i420 = if fourcc == v4l::FourCC::new(b"MJPG") {
                mjpeg_to_i420(bytes)
            } else {
                Some(yuyv_to_i420(bytes, width, height))
            };
            if let Some(i420) = i420 {
                self.send(i420, started);
            }
        }
    }
}

#[cfg(target_os = "linux")]
struct Opened {
    dev: v4l::Device,
    fourcc: v4l::FourCC,
    width: u32,
    height: u32,
}

#[cfg(target_os = "linux")]
fn v4l_open(path: &str) -> Result<Opened, String> {
    use v4l::video::Capture;
    let busy = |_| "The camera is in use by another app, or can't be opened.".to_owned();
    let dev = v4l::Device::with_path(path).map_err(busy)?;
    let (fourcc, width, height) = formats(&dev).ok_or("The camera offers no picture format Room reads.")?;
    let mut fmt = dev.format().map_err(busy)?;
    (fmt.fourcc, fmt.width, fmt.height) = (fourcc, width, height);
    let fmt = dev.set_format(&fmt).map_err(busy)?;
    Ok(Opened { dev, fourcc: fmt.fourcc, width: fmt.width, height: fmt.height })
}

#[cfg(target_os = "linux")]
fn mjpeg_to_i420(bytes: &[u8]) -> Option<I420Buffer> {
    let picture = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg).ok()?.to_rgba8();
    let (w, h) = (picture.width() & !1, picture.height() & !1);
    let mut i420 = I420Buffer::new(w, h);
    let (sy, su, sv) = i420.strides();
    let (y, u, v) = i420.data_mut();
    // libyuv's "ABGR" is R, G, B, A in memory.
    yuv_helper::abgr_to_i420(picture.as_raw(), picture.width() * 4, y, sy, u, su, v, sv, w as i32, h as i32);
    Some(i420)
}

/// YUYV (Y0 U Y1 V for each two pixels) to I420, chroma from the even rows.
#[cfg(target_os = "linux")]
fn yuyv_to_i420(src: &[u8], width: u32, height: u32) -> I420Buffer {
    let (w, h) = (width as usize & !1, height as usize & !1);
    let mut i420 = I420Buffer::new(w as u32, h as u32);
    let (sy, su, sv) = i420.strides();
    let (y, u, v) = i420.data_mut();
    let line = width as usize * 2;
    for row in 0..h {
        let Some(s) = src.get(row * line..row * line + w * 2) else { break };
        for col in 0..w / 2 {
            y[row * sy as usize + col * 2] = s[col * 4];
            y[row * sy as usize + col * 2 + 1] = s[col * 4 + 2];
            if row % 2 == 0 {
                u[(row / 2) * su as usize + col] = s[col * 4 + 1];
                v[(row / 2) * sv as usize + col] = s[col * 4 + 3];
            }
        }
    }
    i420
}
