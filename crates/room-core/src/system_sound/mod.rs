//! A shared screen's sound: what the computer plays, as a browser's "share
//! system audio", but without the meeting's own sound, which would send
//! everyone's voices back to them. On Linux every other app's output is
//! taken on its own and mixed: through PipeWire (pipewire.rs), linking each
//! app's output to a recording node of Room's, or else through PulseAudio
//! (pulse.rs), recording each app's stream. Apps are followed as they start
//! and stop playing. Other systems can't share their sound yet.

#[cfg(target_os = "linux")]
mod pipewire;
#[cfg(target_os = "linux")]
mod pulse;

#[cfg(target_os = "linux")]
use std::borrow::Cow;
#[cfg(target_os = "linux")]
use std::io::Read;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(target_os = "linux")]
use livekit::webrtc::audio_frame::AudioFrame;
#[cfg(target_os = "linux")]
use livekit::webrtc::audio_source::AudioSourceOptions;
use livekit::webrtc::audio_source::native::NativeAudioSource;

pub const RATE: u32 = 48_000;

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

#[cfg(target_os = "linux")]
pub fn start() -> Result<SystemSound, String> {
    let (source, stop) = (new_source(), Arc::new(AtomicBool::new(false)));
    if pipewire::available() {
        pipewire::start(source.clone(), stop.clone())?;
    } else if pulse::available() {
        pulse::start(source.clone(), stop.clone())?;
    } else {
        return Err("Sharing this computer's sound needs PipeWire's or PulseAudio's tools.".into());
    }
    Ok(SystemSound { source, stop })
}

#[cfg(not(target_os = "linux"))]
pub fn start() -> Result<SystemSound, String> {
    Err("This computer can't share its sound yet. Share the screen alone.".into())
}

#[cfg(target_os = "linux")]
fn new_source() -> NativeAudioSource {
    let _runtime = crate::rt::runtime().enter();
    NativeAudioSource::new(AudioSourceOptions::default(), RATE, 2, 100)
}

/// 48 kHz stereo from `input`, 10 ms at a time, into the track, until it
/// ends or `stop`.
#[cfg(target_os = "linux")]
pub(crate) fn send(mut input: impl Read, source: &NativeAudioSource, stop: &AtomicBool) {
    let per = RATE / 100;
    let mut raw = vec![0u8; per as usize * 4];
    while !stop.load(Ordering::Relaxed) && input.read_exact(&mut raw).is_ok() {
        let samples: Vec<i16> = raw.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
        let frame =
            AudioFrame { data: Cow::Borrowed(&samples), sample_rate: RATE, num_channels: 2, samples_per_channel: per };
        let _ = crate::rt::runtime().block_on(source.capture_frame(&frame));
    }
}
