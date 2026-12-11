//! Small sounds made on the spot, as the web app's m-sound.js: a chime
//! for chat, a rising or falling pair for someone joining or leaving, and
//! a tone to test the speaker. No files: sine notes that swell in a
//! fiftieth of a second and fade away, played on the computer's speaker.

use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    Chime,
    Join,
    Leave,
    Test,
}

/// A note: its pitch, when it starts, how long it lasts, how loud.
type Note = (f32, f32, f32, f32);

fn notes(sound: Sound) -> Vec<Note> {
    match sound {
        Sound::Chime => vec![(880., 0., 0.18, 0.12), (1320., 0.09, 0.22, 0.12)],
        Sound::Join => vec![(660., 0., 0.15, 0.12), (990., 0.12, 0.2, 0.12)],
        Sound::Leave => vec![(990., 0., 0.15, 0.12), (660., 0.12, 0.2, 0.12)],
        Sound::Test => {
            [523., 659., 784., 1047.].iter().enumerate().map(|(i, f)| (*f, i as f32 * 0.22, 0.3, 0.2)).collect()
        }
    }
}

/// The sound as samples at `rate` a second, one channel.
pub fn render(sound: Sound, rate: u32) -> Vec<f32> {
    let list = notes(sound);
    let end = list.iter().map(|(_, start, length, _)| start + length + 0.05).fold(0., f32::max);
    let mut out = vec![0f32; (end * rate as f32) as usize];
    for (freq, start, length, volume) in list {
        let first = (start * rate as f32) as usize;
        let count = (length * rate as f32) as usize;
        for i in 0..count {
            let t = i as f32 / rate as f32;
            // A swell over 20 ms, then a fall to a ten-thousandth by the end.
            let rise = (t / 0.02).min(1.);
            let fall = if t > 0.02 { (0.0001f32).powf((t - 0.02) / (length - 0.02).max(0.001)) } else { 1. };
            let sample = (2. * std::f32::consts::PI * freq * t).sin() * volume * rise * fall;
            if let Some(slot) = out.get_mut(first + i) {
                *slot += sample;
            }
        }
    }
    out
}

/// Plays `sound` on the default speaker, on a thread of its own; quietly
/// does nothing where there is none.
pub fn play(sound: Sound) {
    std::thread::spawn(move || {
        let _ = play_now(sound);
    });
}

fn play_now(sound: Sound) -> Option<()> {
    let device = cpal::default_host().default_output_device()?;
    let supported = device.default_output_config().ok()?;
    let config = supported.config();
    let channels = config.channels as usize;
    let samples = render(sound, config.sample_rate);
    let length = Duration::from_secs_f32(samples.len() as f32 / config.sample_rate as f32);
    let mut at = 0;
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => device.build_output_stream(
            config,
            move |data: &mut [f32], _| {
                for frame in data.chunks_mut(channels) {
                    let v = samples.get(at).copied().unwrap_or(0.);
                    at += 1;
                    frame.fill(v);
                }
            },
            |_| {},
            None,
        ),
        cpal::SampleFormat::I16 => device.build_output_stream(
            config,
            move |data: &mut [i16], _| {
                for frame in data.chunks_mut(channels) {
                    let v = samples.get(at).copied().unwrap_or(0.);
                    at += 1;
                    frame.fill((v * i16::MAX as f32) as i16);
                }
            },
            |_| {},
            None,
        ),
        _ => return None,
    }
    .ok()?;
    stream.play().ok()?;
    std::thread::sleep(length + Duration::from_millis(150));
    Some(())
}

/// The microphone's level before joining, for the meter under the
/// preview (in the meeting, WebRTC's own reports it): the default input,
/// listened to while this lives.
pub struct Meter {
    level: std::sync::Arc<std::sync::atomic::AtomicU32>,
    _stream: cpal::Stream,
}

impl Meter {
    pub fn start() -> Option<Meter> {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicU32, Ordering};
        let device = cpal::default_host().default_input_device()?;
        let supported = device.default_input_config().ok()?;
        let level = Arc::new(AtomicU32::new(0));
        let kept = level.clone();
        let rms = move |data: &[f32]| {
            let sum: f32 = data.iter().map(|v| v * v).sum();
            let value = (sum / data.len().max(1) as f32).sqrt();
            kept.store(value.to_bits(), Ordering::Relaxed);
        };
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => {
                device.build_input_stream(supported.config(), move |d: &[f32], _| rms(d), |_| {}, None)
            }
            cpal::SampleFormat::I16 => device.build_input_stream(
                supported.config(),
                move |d: &[i16], _| rms(&d.iter().map(|v| *v as f32 / i16::MAX as f32).collect::<Vec<_>>()),
                |_| {},
                None,
            ),
            _ => return None,
        }
        .ok()?;
        stream.play().ok()?;
        Some(Meter { level, _stream: stream })
    }

    /// How loud, 0 to 1.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(std::sync::atomic::Ordering::Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::{Sound, render};

    #[test]
    fn a_chime_is_two_short_notes_that_fade() {
        let samples = render(Sound::Chime, 48_000);
        assert!(samples.len() > 48_000 * 3 / 10 && samples.len() < 48_000 * 4 / 10);
        assert!(samples.iter().all(|s| s.abs() <= 0.25));
        assert!(samples.last().unwrap().abs() < 0.001);
    }
}
