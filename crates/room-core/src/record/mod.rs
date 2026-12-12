//! Recording on this computer, as the browser records (m-recorder.js):
//! meetings are end-to-end encrypted, so a recording never goes to the
//! server. The picture (scene.rs) and everyone's sound (`Mix`, filled from
//! the room's tracks by sound.rs) are encoded as VP8 and Opus (codec.rs) and
//! written to a WebM file (webm.rs) as they come, on a thread of their own,
//! so nothing waits in memory.

pub mod codec;
pub mod scene;
mod sound;
pub mod webm;

use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::BufWriter;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use livekit::webrtc::native::yuv_helper;
use parking_lot::Mutex;
use resvg::tiny_skia::Pixmap;

use crate::frames::TAP;
use codec::{OPUS_FRAME, Opus, Vp8};
pub use scene::{Face, Scene};
use scene::{Frames, HEIGHT, Painter, WIDTH};

const FPS: u64 = 25;
const VIDEO_KBPS: u32 = 2500;
const AUDIO_BPS: i32 = 128_000;
/// A sound waits this long (in samples, both channels) before it plays
/// into the mix, so a late piece doesn't leave a gap.
const PRIME: usize = 48 * 2 * 60;
/// Beyond this a sound is behind: the oldest is dropped to catch up.
const MOST: usize = 48 * 2 * 300;

struct Queue {
    samples: VecDeque<i16>,
    primed: bool,
}

/// Everyone's sound, each in a queue of its own, mixed 20 ms at a time.
#[derive(Default)]
pub struct Mix {
    queues: Mutex<HashMap<String, Queue>>,
}

impl Mix {
    /// Interleaved 48 kHz stereo from the sound named `key`.
    pub fn push(&self, key: &str, samples: &[i16]) {
        let mut queues = self.queues.lock();
        let q = queues.entry(key.to_owned()).or_insert_with(|| Queue { samples: VecDeque::new(), primed: false });
        q.samples.extend(samples);
        let over = q.samples.len().saturating_sub(MOST);
        q.samples.drain(..over);
    }

    pub fn forget(&self, key: &str) {
        self.queues.lock().remove(key);
    }

    /// `n` samples of everything mixed, silence where nothing waits.
    pub fn take(&self, n: usize) -> Vec<i16> {
        let mut out = vec![0i32; n];
        for q in self.queues.lock().values_mut() {
            q.primed = q.primed || q.samples.len() >= PRIME;
            if !q.primed {
                continue;
            }
            for (o, s) in out.iter_mut().zip(q.samples.drain(..n.min(q.samples.len()))) {
                *o += s as i32;
            }
            q.primed = !q.samples.is_empty();
        }
        out.into_iter().map(|s| s.clamp(i16::MIN as i32, i16::MAX as i32) as i16).collect()
    }
}

pub struct Recording {
    stop: Arc<AtomicBool>,
    scene: Arc<Mutex<Scene>>,
    mix: Arc<Mix>,
    sounds: sound::Sounds,
    thread: Option<JoinHandle<Result<(), String>>>,
}

impl Recording {
    /// Starts writing to `file`; `fonts` (Inter's) draw names and initials.
    pub fn start(file: File, fonts: Vec<Vec<u8>>) -> Result<Self, String> {
        let vp8 = Vp8::new(WIDTH, HEIGHT, FPS as u32, VIDEO_KBPS, (FPS * 5) as u32)?;
        let opus = Opus::new(AUDIO_BPS)?;
        let out = webm::Webm::new(BufWriter::new(file), WIDTH, HEIGHT, opus.lookahead()).map_err(|e| e.to_string())?;
        let (stop, scene, mix) =
            (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Scene::default())), Arc::new(Mix::default()));
        TAP.store(true, Ordering::Relaxed);
        let run = Run {
            stop: stop.clone(),
            scene: scene.clone(),
            mix: mix.clone(),
            vp8,
            opus,
            out,
            painter: Painter::new(fonts),
        };
        let thread =
            std::thread::Builder::new().name("recording".into()).spawn(move || run.go()).map_err(|e| e.to_string())?;
        Ok(Recording { stop, scene, mix, sounds: sound::Sounds::default(), thread: Some(thread) })
    }

    /// What the picture shows now.
    pub fn set_scene(&self, scene: Scene) {
        *self.scene.lock() = scene;
    }

    /// Hears the room's sounds as they are now: call when tracks change.
    pub fn follow_sounds(&self, room: &livekit::Room) {
        self.sounds.follow(room, &self.mix);
    }

    /// Stops and finishes the file; this waits for the last of it.
    pub fn finish(mut self) -> Result<(), String> {
        self.sounds.stop();
        self.stop.store(true, Ordering::Relaxed);
        let done =
            self.thread.take().map_or(Ok(()), |t| t.join().unwrap_or_else(|_| Err("The recording stopped.".into())));
        TAP.store(false, Ordering::Relaxed);
        done
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        TAP.store(false, Ordering::Relaxed);
    }
}

struct Run {
    stop: Arc<AtomicBool>,
    scene: Arc<Mutex<Scene>>,
    mix: Arc<Mix>,
    vp8: Vp8,
    opus: Opus,
    out: webm::Webm<BufWriter<File>>,
    painter: Painter,
}

impl Run {
    /// Every 20 ms the sound, every other the picture, until stopped.
    fn go(mut self) -> Result<(), String> {
        let started = Instant::now();
        let mut canvas = Pixmap::new(WIDTH, HEIGHT).ok_or("No room for the picture.")?;
        let mut frames = Frames::default();
        let mut i420 = vec![0u8; (WIDTH * HEIGHT * 3 / 2) as usize];
        let mut tick: u64 = 0;
        while !self.stop.load(Ordering::Relaxed) {
            let ms = tick * 20;
            let due = started + Duration::from_millis(ms);
            if let Some(wait) = due.checked_duration_since(Instant::now()) {
                std::thread::sleep(wait);
            }
            let pcm = self.mix.take(OPUS_FRAME * 2);
            if let Some(packet) = self.opus.encode(&pcm) {
                self.out.block(2, ms, true, &packet).map_err(|e| e.to_string())?;
            }
            // The picture when it is on time; a slow computer skips some.
            if tick.is_multiple_of(2) && started.elapsed() < Duration::from_millis(ms + 40) {
                let scene = self.scene.lock().clone();
                frames.keep_only(&scene);
                self.painter.draw(&mut canvas, &scene, &mut frames);
                self.picture(&canvas, &mut i420, tick / 2, ms)?;
            }
            tick += 1;
        }
        self.out.finish().map_err(|e| e.to_string())?;
        Ok(())
    }

    fn picture(&mut self, canvas: &Pixmap, i420: &mut [u8], pts: u64, ms: u64) -> Result<(), String> {
        let (w, h) = (WIDTH as usize, HEIGHT as usize);
        let (y, uv) = i420.split_at_mut(w * h);
        let (u, v) = uv.split_at_mut(w * h / 4);
        yuv_helper::argb_to_i420(
            canvas.data(),
            WIDTH * 4,
            y,
            WIDTH,
            u,
            WIDTH / 2,
            v,
            WIDTH / 2,
            WIDTH as i32,
            HEIGHT as i32,
        );
        // A picture to start from every five seconds, where each cluster of
        // the file begins and is written out, so a cut-off file keeps all
        // but the last few seconds.
        for p in self.vp8.encode(i420, pts as i64, pts.is_multiple_of(FPS * 5)) {
            self.out.block(1, ms, p.key, &p.data).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{File, Mix, Recording};

    #[test]
    fn records_a_file_that_finishes() {
        let path = std::env::temp_dir().join(format!("room-rec-{}.webm", std::process::id()));
        let rec = Recording::start(File::create(&path).unwrap(), Vec::new()).unwrap();
        rec.mix.push("a", &[1000; 48 * 2 * 400]);
        std::thread::sleep(std::time::Duration::from_millis(700));
        rec.finish().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        if std::env::var_os("ROOM_KEEP_RECORDING").is_none() {
            std::fs::remove_file(&path).unwrap();
        }
        let has = |id: &[u8]| bytes.windows(id.len()).any(|w| w == id);
        assert!(has(&[0x1F, 0x43, 0xB6, 0x75]), "a cluster");
        assert!(has(&[0x1C, 0x53, 0xBB, 0x6B]), "cues");
        assert!(bytes.len() > 2000, "{} bytes", bytes.len());
    }

    #[test]
    fn a_sound_waits_until_it_is_primed() {
        let mix = Mix::default();
        mix.push("a", &[100; 960]);
        assert!(mix.take(1920).iter().all(|s| *s == 0));
        mix.push("a", &[100; 9600]);
        mix.push("b", &[i16::MAX; 9600]);
        let out = mix.take(1920);
        assert_eq!(out[0], i16::MAX);
    }
}
