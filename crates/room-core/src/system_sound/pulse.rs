//! Through PulseAudio's server: each other app's output stream recorded on
//! its own (`parec --monitor-stream`), the streams found with `pactl`, and
//! mixed on a clock of 10 ms.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use livekit::webrtc::audio_source::native::NativeAudioSource;

use super::RATE;
use crate::record::Mix;

fn listing() -> Option<String> {
    let out = Command::new("pactl").args(["list", "sink-inputs"]).env("LC_ALL", "C").output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn available() -> bool {
    listing().is_some() && Command::new("parec").arg("--version").output().is_ok()
}

/// The output streams in `pactl list sink-inputs` that aren't `own_pid`'s.
pub fn others(listing: &str, own_pid: u32) -> Vec<u32> {
    let mut found = Vec::new();
    let mut current: Option<(u32, Option<u32>)> = None;
    let close = |c: Option<(u32, Option<u32>)>, found: &mut Vec<u32>| {
        if let Some((id, pid)) = c
            && pid != Some(own_pid)
        {
            found.push(id);
        }
    };
    for line in listing.lines() {
        let line = line.trim();
        if let Some(id) = line.strip_prefix("Sink Input #").and_then(|n| n.trim().parse().ok()) {
            close(current.take(), &mut found);
            current = Some((id, None));
        } else if let Some(pid) = line.strip_prefix("application.process.id = ")
            && let Some(c) = current.as_mut()
        {
            c.1 = pid.trim_matches('"').parse().ok();
        }
    }
    close(current, &mut found);
    found
}

fn record(id: u32, mix: Arc<Mix>) -> Option<Child> {
    let mut child = Command::new("parec")
        .arg(format!("--monitor-stream={id}"))
        .args(["--format=s16le", "--rate=48000", "--channels=2", "--raw", "--latency-msec=20"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let key = id.to_string();
    std::thread::spawn(move || {
        let mut raw = vec![0u8; 960 * 4];
        while out.read_exact(&mut raw).is_ok() {
            let samples: Vec<i16> = raw.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
            mix.push(&key, &samples);
        }
        mix.forget(&key);
    });
    Some(child)
}

pub fn start(source: NativeAudioSource, stop: Arc<AtomicBool>) -> Result<(), String> {
    let mix = Arc::new(Mix::default());
    let (st, m) = (stop.clone(), mix.clone());
    std::thread::Builder::new()
        .name("room-sound-streams".into())
        .spawn(move || follow(st, m))
        .map_err(|e| e.to_string())?;
    std::thread::Builder::new()
        .name("room-sound-out".into())
        .spawn(move || send(stop, mix, source))
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn stop_child(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Records each other app's stream, as they come and go.
fn follow(stop: Arc<AtomicBool>, mix: Arc<Mix>) {
    let me = std::process::id();
    let mut recording: HashMap<u32, Child> = HashMap::new();
    while !stop.load(Ordering::Relaxed) {
        let now = listing().map(|l| others(&l, me)).unwrap_or_default();
        let mut gone = Vec::new();
        for (id, child) in recording.iter_mut() {
            if !now.contains(id) || child.try_wait().ok().flatten().is_some() {
                gone.push(*id);
            }
        }
        for id in gone {
            if let Some(child) = recording.remove(&id) {
                stop_child(child);
            }
        }
        for id in now {
            if let Entry::Vacant(e) = recording.entry(id)
                && let Some(child) = record(id, mix.clone())
            {
                e.insert(child);
            }
        }
        std::thread::sleep(Duration::from_millis(1500));
    }
    recording.into_values().for_each(stop_child);
}

/// 10 ms of the mix at a time into the track, on the clock.
fn send(stop: Arc<AtomicBool>, mix: Arc<Mix>, source: NativeAudioSource) {
    let per = RATE / 100;
    let mut out = super::Samples::new(source);
    let started = Instant::now();
    let mut n: u64 = 0;
    while !stop.load(Ordering::Relaxed) {
        n += 1;
        if let Some(wait) = (started + Duration::from_millis(n * 10)).checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
        out.push(&mix.take(per as usize * 2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run where a PulseAudio server (or PipeWire's) has another app
    /// playing: `cargo test -p room-core pulse -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs a PulseAudio server with something playing"]
    fn hears_other_apps() {
        let found = others(&listing().expect("pactl answers"), std::process::id());
        assert!(!found.is_empty(), "something plays");
        let mix = Arc::new(Mix::default());
        let children: Vec<Child> = found.iter().filter_map(|id| record(*id, mix.clone())).collect();
        std::thread::sleep(Duration::from_millis(1500));
        let loudest = mix.take(48_000).iter().map(|s| (*s as i32).abs()).max().unwrap_or(0);
        children.into_iter().for_each(stop_child);
        println!("streams {}, loudest {loudest}", found.len());
        assert!(loudest > 100, "what plays is heard");
    }

    #[test]
    fn every_stream_but_mine() {
        let listing = "Sink Input #41\n\tDriver: protocol-native.c\n\tProperties:\n\t\tapplication.name = \"Firefox\"\n\t\tapplication.process.id = \"900\"\nSink Input #42\n\tProperties:\n\t\tapplication.process.id = \"123\"\nSink Input #43\n\tProperties:\n\t\tmedia.name = \"x\"\n";
        assert_eq!(others(listing, 123), vec![41, 43]);
    }
}
