//! Being in a meeting's room on LiveKit, as m-room.js and m-media.js are in
//! the web app: connecting with the server's token, the microphone and
//! speakers through WebRTC's own audio device module (echo cancellation
//! included), the camera and a shared screen as video sources, everyone
//! else's video as feeds the window draws, and LiveKit's events turned into
//! a few the window cares about.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use futures_util::StreamExt;
use livekit::options::{AudioEncoding, TrackPublishOptions, VideoCodec, VideoEncoding, VideoPreset};
use livekit::prelude::*;
use livekit::track::VideoQuality;
/// How sharp a copy of a video to receive.
pub use livekit::track::VideoQuality as Quality;
use livekit::webrtc::audio_source::RtcAudioSource;
use livekit::webrtc::rtp_parameters::DegradationPreference;
use livekit::webrtc::video_frame::native::VideoFrameBufferExt;
use livekit::webrtc::video_frame::{I420Buffer, VideoBuffer};
use livekit::webrtc::video_source::RtcVideoSource;
use livekit::webrtc::video_stream::native::NativeVideoStream;
use livekit::{PlatformAudio, PlayoutDeviceId, RecordingDeviceId};
use parking_lot::Mutex;
use serde_json::Value;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::AbortHandle;

use crate::camera::Camera;
use crate::e2ee::Keys;
use crate::film::Film;
use crate::frames::{Feed, SCREEN_WIDTH, TILE_WIDTH};
use crate::protocol::{Attrs, Meta, ServerMsg};
use crate::screen::Share;
use crate::system_sound::SystemSound;

/// Someone in the room as the window draws them.
#[derive(Clone)]
pub struct Person {
    pub identity: String,
    pub name: String,
    pub attrs: Attrs,
    pub local: bool,
    pub mic_on: bool,
    pub camera: Option<Arc<Feed>>,
    pub screen: Option<Arc<Feed>>,
    /// In a theater, the title of the film they play as their screen.
    pub film: Option<String>,
    /// The largest picture of their screen, as its sender sends it.
    pub screen_size: (u32, u32),
    pub speaking: bool,
    /// 0 (lost) to 3 (excellent).
    pub quality: u8,
    pub joined_at: i64,
}

pub enum CallEvent {
    /// Who is here, or what they show, changed: read `Call::people`.
    People,
    Speakers(Vec<String>),
    Meta(Meta),
    Server(ServerMsg),
    /// A message another app sent on its own topic (reactions, captions).
    Peer {
        topic: String,
        from: String,
        data: Value,
    },
    Reconnecting(bool),
    /// What the media server can do for this person changed.
    Rights,
    /// A shared screen stopped on its own (the picker was cancelled).
    ShareEnded,
    /// Someone's media key came: messages it sealed can be read now.
    KeyArrived,
    /// Out of the room: "removed", "ended", "elsewhere", "left" or "lost".
    Gone(String),
}

/// A film going out: its picture and, when it has one, its sound.
struct Playing {
    film: Arc<Film>,
    picture: LocalTrackPublication,
    sound: Option<LocalTrackPublication>,
}

struct Watched {
    feed: Arc<Feed>,
    task: AbortHandle,
}

pub struct Call {
    pub room: Room,
    audio: Option<PlatformAudio>,
    feeds: Mutex<HashMap<String, Watched>>,
    mic: Mutex<Option<LocalTrackPublication>>,
    camera: Mutex<Option<(Camera, LocalTrackPublication)>>,
    share: Mutex<Option<(Share, LocalTrackPublication)>>,
    /// The computer's sound beside my shared screen, when I share it.
    share_sound: Mutex<Option<(SystemSound, LocalTrackPublication)>>,
    film: Mutex<Option<Playing>>,
    /// The copy of a screen or film I chose to receive; None is Auto.
    screen_quality: Mutex<Option<VideoQuality>>,
    /// How much my film may send.
    film_quality: Mutex<FilmQuality>,
    /// Others' screens' sound (their films'), by track sid, played at the
    /// film volume.
    heard: Mutex<HashMap<String, RemoteAudioTrack>>,
    film_volume: Mutex<f32>,
    speakers: Mutex<Vec<String>>,
    /// My own camera, for the self view.
    pub self_view: Arc<Feed>,
    /// The meeting's end-to-end encryption (e2ee.rs).
    pub keys: Arc<Keys>,
    tx: UnboundedSender<CallEvent>,
}

/// A sealed key the server passed on (e2ee.py), which is the call's own
/// business, not the window's.
fn sealed_key(payload: &[u8]) -> Option<Value> {
    let msg: Value = serde_json::from_slice(payload).ok()?;
    (msg.get("type").and_then(Value::as_str) == Some("e2ee-key")).then_some(msg)
}

fn said(err: impl std::fmt::Display) -> String {
    err.to_string()
}

/// The computer's audio, through WebRTC's device module, which also plays
/// everyone else's audio once in a room. None where it can't start.
pub fn platform_audio() -> Option<PlatformAudio> {
    PlatformAudio::new().ok()
}

/// Into the room, encrypted end to end with `keys`: media and data both.
pub async fn connect(
    url: &str,
    token: &str,
    self_view: Arc<Feed>,
    keys: Arc<Keys>,
) -> Result<(Arc<Call>, UnboundedReceiver<CallEvent>), String> {
    let audio = platform_audio();
    let mut options = RoomOptions::default();
    options.auto_subscribe = true;
    options.adaptive_stream = false;
    options.dynacast = true;
    options.encryption = Some(keys.options());
    let (room, events) = Room::connect(url, token, options)
        .await
        .map_err(|e| format!("Couldn't reach the meeting's media server ({e})."))?;
    let (tx, rx) = unbounded_channel();
    let call = Arc::new(Call {
        room,
        audio,
        feeds: Mutex::default(),
        mic: Mutex::default(),
        camera: Mutex::default(),
        share: Mutex::default(),
        share_sound: Mutex::default(),
        film: Mutex::default(),
        screen_quality: Mutex::new(None),
        film_quality: Mutex::new(FilmQuality::High),
        heard: Mutex::default(),
        film_volume: Mutex::new(1.),
        speakers: Mutex::default(),
        self_view,
        keys,
        tx,
    });
    call.keys.start(&call.room);
    let _ = call.tx.send(CallEvent::Meta(Meta::parse(&call.room.metadata())));
    tokio::spawn(pump(call.clone(), events));
    Ok((call, rx))
}

async fn pump(call: Arc<Call>, mut events: UnboundedReceiver<RoomEvent>) {
    while let Some(event) = events.recv().await {
        if let Some(out) = call.handle(event)
            && call.tx.send(out).is_err()
        {
            return;
        }
    }
}

impl Call {
    fn handle(self: &Arc<Self>, event: RoomEvent) -> Option<CallEvent> {
        match event {
            RoomEvent::TrackSubscribed { track: RemoteTrack::Video(track), publication, participant } => {
                log::info!("video {} of {}: subscribed", publication.sid(), participant.identity());
                let screen = publication.source() == TrackSource::Screenshare;
                let widest = if screen { SCREEN_WIDTH } else { TILE_WIDTH };
                if screen {
                    let _runtime = crate::rt::runtime().enter();
                    publication.set_video_quality(self.screen_quality.lock().unwrap_or(VideoQuality::High));
                }
                self.watch(publication.sid().to_string(), track, widest);
                Some(CallEvent::People)
            }
            RoomEvent::TrackSubscribed { track: RemoteTrack::Audio(track), publication, .. }
                if publication.source() == TrackSource::ScreenshareAudio =>
            {
                self.hear(publication.sid().to_string(), track);
                Some(CallEvent::People)
            }
            RoomEvent::TrackUnsubscribed { publication, .. } | RoomEvent::TrackUnpublished { publication, .. } => {
                let sid = publication.sid().to_string();
                if let Some(watched) = self.feeds.lock().remove(&sid) {
                    watched.task.abort();
                }
                self.heard.lock().remove(&sid);
                Some(CallEvent::People)
            }
            RoomEvent::ActiveSpeakersChanged { speakers } => {
                let ids: Vec<String> = speakers.iter().map(|p| p.identity().to_string()).collect();
                *self.speakers.lock() = ids.clone();
                Some(CallEvent::Speakers(ids))
            }
            RoomEvent::RoomMetadataChanged { metadata, .. } => Some(CallEvent::Meta(Meta::parse(&metadata))),
            RoomEvent::DataReceived { payload, topic, participant, .. } => {
                let topic = topic.unwrap_or_default();
                match participant {
                    None if topic == "room" && sealed_key(&payload).is_some() => {
                        self.keys.received(&sealed_key(&payload)?).then_some(CallEvent::KeyArrived)
                    }
                    None if topic == "room" => ServerMsg::parse(&payload).map(CallEvent::Server),
                    from => {
                        let data = serde_json::from_slice(&payload).ok()?;
                        let from = from.map(|p| p.identity().to_string()).unwrap_or_default();
                        Some(CallEvent::Peer { topic, from, data })
                    }
                }
            }
            RoomEvent::ParticipantPermissionChanged { participant: Participant::Local(_), .. } => {
                Some(CallEvent::Rights)
            }
            RoomEvent::Reconnecting => Some(CallEvent::Reconnecting(true)),
            RoomEvent::Reconnected => Some(CallEvent::Reconnecting(false)),
            RoomEvent::Disconnected { reason } => Some(CallEvent::Gone(gone_word(reason).into())),
            RoomEvent::ParticipantConnected(participant)
            | RoomEvent::ParticipantAttributesChanged { participant: Participant::Remote(participant), .. } => {
                let key = participant.attributes().get("e2ee").cloned().unwrap_or_default();
                self.keys.offer(&[(participant.identity().to_string(), key)]);
                Some(CallEvent::People)
            }
            RoomEvent::ParticipantDisconnected(participant) => {
                self.keys.rotate(participant.identity().as_str(), &self.room);
                Some(CallEvent::People)
            }
            RoomEvent::LocalTrackPublished { .. } => {
                self.keys.published(&self.room);
                Some(CallEvent::People)
            }
            RoomEvent::TrackPublished { .. }
            | RoomEvent::TrackMuted { .. }
            | RoomEvent::TrackUnmuted { .. }
            | RoomEvent::LocalTrackUnpublished { .. }
            | RoomEvent::ParticipantNameChanged { .. }
            | RoomEvent::ParticipantAttributesChanged { .. }
            | RoomEvent::ConnectionQualityChanged { .. }
            | RoomEvent::Connected { .. } => Some(CallEvent::People),
            _ => None,
        }
    }

    /// Decodes a remote video into a feed, until it's unsubscribed.
    fn watch(&self, sid: String, track: RemoteVideoTrack, widest: u32) {
        let feed = Feed::new();
        let out = feed.clone();
        let task = tokio::spawn(async move {
            let mut stream = NativeVideoStream::new(track.rtc_track());
            let mut first = true;
            while let Some(frame) = stream.next().await {
                let buffer = frame.buffer.as_ref();
                if first {
                    log::info!("video {}: first picture, {}x{}", track.sid(), buffer.width(), buffer.height());
                    first = false;
                }
                match as_i420(buffer) {
                    Some(mut i420) => out.put_i420(&mut i420, widest, false),
                    None => log::warn!("video {}: a picture in a format Room doesn't read", track.sid()),
                }
            }
            log::info!("video {}: ended", track.sid());
        });
        if let Some(old) = self.feeds.lock().insert(sid, Watched { feed, task: task.abort_handle() }) {
            old.task.abort();
        }
    }

    /// A shared screen's sound (a film's, or a screen shared with its
    /// sound), played by WebRTC as any other at the film volume
    /// (vendor/webrtc-sys's `set_volume`), apart from people's voices.
    fn hear(&self, sid: String, track: RemoteAudioTrack) {
        track.rtc_track().set_volume(*self.film_volume.lock() as f64);
        self.heard.lock().insert(sid, track);
    }

    fn feed(&self, sid: &str) -> Option<Arc<Feed>> {
        self.feeds.lock().get(sid).map(|w| w.feed.clone())
    }

    pub fn local_identity(&self) -> String {
        self.room.local_participant().identity().to_string()
    }

    /// Everyone in the room, me first, then in the order they came.
    pub fn people(&self) -> Vec<Person> {
        let speaking = self.speakers.lock().clone();
        let local = self.room.local_participant();
        let me = local.identity().to_string();
        let mic_on = self.mic.lock().as_ref().is_some_and(|p| !p.is_muted());
        let camera_on = self.camera.lock().as_ref().is_some_and(|(_, p)| !p.is_muted());
        let film = self.film();
        let mut list = vec![Person {
            name: local.name(),
            attrs: Attrs::from_map(&local.attributes()),
            local: true,
            mic_on,
            camera: camera_on.then(|| self.self_view.clone()),
            screen: film.as_ref().map(|f| f.picture.clone()),
            screen_size: film.as_ref().map_or((0, 0), |f| f.size),
            film: film.map(|f| f.title.clone()),
            speaking: speaking.contains(&me),
            quality: quality(local.connection_quality()),
            joined_at: 0,
            identity: me,
        }];
        let mut others: Vec<Person> =
            self.room.remote_participants().values().map(|p| self.remote(p, &speaking)).collect();
        others.sort_by_key(|p| p.joined_at);
        list.extend(others);
        list
    }

    fn remote(&self, p: &RemoteParticipant, speaking: &[String]) -> Person {
        let identity = p.identity().to_string();
        let (mut mic_on, mut camera, mut screen, mut film, mut screen_size) = (false, None, None, None, (0, 0));
        for (sid, publication) in p.track_publications() {
            let live = !publication.is_muted();
            match publication.source() {
                TrackSource::Microphone => mic_on = live,
                TrackSource::Camera if live => camera = self.feed(sid.as_str()),
                TrackSource::Screenshare => {
                    screen = self.feed(sid.as_str());
                    film = film_title(&publication.name());
                    let size = publication.dimension();
                    screen_size = (size.0, size.1);
                }
                _ => {}
            }
        }
        Person {
            name: p.name(),
            attrs: Attrs::from_map(&p.attributes()),
            local: false,
            mic_on,
            camera,
            screen,
            film,
            screen_size,
            speaking: speaking.contains(&identity),
            quality: quality(p.connection_quality()),
            joined_at: p.joined_at(),
            identity,
        }
    }

    /// Which cameras to receive and how sharp: the tiles on screen, large
    /// ones in full, small ones at the low layer, the rest not at all.
    pub fn want_cameras(&self, shown: &HashMap<String, bool>) {
        // LiveKit sends these settings from a task on the runtime.
        let _runtime = crate::rt::runtime().enter();
        for p in self.room.remote_participants().values() {
            let want = shown.get(p.identity().as_str());
            for publication in p.track_publications().values() {
                if publication.source() != TrackSource::Camera {
                    continue;
                }
                log::info!("camera {} of {}: wanted {want:?}", publication.sid(), p.identity());
                publication.set_enabled(want.is_some());
                let large = want.copied().unwrap_or(false);
                publication.set_video_quality(if large { VideoQuality::High } else { VideoQuality::Low });
            }
        }
    }

    // ———— my microphone, camera and screen ————

    pub fn mic_on(&self) -> bool {
        self.mic.lock().as_ref().is_some_and(|p| !p.is_muted())
    }

    pub async fn set_mic(&self, on: bool) -> Result<(), String> {
        let existing = self.mic.lock().clone();
        match existing {
            Some(publication) if on => publication.unmute(),
            Some(publication) => publication.mute(),
            None if on => {
                let audio = self.audio.as_ref().ok_or("This computer's audio couldn't be opened.")?;
                let track = LocalAudioTrack::create_audio_track("microphone", audio.rtc_source());
                let options = TrackPublishOptions { source: TrackSource::Microphone, ..Default::default() };
                let local = self.room.local_participant();
                let publication = local.publish_track(LocalTrack::Audio(track), options).await.map_err(said)?;
                *self.mic.lock() = Some(publication);
            }
            None => {}
        }
        let _ = self.tx.send(CallEvent::People);
        Ok(())
    }

    pub fn camera_on(&self) -> bool {
        self.camera.lock().is_some()
    }

    /// Publishes a running camera (from the preview before joining, or new).
    pub async fn publish_camera(&self, camera: Camera) -> Result<(), String> {
        let track = LocalVideoTrack::create_video_track("camera", RtcVideoSource::Native(camera.source()));
        let options = TrackPublishOptions {
            source: TrackSource::Camera,
            simulcast: true,
            video_encoding: Some(VideoEncoding { max_bitrate: 1_700_000, max_framerate: 30.0 }),
            ..Default::default()
        };
        let local = self.room.local_participant();
        let publication = local.publish_track(LocalTrack::Video(track), options).await.map_err(said)?;
        *self.camera.lock() = Some((camera, publication));
        let _ = self.tx.send(CallEvent::People);
        Ok(())
    }

    pub async fn stop_camera(&self) {
        let taken = self.camera.lock().take();
        if let Some((camera, publication)) = taken {
            drop(camera);
            let _ = self.room.local_participant().unpublish_track(&publication.sid()).await;
        }
        let _ = self.tx.send(CallEvent::People);
    }

    pub fn camera_id(&self) -> Option<String> {
        self.camera.lock().as_ref().map(|(c, _)| c.id.clone())
    }

    pub fn set_mirror(&self, mirror: bool) {
        if let Some((camera, _)) = self.camera.lock().as_ref() {
            camera.mirror.store(mirror, Ordering::Relaxed);
        }
    }

    /// My own shared screen's picture, which a recording shows.
    pub fn my_screen(&self) -> Option<Arc<Feed>> {
        self.share.lock().as_ref().map(|(s, _)| s.picture.clone())
    }

    pub fn sharing(&self) -> bool {
        self.share.lock().is_some()
    }

    /// A screen, sharp at 15 frames a second; in a theater (`smooth`), at
    /// up to 60, as something to watch; with `sound`, the computer's sound
    /// but the meeting's own (system_sound.rs).
    pub async fn start_share(self: &Arc<Self>, smooth: bool, sound: bool) -> Result<(), String> {
        let sound = if sound { Some(crate::system_sound::start()?) } else { None };
        self.stop_film().await;
        let fps = if smooth { 60 } else { 15 };
        let share = crate::screen::start(fps);
        let ended = share.ended.clone();
        let track = LocalVideoTrack::create_video_track("screen", RtcVideoSource::Native(share.source()));
        let max_bitrate = if smooth { 8_000_000 } else { 2_500_000 };
        let options = TrackPublishOptions {
            source: TrackSource::Screenshare,
            simulcast: false,
            video_encoding: Some(VideoEncoding { max_bitrate, max_framerate: fps as f64 }),
            degradation_preference: smooth.then_some(DegradationPreference::MaintainFramerate),
            ..Default::default()
        };
        let local = self.room.local_participant();
        let publication = local.publish_track(LocalTrack::Video(track), options).await.map_err(said)?;
        *self.share.lock() = Some((share, publication));
        if let Some(sound) = sound {
            let track =
                LocalAudioTrack::create_audio_track("screen-sound", RtcAudioSource::Native(sound.source.clone()));
            let options = TrackPublishOptions {
                source: TrackSource::ScreenshareAudio,
                dtx: false,
                red: false,
                audio_encoding: Some(AudioEncoding { max_bitrate: 128_000 }),
                ..Default::default()
            };
            let publication = local.publish_track(LocalTrack::Audio(track), options).await.map_err(said)?;
            *self.share_sound.lock() = Some((sound, publication));
        }
        let call = self.clone();
        tokio::spawn(async move {
            while call.sharing() {
                if ended.load(Ordering::Relaxed) {
                    call.stop_share().await;
                    let _ = call.tx.send(CallEvent::ShareEnded);
                    return;
                }
                tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            }
        });
        let _ = self.tx.send(CallEvent::People);
        Ok(())
    }

    pub async fn stop_share(&self) {
        let taken = self.share.lock().take();
        if let Some((share, publication)) = taken {
            drop(share);
            let _ = self.room.local_participant().unpublish_track(&publication.sid()).await;
        }
        let sound = self.share_sound.lock().take();
        if let Some((sound, publication)) = sound {
            drop(sound);
            let _ = self.room.local_participant().unpublish_track(&publication.sid()).await;
        }
        let _ = self.tx.send(CallEvent::People);
    }

    // ———— a theater's film ————

    pub fn film(&self) -> Option<Arc<Film>> {
        self.film.lock().as_ref().map(|p| p.film.clone())
    }

    /// Plays a film for everyone, in place of a shared screen: its picture
    /// at its own frame rate in three sizes, its sound in stereo.
    pub async fn play_film(&self, film: Arc<Film>) -> Result<(), String> {
        self.stop_share().await;
        self.stop_film().await;
        let local = self.room.local_participant();
        let name = format!("film:{}", film.title);
        let picture = self.publish_picture(&film).await?;
        let sound = if film.info.sound {
            let track = LocalAudioTrack::create_audio_track(&name, RtcAudioSource::Native(film.audio.clone()));
            let options = TrackPublishOptions {
                source: TrackSource::ScreenshareAudio,
                dtx: false,
                red: false,
                audio_encoding: Some(AudioEncoding { max_bitrate: 128_000 }),
                ..Default::default()
            };
            Some(local.publish_track(LocalTrack::Audio(track), options).await.map_err(said)?)
        } else {
            None
        };
        film.set_volume(self.film_volume());
        film.play()?;
        *self.film.lock() = Some(Playing { film, picture, sound });
        let _ = self.tx.send(CallEvent::People);
        Ok(())
    }

    /// A film's picture, published at the stream quality chosen.
    async fn publish_picture(&self, film: &Film) -> Result<LocalTrackPublication, String> {
        let local = self.room.local_participant();
        let name = format!("film:{}", film.title);
        let (w, h) = film.size;
        let quality = *self.film_quality.lock();
        let picture = LocalVideoTrack::create_video_track(&name, RtcVideoSource::Native(film.video.clone()));
        let options = TrackPublishOptions {
            source: TrackSource::Screenshare,
            simulcast: true,
            simulcast_layers: Some(film_layers(w.min(h))),
            video_codec: VideoCodec::VP8,
            video_encoding: Some(VideoEncoding { max_bitrate: film_bitrate_at(w, h, quality), max_framerate: 60.0 }),
            degradation_preference: Some(DegradationPreference::MaintainFramerate),
            ..Default::default()
        };
        local.publish_track(LocalTrack::Video(picture), options).await.map_err(said)
    }

    pub fn film_quality(&self) -> FilmQuality {
        *self.film_quality.lock()
    }

    /// Another stream quality: the picture goes out again at it, as the
    /// web app republishes it. Answers the new bitrate.
    pub async fn set_film_quality(&self, quality: FilmQuality) -> Result<u64, String> {
        *self.film_quality.lock() = quality;
        let Some(film) = self.film() else { return Ok(0) };
        let old = self.film.lock().as_ref().map(|p| p.picture.sid());
        if let Some(sid) = old {
            let _ = self.room.local_participant().unpublish_track(&sid).await;
        }
        let picture = self.publish_picture(&film).await?;
        if let Some(playing) = self.film.lock().as_mut() {
            playing.picture = picture;
        }
        let _ = self.tx.send(CallEvent::People);
        Ok(film_bitrate_at(film.size.0, film.size.1, quality))
    }

    pub async fn stop_film(&self) {
        let taken = self.film.lock().take();
        let Some(playing) = taken else { return };
        playing.film.pause();
        let local = self.room.local_participant();
        for publication in std::iter::once(playing.picture).chain(playing.sound) {
            let _ = local.unpublish_track(&publication.sid()).await;
        }
        let _ = self.tx.send(CallEvent::People);
    }

    /// The copy of shared screens and films to receive: one of their
    /// layers, or None for Auto (the best the connection takes).
    pub fn set_screen_quality(&self, choice: Option<VideoQuality>) {
        *self.screen_quality.lock() = choice;
        let quality = choice.unwrap_or(VideoQuality::High);
        let _runtime = crate::rt::runtime().enter();
        for p in self.room.remote_participants().values() {
            for publication in p.track_publications().values() {
                if publication.source() == TrackSource::Screenshare {
                    publication.set_video_quality(quality);
                }
            }
        }
    }

    pub fn screen_quality(&self) -> Option<VideoQuality> {
        *self.screen_quality.lock()
    }

    /// The copies `who`'s shared screen or film comes in, largest first,
    /// as (quality, width, height, bits a second).
    pub fn screen_layers(&self, who: &str) -> Vec<(VideoQuality, u32, u32, u32)> {
        let Some(person) = self.room.remote_participants().values().find(|p| p.identity().as_str() == who).cloned()
        else {
            return Vec::new();
        };
        let publications = person.track_publications();
        let screen = publications.values().find(|p| p.source() == TrackSource::Screenshare);
        screen.map(|p| p.layers()).unwrap_or_default()
    }

    /// The volume of films, 0 to 1, apart from people's voices: everyone
    /// else's, and my own on my speakers.
    pub fn set_film_volume(&self, volume: f32) {
        *self.film_volume.lock() = volume;
        for track in self.heard.lock().values() {
            track.rtc_track().set_volume(volume as f64);
        }
        if let Some(film) = self.film() {
            film.set_volume(volume);
        }
    }

    pub fn film_volume(&self) -> f32 {
        *self.film_volume.lock()
    }

    // ———— messages, devices, leaving ————

    /// A message to the other apps in the room on `topic` (reactions...).
    /// A message on `topic` to only the people named, as the web app's
    /// publishData with destinationIdentities (a whiteboard for a newcomer).
    pub async fn send_peer_to(&self, topic: &str, data: &Value, to: &[String]) {
        let packet = DataPacket {
            payload: serde_json::to_vec(data).unwrap_or_default(),
            topic: Some(topic.to_owned()),
            reliable: true,
            destination_identities: to.iter().map(|id| ParticipantIdentity(id.clone())).collect(),
        };
        let _ = self.room.local_participant().publish_data(packet).await;
    }

    pub async fn send_peer(&self, topic: &str, data: &Value, reliable: bool) {
        let packet = DataPacket {
            payload: serde_json::to_vec(data).unwrap_or_default(),
            topic: Some(topic.to_owned()),
            reliable,
            ..Default::default()
        };
        let _ = self.room.local_participant().publish_data(packet).await;
    }

    pub fn microphones(&self) -> Vec<(String, String)> {
        let Some(audio) = &self.audio else { return Vec::new() };
        audio.recording_devices().map(|d| (d.id.as_str().to_owned(), d.name.clone())).collect()
    }

    pub fn speakers(&self) -> Vec<(String, String)> {
        let Some(audio) = &self.audio else { return Vec::new() };
        audio.playout_devices().map(|d| (d.id.as_str().to_owned(), d.name.clone())).collect()
    }

    /// WebRTC's processing of the microphone, as Settings chose it.
    pub fn set_processing(&self, noise: bool, echo: bool, gain: bool) {
        let Some(audio) = &self.audio else { return };
        let _ = audio.set_noise_suppression(noise, false);
        let _ = audio.set_echo_cancellation(echo, false);
        let _ = audio.set_auto_gain_control(gain, false);
    }

    pub fn use_microphone(&self, id: &str) -> Result<(), String> {
        let _runtime = crate::rt::runtime().enter();
        let audio = self.audio.as_ref().ok_or("No audio")?;
        audio.switch_recording_device(&RecordingDeviceId::from_unchecked_guid(id)).map_err(said)
    }

    pub fn use_speaker(&self, id: &str) -> Result<(), String> {
        let _runtime = crate::rt::runtime().enter();
        let audio = self.audio.as_ref().ok_or("No audio")?;
        audio.switch_playout_device(&PlayoutDeviceId::from_unchecked_guid(id)).map_err(said)
    }

    pub async fn leave(&self) {
        self.stop_share().await;
        self.stop_film().await;
        self.camera.lock().take();
        let _ = self.room.close().await;
        for (_, watched) in self.feeds.lock().drain() {
            watched.task.abort();
        }
        self.heard.lock().clear();
    }
}

/// The title of a film from its track's name ("film:<title>"), as the web
/// app names it; None for a screen.
pub fn film_title(name: &str) -> Option<String> {
    let title = name.strip_prefix("film:")?;
    Some(if title.is_empty() { "A video".to_owned() } else { title.to_owned() })
}

/// The top copy's bitrate: about 0.08 bits a pixel at 60 frames a second,
/// as the web app's "High".
pub fn film_bitrate(w: u32, h: u32) -> u64 {
    film_bitrate_at(w, h, FilmQuality::High)
}

/// How much a film may send, as the web app's stream quality (m-film.js
/// QUALITIES): bits per pixel per frame at 60 frames a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FilmQuality {
    Maximum,
    High,
    Standard,
}

impl FilmQuality {
    pub const ALL: [FilmQuality; 3] = [FilmQuality::Maximum, FilmQuality::High, FilmQuality::Standard];

    pub fn name(self) -> &'static str {
        match self {
            FilmQuality::Maximum => "Maximum",
            FilmQuality::High => "High",
            FilmQuality::Standard => "Standard",
        }
    }

    fn per_pixel(self) -> f64 {
        match self {
            FilmQuality::Maximum => 0.12,
            FilmQuality::High => 0.08,
            FilmQuality::Standard => 0.045,
        }
    }
}

pub fn film_bitrate_at(w: u32, h: u32, quality: FilmQuality) -> u64 {
    ((w as f64 * h as f64 * 60. * quality.per_pixel()) as u64).clamp(1_500_000, 25_000_000)
}

/// The smaller copies for slower connections, by the picture's short side.
fn film_layers(short: u32) -> Vec<VideoPreset> {
    let preset = |width, height, max_bitrate, max_framerate| VideoPreset {
        encoding: VideoEncoding { max_bitrate, max_framerate },
        width,
        height,
    };
    let mut found = Vec::new();
    if short > 400 {
        found.push(preset(640, 360, 900_000, 30.));
    }
    if short > 800 {
        found.push(preset(1280, 720, 3_000_000, 60.));
    }
    found
}

/// A decoded frame as I420, whatever buffer the decoder gave.
fn as_i420(buffer: &dyn VideoBuffer) -> Option<I420Buffer> {
    if let Some(native) = buffer.as_native() {
        return Some(native.to_i420());
    }
    if let Some(i420) = buffer.as_i420() {
        return Some(i420.to_i420());
    }
    buffer.as_nv12().map(|nv12| nv12.to_i420())
}

fn quality(q: ConnectionQuality) -> u8 {
    match q {
        ConnectionQuality::Excellent => 3,
        ConnectionQuality::Good => 2,
        ConnectionQuality::Poor => 1,
        _ => 0,
    }
}

fn gone_word(reason: livekit::DisconnectReason) -> &'static str {
    match reason {
        livekit::DisconnectReason::ParticipantRemoved => "removed",
        livekit::DisconnectReason::RoomDeleted | livekit::DisconnectReason::RoomClosed => "ended",
        livekit::DisconnectReason::DuplicateIdentity => "elsewhere",
        livekit::DisconnectReason::ClientInitiated => "left",
        _ => "lost",
    }
}

#[cfg(test)]
mod tests {
    use super::{film_bitrate, film_title};

    #[test]
    fn a_film_is_a_screen_named_film() {
        assert_eq!(film_title("film:The Movie").as_deref(), Some("The Movie"));
        assert_eq!(film_title("film:").as_deref(), Some("A video"));
        assert_eq!(film_title("screen"), None);
    }

    #[test]
    fn a_film_is_sent_at_a_rate_its_size_needs() {
        assert_eq!(film_bitrate(1920, 1080), 9_953_280);
        assert_eq!(film_bitrate(320, 180), 1_500_000);
        assert_eq!(film_bitrate(7680, 4320), 25_000_000);
    }
}
