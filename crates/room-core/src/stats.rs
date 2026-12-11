//! Connection statistics, as the web app's dialog shows them (m-stats.js):
//! what this computer sends (its camera's layers, audio, screen, the round
//! trip, loss and jitter), what it receives, and each person's connection
//! and camera. Counters come from WebRTC; rates are what they grew by
//! since the last look.

use std::collections::HashMap;
use std::time::Instant;

use livekit::prelude::*;
use livekit::webrtc::stats::RtcStats;

use crate::call::Call;

/// One look at the counters.
#[derive(Clone, Default)]
pub struct Snapshot {
    pub at: Option<Instant>,
    /// The camera's layers sent: width, height, frames a second, bytes.
    pub layers: Vec<(u32, u32, f64, u64)>,
    pub codec: String,
    pub camera_on: bool,
    pub mic_bytes: Option<u64>,
    pub screen_bytes: Option<u64>,
    pub round_trip: Option<f64>,
    pub packets_sent: u64,
    pub packets_lost: i64,
    pub jitter: Option<f64>,
    /// Video streams coming in, and every byte received.
    pub streams: usize,
    pub received: u64,
    /// Each other person: identity and the camera's size, if it comes.
    pub cameras: HashMap<String, (u32, u32)>,
}

/// What one sending track's counters say.
#[derive(Default)]
struct Sent {
    layers: Vec<(u32, u32, f64, u64)>,
    bytes: u64,
    round_trip: Option<f64>,
    packets: u64,
    lost: i64,
    jitter: Option<f64>,
}

fn outbound(stats: &[RtcStats]) -> Sent {
    let mut sent = Sent::default();
    for s in stats {
        match s {
            RtcStats::OutboundRtp(o) => {
                sent.bytes += o.sent.bytes_sent;
                sent.packets += o.sent.packets_sent;
                if o.outbound.frame_width > 0 {
                    sent.layers.push((
                        o.outbound.frame_width,
                        o.outbound.frame_height,
                        o.outbound.frames_per_second,
                        o.sent.bytes_sent,
                    ));
                }
            }
            RtcStats::RemoteInboundRtp(r) => {
                sent.round_trip = Some(r.remote_inbound.round_trip_time);
                sent.lost += r.received.packets_lost;
                sent.jitter = Some(r.received.jitter);
            }
            _ => {}
        }
    }
    sent.layers.sort_by_key(|l| std::cmp::Reverse(l.0));
    sent
}

fn codec(stats: &[RtcStats]) -> String {
    stats
        .iter()
        .find_map(|s| match s {
            RtcStats::Codec(c) if c.codec.mime_type.starts_with("video/") => {
                Some(c.codec.mime_type.replace("video/", ""))
            }
            _ => None,
        })
        .unwrap_or_default()
}

fn inbound(stats: &[RtcStats]) -> (u64, Option<(u32, u32)>) {
    let (mut bytes, mut size) = (0, None);
    for s in stats {
        if let RtcStats::InboundRtp(i) = s {
            bytes += i.inbound.bytes_received;
            if i.inbound.frame_width > 0 {
                size = Some((i.inbound.frame_width, i.inbound.frame_height));
            }
        }
    }
    (bytes, size)
}

impl Call {
    /// The counters now.
    pub async fn snapshot(&self) -> Snapshot {
        let mut snap = Snapshot { at: Some(Instant::now()), ..Snapshot::default() };
        let local = self.room.local_participant();
        for publication in local.track_publications().values() {
            let Some(track) = publication.track() else { continue };
            let Ok(stats) = track.get_stats().await else { continue };
            let sent = outbound(&stats);
            let network = |snap: &mut Snapshot, sent: &Sent| {
                snap.round_trip = sent.round_trip.or(snap.round_trip);
                (snap.packets_sent, snap.packets_lost, snap.jitter) = (sent.packets, sent.lost, sent.jitter);
            };
            match publication.source() {
                TrackSource::Camera if !publication.is_muted() => {
                    snap.camera_on = true;
                    snap.codec = codec(&stats);
                    network(&mut snap, &sent);
                    snap.layers = sent.layers;
                }
                TrackSource::Microphone if !publication.is_muted() => {
                    snap.mic_bytes = Some(sent.bytes);
                    if !snap.camera_on {
                        network(&mut snap, &sent);
                    }
                }
                TrackSource::Screenshare => snap.screen_bytes = Some(sent.bytes),
                _ => {}
            }
        }
        for (identity, p) in self.room.remote_participants() {
            for publication in p.track_publications().values() {
                let Some(track) = publication.track() else { continue };
                let Ok(stats) = track.get_stats().await else { continue };
                let (bytes, size) = inbound(&stats);
                snap.received += bytes;
                if publication.source() == TrackSource::Camera && !publication.is_muted() {
                    snap.streams += 1;
                    if let Some(size) = size {
                        snap.cameras.insert(identity.to_string(), size);
                    }
                }
            }
        }
        snap
    }
}

impl Call {
    /// How loud my microphone is now, 0 to 1, as WebRTC hears it; 0 while
    /// it is off.
    pub async fn mic_level(&self) -> f64 {
        let local = self.room.local_participant();
        for publication in local.track_publications().values() {
            if publication.source() != TrackSource::Microphone || publication.is_muted() {
                continue;
            }
            let Some(track) = publication.track() else { continue };
            let Ok(stats) = track.get_stats().await else { continue };
            for s in stats {
                if let RtcStats::MediaSource(m) = s {
                    return m.audio.audio_level;
                }
            }
        }
        0.
    }
}

/// Bits a second between two counts `seconds` apart, as "N kbps".
pub fn kbps(before: u64, now: u64, seconds: f64) -> String {
    if seconds <= 0. {
        return "0 kbps".into();
    }
    format!("{} kbps", (now.saturating_sub(before) as f64 * 8. / seconds / 1000.).round())
}

#[cfg(test)]
mod tests {
    use super::kbps;

    #[test]
    fn rates_read_as_the_web_writes_them() {
        assert_eq!(kbps(0, 250_000, 2.), "1000 kbps");
        assert_eq!(kbps(10, 5, 2.), "0 kbps");
        assert_eq!(kbps(0, 1, 0.), "0 kbps");
    }
}
