//! Theater: a video file played from this computer into the meeting, as the
//! web app's m-film.js plays one. FFmpeg decodes it: the app carries its own
//! ffmpeg and ffprobe beside its executable (packaging/ffmpeg/build.sh), and
//! a build without them uses the system's. ffprobe tells the picture's size,
//! frame rate and length;
//! one ffmpeg reads the picture at the film's own pace (-re) as I420 into a
//! screencast source, another the sound as 16-bit stereo at 48 kHz into an
//! audio source and into WebRTC's own playout (monitor.rs), so the host
//! hears what everyone hears at a volume of their own. Pausing stops both; playing
//! again or seeking starts them at the new place.

use std::borrow::Cow;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use livekit::webrtc::audio_frame::AudioFrame;
use livekit::webrtc::audio_source::AudioSourceOptions;
use livekit::webrtc::audio_source::native::NativeAudioSource;
use livekit::webrtc::video_frame::{I420Buffer, VideoFrame, VideoRotation};
use livekit::webrtc::video_source::VideoResolution;
use livekit::webrtc::video_source::native::NativeVideoSource;
use parking_lot::Mutex;
use serde_json::Value;

use crate::frames::Feed;
use crate::monitor::{Monitor, RATE};

/// The widest picture sent: a 4K file goes out at 1920 wide.
const WIDEST: u32 = 1920;
/// The widest picture the host's own window keeps of it.
const SHOWN: u32 = 1280;
pub const NO_FFMPEG: &str = "This copy of Room can't play video files: its video player is missing. Install Room again, or play the file from Room in a browser.";

/// What ffprobe says of a file.
#[derive(Clone, Debug)]
pub struct Info {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    /// Seconds; 0 when the file doesn't say.
    pub length: f64,
    pub sound: bool,
}

fn quiet(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window over the app.
        cmd.creation_flags(0x0800_0000);
    }
    cmd.stdin(Stdio::null()).stderr(Stdio::null())
}

/// ffmpeg or ffprobe: the app's own, beside its executable (the AppImage's
/// usr/bin, the installed folder on Windows), else the system's.
fn tool(name: &str) -> Command {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(&file)));
    let mut cmd = Command::new(beside.filter(|p| p.is_file()).unwrap_or_else(|| file.into()));
    quiet(&mut cmd);
    cmd
}

/// Whether ffmpeg and ffprobe run here.
pub fn available() -> bool {
    ["ffmpeg", "ffprobe"]
        .iter()
        .all(|name| tool(name).arg("-version").stdout(Stdio::null()).status().is_ok_and(|s| s.success()))
}

fn rate(text: Option<&str>) -> Option<f64> {
    let (n, d) = text?.split_once('/')?;
    let (n, d): (f64, f64) = (n.parse().ok()?, d.parse().ok()?);
    (n > 0. && d > 0.).then(|| n / d)
}

pub fn probe(path: &Path) -> Result<Info, String> {
    let mut cmd = tool("ffprobe");
    cmd.args(["-v", "error", "-show_entries"])
        .arg("stream=codec_type,width,height,sample_aspect_ratio,avg_frame_rate,r_frame_rate")
        .args(["-show_entries", "format=duration", "-of", "json"])
        .arg(path);
    let out = cmd.output().map_err(|_| NO_FFMPEG.to_owned())?;
    let found: Value = serde_json::from_slice(&out.stdout).map_err(|_| "That file can't be read as a video.")?;
    let streams = found["streams"].as_array().cloned().unwrap_or_default();
    let kind = |s: &Value, k: &str| s["codec_type"].as_str() == Some(k);
    let video = streams
        .iter()
        .find(|s| kind(s, "video") && s["width"].as_u64().is_some())
        .ok_or("That file has no picture to show.")?;
    let fps = rate(video["avg_frame_rate"].as_str()).or_else(|| rate(video["r_frame_rate"].as_str()));
    let width = video["width"].as_u64().unwrap_or(0) as f64;
    // Pixels that aren't square (a DVD's, say) are shown at the shape meant.
    let shape = rate(video["sample_aspect_ratio"].as_str().map(|r| r.replace(':', "/")).as_deref()).unwrap_or(1.);
    Ok(Info {
        width: (width * shape).round() as u32,
        height: video["height"].as_u64().unwrap_or(0) as u32,
        fps: fps.unwrap_or(30.),
        length: found["format"]["duration"].as_str().and_then(|d| d.parse().ok()).unwrap_or(0.),
        sound: streams.iter().any(|s| kind(s, "audio")),
    })
}

/// The size it goes out at: no wider than WIDEST, both sides even.
fn sent_size(info: &Info) -> (u32, u32) {
    let w = info.width.clamp(2, WIDEST) & !1;
    let h = ((info.height as u64 * w as u64 / info.width.max(1) as u64) as u32).max(2) & !1;
    (w, h)
}

struct Clock {
    from: f64,
    since: Option<Instant>,
}

struct Run {
    children: Vec<Child>,
    stop: Arc<AtomicBool>,
}

pub struct Film {
    pub title: String,
    pub info: Info,
    pub size: (u32, u32),
    path: PathBuf,
    pub video: NativeVideoSource,
    pub audio: NativeAudioSource,
    /// The picture going out, for the host's own window.
    pub picture: Arc<Feed>,
    monitor: Monitor,
    clock: Mutex<Clock>,
    run: Mutex<Option<Run>>,
    ended: Arc<AtomicBool>,
    started: Instant,
}

impl Film {
    pub fn open(path: &Path) -> Result<Arc<Film>, String> {
        let _runtime = crate::rt::runtime().enter();
        let info = probe(path)?;
        let size = sent_size(&info);
        let monitor = Monitor::start();
        let resolution = VideoResolution { width: size.0, height: size.1 };
        let title = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "A video".into());
        Ok(Arc::new(Film {
            title: title.chars().take(120).collect(),
            size,
            path: path.to_owned(),
            video: NativeVideoSource::new(resolution, true),
            audio: NativeAudioSource::new(AudioSourceOptions::default(), RATE, 2, 100),
            picture: Feed::new(),
            monitor,
            clock: Mutex::new(Clock { from: 0., since: None }),
            run: Mutex::default(),
            ended: Arc::default(),
            started: Instant::now(),
            info,
        }))
    }

    pub fn position(&self) -> f64 {
        let clock = self.clock.lock();
        let now = clock.from + clock.since.map_or(0., |s| s.elapsed().as_secs_f64());
        if self.info.length > 0. { now.min(self.info.length) } else { now }
    }

    pub fn playing(&self) -> bool {
        self.run.lock().is_some() && !self.ended()
    }

    pub fn ended(&self) -> bool {
        self.ended.load(Ordering::Relaxed)
    }

    /// The host's own volume, 0 to 1; everyone else's is theirs.
    pub fn set_volume(&self, volume: f32) {
        self.monitor.set_volume(volume);
    }

    pub fn volume(&self) -> f32 {
        self.monitor.volume()
    }

    pub fn play(&self) -> Result<(), String> {
        if self.ended() {
            self.seek(0.)?;
        }
        if self.run.lock().is_some() {
            return Ok(());
        }
        let at = self.clock.lock().from;
        let stop = Arc::new(AtomicBool::new(false));
        let mut children = vec![self.spawn_picture(at, stop.clone())?];
        if self.info.sound {
            children.push(self.spawn_sound(at, stop.clone())?);
        }
        self.clock.lock().since = Some(Instant::now());
        *self.run.lock() = Some(Run { children, stop });
        Ok(())
    }

    pub fn pause(&self) {
        let taken = self.run.lock().take();
        let Some(mut run) = taken else { return };
        run.stop.store(true, Ordering::Relaxed);
        for child in &mut run.children {
            let _ = child.kill();
            let _ = child.wait();
        }
        let at = self.position();
        *self.clock.lock() = Clock { from: at, since: None };
        self.monitor.clear();
        self.audio.clear_buffer();
    }

    pub fn seek(&self, to: f64) -> Result<(), String> {
        let was = self.playing();
        self.pause();
        self.ended.store(false, Ordering::Relaxed);
        let end = if self.info.length > 0. { self.info.length } else { f64::MAX };
        self.clock.lock().from = to.clamp(0., end);
        if was { self.play() } else { Ok(()) }
    }

    fn ffmpeg(&self, at: f64, output: &[&str]) -> Result<(Child, ChildStdout), String> {
        let mut cmd = tool("ffmpeg");
        cmd.args(["-nostdin", "-v", "error", "-ss", &format!("{at:.3}"), "-re", "-i"])
            .arg(&self.path)
            .args(output)
            .arg("-")
            .stdout(Stdio::piped());
        let mut child = cmd.spawn().map_err(|_| NO_FFMPEG.to_owned())?;
        let out = child.stdout.take().ok_or("FFmpeg gave no output.")?;
        Ok((child, out))
    }

    fn spawn_picture(&self, at: f64, stop: Arc<AtomicBool>) -> Result<Child, String> {
        let (w, h) = self.size;
        // Up to 60 frames a second: the film's own rate, unless it's faster.
        let filter = if self.info.fps > 60.5 { format!("scale={w}:{h},fps=60") } else { format!("scale={w}:{h}") };
        let (child, out) =
            self.ffmpeg(at, &["-map", "0:v:0", "-vf", &filter, "-pix_fmt", "yuv420p", "-f", "rawvideo"])?;
        let (source, feed, ended, started) =
            (self.video.clone(), self.picture.clone(), self.ended.clone(), self.started);
        std::thread::Builder::new()
            .name("room-film-picture".into())
            .spawn(move || pictures(out, (w, h), source, feed, stop, ended, started))
            .map_err(|e| e.to_string())?;
        Ok(child)
    }

    fn spawn_sound(&self, at: f64, stop: Arc<AtomicBool>) -> Result<Child, String> {
        let rate = RATE.to_string();
        let (child, out) = self.ffmpeg(at, &["-map", "0:a:0", "-ac", "2", "-ar", &rate, "-f", "s16le"])?;
        let (source, monitor, rate) = (self.audio.clone(), self.monitor.clone(), RATE);
        std::thread::Builder::new()
            .name("room-film-sound".into())
            .spawn(move || sounds(out, rate, source, monitor, stop))
            .map_err(|e| e.to_string())?;
        Ok(child)
    }
}

impl Drop for Film {
    fn drop(&mut self) {
        self.pause();
        self.monitor.close();
    }
}

/// I420 frames from ffmpeg into the video source, and to the host's view.
fn pictures(
    mut out: ChildStdout,
    (w, h): (u32, u32),
    source: NativeVideoSource,
    feed: Arc<Feed>,
    stop: Arc<AtomicBool>,
    ended: Arc<AtomicBool>,
    started: Instant,
) {
    let (y_len, c_len) = ((w * h) as usize, ((w / 2) * (h / 2)) as usize);
    let mut raw = vec![0u8; y_len + 2 * c_len];
    while !stop.load(Ordering::Relaxed) {
        if out.read_exact(&mut raw).is_err() {
            if !stop.load(Ordering::Relaxed) {
                ended.store(true, Ordering::Relaxed);
            }
            return;
        }
        let mut buffer = I420Buffer::new(w, h);
        let (sy, su, sv) = buffer.strides();
        let (y, u, v) = buffer.data_mut();
        copy_plane(&raw[..y_len], w as usize, y, sy as usize);
        copy_plane(&raw[y_len..y_len + c_len], (w / 2) as usize, u, su as usize);
        copy_plane(&raw[y_len + c_len..], (w / 2) as usize, v, sv as usize);
        let mut frame = VideoFrame {
            rotation: VideoRotation::VideoRotation0,
            timestamp_us: started.elapsed().as_micros() as i64,
            frame_metadata: None,
            buffer,
        };
        source.capture_frame(&frame);
        feed.put_i420(&mut frame.buffer, SHOWN, false);
    }
}

fn copy_plane(src: &[u8], width: usize, dst: &mut [u8], stride: usize) {
    for (row, line) in src.chunks_exact(width).enumerate() {
        dst[row * stride..row * stride + width].copy_from_slice(line);
    }
}

/// 10 ms of stereo at a time into the audio source, and to the speakers.
fn sounds(mut out: ChildStdout, rate: u32, source: NativeAudioSource, monitor: Monitor, stop: Arc<AtomicBool>) {
    let per = rate / 100;
    let mut raw = vec![0u8; per as usize * 4];
    while !stop.load(Ordering::Relaxed) && out.read_exact(&mut raw).is_ok() {
        let samples: Vec<i16> = raw.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
        monitor.push(&samples);
        let frame =
            AudioFrame { data: Cow::Borrowed(&samples), sample_rate: rate, num_channels: 2, samples_per_channel: per };
        let _ = crate::rt::runtime().block_on(source.capture_frame(&frame));
    }
}

#[cfg(test)]
mod tests {
    use super::{Info, rate, sent_size};

    fn info(width: u32, height: u32) -> Info {
        Info { width, height, fps: 24., length: 0., sound: true }
    }

    #[test]
    fn a_large_picture_goes_out_at_1920_wide_with_even_sides() {
        assert_eq!(sent_size(&info(3840, 2160)), (1920, 1080));
        assert_eq!(sent_size(&info(1281, 721)), (1280, 720));
        assert_eq!(sent_size(&info(640, 360)), (640, 360));
    }

    #[test]
    fn frame_rates_are_read_as_ffprobe_writes_them() {
        assert!((rate(Some("24000/1001")).unwrap() - 23.976).abs() < 0.001);
        assert_eq!(rate(Some("60/1")), Some(60.));
        assert_eq!(rate(Some("0/0")), None);
        assert_eq!(rate(None), None);
    }
}
