//! A film's sound on this computer's speakers (film.rs), so its host hears
//! what everyone hears. The meeting's own audio goes through WebRTC's
//! device module, which plays only what arrives from others; this plays
//! the film beside it, through cpal, at the host's own volume. Its rate is
//! the speakers' own, so nothing is resampled on the way; the film's sound
//! is decoded at that rate for everyone. A second of sound at most waits.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};
use parking_lot::Mutex;

const FALLBACK_RATE: u32 = 48_000;

#[derive(Clone)]
pub struct Monitor {
    /// Samples a second, of each of two channels.
    pub rate: u32,
    queue: Arc<Mutex<VecDeque<i16>>>,
    volume: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
}

impl Monitor {
    /// Opens the speakers on a thread of its own; silent where there are none.
    pub fn start() -> Monitor {
        let queue: Arc<Mutex<VecDeque<i16>>> = Arc::default();
        let volume = Arc::new(AtomicU32::new(1f32.to_bits()));
        let stop = Arc::new(AtomicBool::new(false));
        let (told, rate) = mpsc::channel();
        let (q, v, s) = (queue.clone(), volume.clone(), stop.clone());
        let _ = std::thread::Builder::new().name("room-film-monitor".into()).spawn(move || play(q, v, s, told));
        let rate = rate.recv().unwrap_or(FALLBACK_RATE);
        Monitor { rate, queue, volume, stop }
    }

    pub fn push(&self, samples: &[i16]) {
        let mut queue = self.queue.lock();
        queue.extend(samples);
        let most = self.rate as usize * 2;
        if queue.len() > most {
            let extra = queue.len() - most;
            queue.drain(..extra);
        }
    }

    pub fn clear(&self) {
        self.queue.lock().clear();
    }

    pub fn set_volume(&self, volume: f32) {
        self.volume.store(volume.clamp(0., 1.).to_bits(), Ordering::Relaxed);
    }

    pub fn volume(&self) -> f32 {
        f32::from_bits(self.volume.load(Ordering::Relaxed))
    }

    /// Stops the speakers' stream; every clone shares it.
    pub fn close(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn play(queue: Arc<Mutex<VecDeque<i16>>>, volume: Arc<AtomicU32>, stop: Arc<AtomicBool>, told: mpsc::Sender<u32>) {
    let Some(device) = cpal::default_host().default_output_device() else {
        let _ = told.send(FALLBACK_RATE);
        return;
    };
    let Ok(supported) = device.default_output_config() else {
        let _ = told.send(FALLBACK_RATE);
        return;
    };
    let config = supported.config();
    let _ = told.send(config.sample_rate);
    let feed = Feeder { queue, volume, channels: config.channels as usize };
    let stream = match supported.sample_format() {
        SampleFormat::I16 => open::<i16>(&device, config, feed),
        SampleFormat::U16 => open::<u16>(&device, config, feed),
        _ => open::<f32>(&device, config, feed),
    };
    let Some(stream) = stream else { return };
    if stream.play().is_err() {
        return;
    }
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

struct Feeder {
    queue: Arc<Mutex<VecDeque<i16>>>,
    volume: Arc<AtomicU32>,
    channels: usize,
}

fn open<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    feed: Feeder,
) -> Option<cpal::Stream> {
    let fill = move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
        let gain = f32::from_bits(feed.volume.load(Ordering::Relaxed)) / 32768.;
        let mut queue = feed.queue.lock();
        for frame in out.chunks_mut(feed.channels.max(1)) {
            let (l, r) = match (queue.pop_front(), queue.pop_front()) {
                (Some(l), Some(r)) => (l as f32 * gain, r as f32 * gain),
                _ => (0., 0.),
            };
            for (i, sample) in frame.iter_mut().enumerate() {
                let value = match (feed.channels, i) {
                    (1, _) => (l + r) / 2.,
                    (_, 0) => l,
                    (_, 1) => r,
                    _ => 0.,
                };
                *sample = T::from_sample(value);
            }
        }
    };
    device.build_output_stream(config, fill, |err| log::warn!("film sound: {err}"), None).ok()
}
