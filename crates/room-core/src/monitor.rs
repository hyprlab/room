//! The host's own film on their own speakers (film.rs). WebRTC plays only
//! what arrives from others, so the film's sound is added to its playout
//! mixer as a source of its own (vendor/webrtc-sys, `add_playout_source`):
//! it plays on the meeting's speaker, beside everyone's voices, and echo
//! cancellation hears it as it hears them, so an open microphone doesn't
//! send it back. 48 kHz stereo; a quarter of a second at most waits, so the
//! sound keeps up with the picture.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::time::Instant;

use livekit::webrtc::audio_frame::AudioFrame;
use livekit::webrtc::native::audio_mixer::{self, AudioMixerSource};
use parking_lot::Mutex;

pub const RATE: u32 = 48_000;
/// An ssrc for each monitor, apart from any a remote stream has.
static NEXT: AtomicI32 = AtomicI32::new(0x524F_0000);

struct Shared {
    queue: Mutex<VecDeque<i16>>,
    volume: AtomicU32,
    checked: Mutex<Instant>,
}

#[derive(Clone)]
pub struct Monitor {
    shared: Arc<Shared>,
    ssrc: i32,
}

/// What the mixer asks of: 10 ms at its rate, at the monitor's volume.
struct Source {
    shared: Arc<Shared>,
    ssrc: i32,
}

impl AudioMixerSource for Source {
    fn ssrc(&self) -> i32 {
        self.ssrc
    }

    fn preferred_sample_rate(&self) -> u32 {
        RATE
    }

    fn get_audio_frame_with_info(&self, rate: u32) -> Option<AudioFrame<'_>> {
        let per = (rate / 100) as usize;
        let have = (RATE / 100) as usize;
        let mut queue = self.shared.queue.lock();
        if queue.is_empty() {
            return None;
        }
        let count = (have * 2).min(queue.len());
        let taken: Vec<i16> = queue.drain(..count).collect();
        drop(queue);
        let gain = f32::from_bits(self.shared.volume.load(Ordering::Relaxed));
        let at = |frame: usize, side: usize| taken.get(frame * 2 + side).copied().unwrap_or(0) as f32 * gain;
        // 48 kHz is what the mixer asks for; another rate is picked from it.
        let data = (0..per).flat_map(|i| {
            let frame = i * have / per;
            [at(frame, 0), at(frame, 1)].map(|v| v.clamp(-32768., 32767.) as i16)
        });
        Some(AudioFrame {
            data: Cow::Owned(data.collect()),
            sample_rate: rate,
            num_channels: 2,
            samples_per_channel: per as u32,
        })
    }
}

impl Monitor {
    pub fn start() -> Monitor {
        let shared = Arc::new(Shared {
            queue: Mutex::default(),
            volume: AtomicU32::new(1f32.to_bits()),
            checked: Mutex::new(Instant::now()),
        });
        let ssrc = NEXT.fetch_add(1, Ordering::Relaxed);
        audio_mixer::add_playout_source(Source { shared: shared.clone(), ssrc });
        audio_mixer::ensure_playout();
        Monitor { shared, ssrc }
    }

    /// Interleaved stereo at 48 kHz.
    pub fn push(&self, samples: &[i16]) {
        let mut queue = self.shared.queue.lock();
        queue.extend(samples);
        let most = RATE as usize / 2;
        if queue.len() > most {
            let extra = queue.len() - most;
            queue.drain(..extra);
        }
        drop(queue);
        // WebRTC stops the speaker when the last remote sound goes.
        let mut checked = self.shared.checked.lock();
        if checked.elapsed().as_secs() >= 1 {
            *checked = Instant::now();
            audio_mixer::ensure_playout();
        }
    }

    pub fn clear(&self) {
        self.shared.queue.lock().clear();
    }

    pub fn set_volume(&self, volume: f32) {
        self.shared.volume.store(volume.clamp(0., 1.).to_bits(), Ordering::Relaxed);
    }

    pub fn volume(&self) -> f32 {
        f32::from_bits(self.shared.volume.load(Ordering::Relaxed))
    }

    /// Takes it out of the playout; every clone shares it.
    pub fn close(&self) {
        audio_mixer::remove_playout_source(self.ssrc);
        self.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mixer_gets_ten_milliseconds_at_its_rate_and_the_volume() {
        let shared = Arc::new(Shared {
            queue: Mutex::new(VecDeque::from(vec![1000i16; 960 * 2])),
            volume: AtomicU32::new(0.5f32.to_bits()),
            checked: Mutex::new(Instant::now()),
        });
        let source = Source { shared: shared.clone(), ssrc: 1 };
        let frame = source.get_audio_frame_with_info(48_000).expect("sound");
        assert_eq!((frame.samples_per_channel, frame.data.len()), (480, 960));
        assert!(frame.data.iter().all(|v| *v == 500));
        assert_eq!(shared.queue.lock().len(), 960);
        let other = source.get_audio_frame_with_info(44_100).expect("sound");
        assert_eq!((other.samples_per_channel, other.data.len()), (441, 882));
        assert!(source.get_audio_frame_with_info(48_000).is_none(), "nothing left is silence");
    }
}
