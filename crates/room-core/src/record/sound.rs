//! The recording's sound, as the browser's (m-rec-audio.js): every
//! microphone and shared screen's sound in the room, mine included, each
//! read from its track into the mix. Sounds come and go with the tracks
//! while the recording runs: `follow` is called whenever they change.

use std::collections::HashMap;
use std::sync::Arc;

use futures_util::StreamExt;
use livekit::prelude::*;
use livekit::webrtc::audio_stream::native::NativeAudioStream;
use livekit::webrtc::prelude::RtcAudioTrack;
use parking_lot::Mutex;
use tokio::task::AbortHandle;

use super::Mix;

#[derive(Default)]
pub struct Sounds {
    taps: Mutex<HashMap<String, AbortHandle>>,
}

fn audio_tracks(room: &Room) -> HashMap<String, RtcAudioTrack> {
    let mut found = HashMap::new();
    for person in room.remote_participants().values() {
        for publication in person.track_publications().values() {
            if let Some(RemoteTrack::Audio(track)) = publication.track() {
                found.insert(publication.sid().to_string(), track.rtc_track());
            }
        }
    }
    for publication in room.local_participant().track_publications().values() {
        if let Some(LocalTrack::Audio(track)) = publication.track() {
            found.insert(publication.sid().to_string(), track.rtc_track());
        }
    }
    found
}

impl Sounds {
    /// Reads the room's sounds into `mix`, adding new ones and dropping
    /// those gone.
    pub fn follow(&self, room: &Room, mix: &Arc<Mix>) {
        let live = audio_tracks(room);
        let mut taps = self.taps.lock();
        taps.retain(|sid, task| {
            let keep = live.contains_key(sid);
            if !keep {
                task.abort();
                mix.forget(sid);
            }
            keep
        });
        for (sid, track) in live {
            if taps.contains_key(&sid) {
                continue;
            }
            let (mix, key) = (mix.clone(), sid.clone());
            let task = crate::rt::runtime().spawn(async move {
                let mut stream = NativeAudioStream::new(track, 48_000, 2);
                while let Some(frame) = stream.next().await {
                    mix.push(&key, &frame.data);
                }
            });
            taps.insert(sid, task.abort_handle());
        }
    }

    pub fn stop(&self) {
        for (_, task) in self.taps.lock().drain() {
            task.abort();
        }
    }
}

impl Drop for Sounds {
    fn drop(&mut self) {
        self.stop();
    }
}
