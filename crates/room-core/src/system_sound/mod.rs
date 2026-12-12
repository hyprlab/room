//! A shared screen's sound: what the computer plays, as a browser's "share
//! system audio", but without the meeting's own sound, which would send
//! everyone's voices back to them.
//!
//! - Linux: every other app's output is taken on its own and mixed, through
//!   PipeWire (pipewire.rs), linking each app's output to a recording node
//!   of Room's, or else through PulseAudio or PipeWire's PulseAudio server
//!   (pulse.rs), recording each app's stream; apps are followed as they
//!   start and stop playing.
//! - Windows: WASAPI's process loopback, everything but Room (windows.rs).

#[cfg(target_os = "linux")]
mod pipewire;
#[cfg(target_os = "linux")]
mod pulse;
#[cfg(windows)]
mod windows;

use std::borrow::Cow;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use livekit::webrtc::audio_frame::AudioFrame;
use livekit::webrtc::audio_source::AudioSourceOptions;
use livekit::webrtc::audio_source::native::NativeAudioSource;

pub const RATE: u32 = 48_000;
/// Samples (both channels) in 10 ms, what the track takes at a time.
const PIECE: usize = (RATE / 100) as usize * 2;

/// The sound going out while it runs; dropping it stops.
pub struct SystemSound {
    pub source: NativeAudioSource,
    stop: Arc<AtomicBool>,
}

impl Drop for SystemSound {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub fn start() -> Result<SystemSound, String> {
    let (source, stop) = (new_source(), Arc::new(AtomicBool::new(false)));
    begin(source.clone(), stop.clone())?;
    Ok(SystemSound { source, stop })
}

#[cfg(target_os = "linux")]
fn begin(source: NativeAudioSource, stop: Arc<AtomicBool>) -> Result<(), String> {
    if pipewire::available() {
        pipewire::start(source, stop)
    } else if pulse::available() {
        pulse::start(source, stop)
    } else {
        Err("Sharing this computer's sound needs PipeWire or PulseAudio, with their tools (pw-record or parec).".into())
    }
}

#[cfg(windows)]
fn begin(source: NativeAudioSource, stop: Arc<AtomicBool>) -> Result<(), String> {
    windows::start(source, stop)
}

#[cfg(not(any(target_os = "linux", windows)))]
fn begin(_: NativeAudioSource, _: Arc<AtomicBool>) -> Result<(), String> {
    Err("This computer can't share its sound yet. Share the screen alone.".into())
}

fn new_source() -> NativeAudioSource {
    let _runtime = crate::rt::runtime().enter();
    NativeAudioSource::new(AudioSourceOptions::default(), RATE, 2, 100)
}

/// 48 kHz stereo as it comes, in pieces of any size, into the track 10 ms
/// at a time.
pub(crate) struct Samples {
    source: NativeAudioSource,
    waiting: Vec<i16>,
}

impl Samples {
    pub fn new(source: NativeAudioSource) -> Self {
        Samples { source, waiting: Vec::with_capacity(PIECE * 4) }
    }

    pub fn push(&mut self, samples: &[i16]) {
        self.waiting.extend_from_slice(samples);
        self.send_whole();
    }

    fn send_whole(&mut self) {
        let whole = self.waiting.len() / PIECE * PIECE;
        for piece in self.waiting[..whole].as_chunks::<PIECE>().0 {
            let frame = AudioFrame {
                data: Cow::Borrowed(piece.as_slice()),
                sample_rate: RATE,
                num_channels: 2,
                samples_per_channel: (PIECE / 2) as u32,
            };
            let _ = crate::rt::runtime().block_on(self.source.capture_frame(&frame));
        }
        self.waiting.drain(..whole);
    }
}

/// 48 kHz stereo from `input` (16-bit little-endian), into the track until
/// it ends or `stop`.
#[cfg(target_os = "linux")]
pub(crate) fn send(mut input: impl std::io::Read, source: NativeAudioSource, stop: &AtomicBool) {
    let mut out = Samples::new(source);
    let mut raw = vec![0u8; PIECE * 2];
    while !stop.load(Ordering::Relaxed) && input.read_exact(&mut raw).is_ok() {
        let samples: Vec<i16> = raw.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
        out.push(&samples);
    }
}
