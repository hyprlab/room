//! Joins a meeting from the command line, with the test camera, and says
//! who is there: a check of the whole path (API, LiveKit, video) without a
//! window.
//!
//!   ROOM_FAKE_CAMERA=1 cargo run --example smoke -- URL host EMAIL PASSWORD [SECONDS]
//!   ROOM_FAKE_CAMERA=1 cargo run --example smoke -- URL guest CODE PASSCODE [SECONDS]
//!
//! With ROOM_FILM=FILE the host opens a theater and plays that file in it.
//! With ROOM_CHAT=TEXT, once someone else is there, it says TEXT to
//! everyone, then privately to each other person.

use std::time::Duration;

use room_core::api::Server;
use room_core::call::{self, CallEvent};
use room_core::cookies::Jar;
use room_core::frames::Feed;
use serde_json::json;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [url, mode, a, b] = &args[..4] else { panic!("usage: URL host|guest A B [SECONDS]") };
    let seconds: u64 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(20);
    room_core::rt::runtime().block_on(run(url.clone(), mode.clone(), a.clone(), b.clone(), seconds));
}

async fn run(url: String, mode: String, a: String, b: String, seconds: u64) {
    let server = Server::new(&url, Jar::default());
    println!("hello: {:?}", server.hello().await.map(|h| h.name));
    let (code, passcode, name) = if mode == "host" {
        println!("signed in as {:?}", server.sign_in(&a, &b).await.map(|m| m.name));
        let theater = std::env::var_os("ROOM_FILM").is_some();
        let meeting = server
            .create_meeting(&json!({"instant": true, "topic": "Desktop smoke", "theater": theater}))
            .await
            .unwrap();
        println!("meeting {} passcode {}", meeting.code, meeting.passcode);
        (meeting.code, meeting.passcode, "Desktop host".to_owned())
    } else {
        (a, b, "Desktop guest".to_owned())
    };
    let config = server.meeting_config(&code).await.unwrap();
    println!("config: topic {:?} owner {}", config.topic, config.owner);
    let entry = server.join(&code, &name, &passcode).await.unwrap();
    println!("entry: {}", entry.state);
    if entry.state != "in" {
        return;
    }
    let feed = Feed::new();
    let keys = room_core::e2ee::Keys::new(server.clone(), code.clone());
    let (call, mut events) =
        call::connect(&server.signal_url(config.signal_port), &entry.token, feed.clone(), keys).await.unwrap();
    server.presence(&code, true).await.unwrap();
    let camera = room_core::camera::start(None, feed.clone(), true, true).unwrap();
    call.publish_camera(camera).await.unwrap();
    println!("mic: {:?}", call.set_mic(true).await);
    if let Some(path) = std::env::var_os("ROOM_FILM") {
        let film = room_core::film::Film::open(std::path::Path::new(&path)).unwrap();
        println!("film: {:?} sent at {:?}", film.info, film.size);
        println!("playing: {:?}", call.play_film(film).await);
    }
    if let Ok(text) = std::env::var("ROOM_CHAT") {
        tokio::spawn(chat(call.clone(), server.clone(), code.clone(), text));
    }
    let end = tokio::time::Instant::now() + Duration::from_secs(seconds);
    loop {
        tokio::select! {
            _ = tokio::time::sleep_until(end) => break,
            event = events.recv() => match event {
                Some(CallEvent::People) => {
                    for p in call.people() {
                        let frames = p.camera.as_ref().map(|f| f.count()).unwrap_or(0);
                        println!("  {} {} mic={} camera frames={} role={}", p.identity, p.name, p.mic_on, frames, p.attrs.role);
                    }
                }
                Some(CallEvent::Meta(meta)) => println!("meta: topic {:?} roles {:?}", meta.topic, meta.roles),
                Some(CallEvent::Gone(why)) => { println!("gone: {why}"); break }
                Some(_) => {}
                None => break,
            }
        }
    }
    if let Some(film) = call.film() {
        println!("film at {:.1}s, playing {}, frames {}", film.position(), film.playing(), film.picture.count());
    }
    for p in call.people() {
        let (camera, screen) = (p.camera.as_ref().map(|f| f.count()), p.screen.as_ref().map(|f| f.count()));
        println!("end: {} camera frames={} screen frames={}", p.name, camera.unwrap_or(0), screen.unwrap_or(0));
    }
    let _ = server.act(&code, "leave", json!({})).await;
    call.leave().await;
}

/// Says `text` to everyone, then privately to each other person, once
/// someone else has come and their keys with them.
async fn chat(call: std::sync::Arc<call::Call>, server: std::sync::Arc<Server>, code: String, text: String) {
    while call.people().iter().all(|p| p.local) {
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    tokio::time::sleep(Duration::from_secs(10)).await;
    let mut to = vec![("everyone".to_owned(), text.clone())];
    for p in call.people().into_iter().filter(|p| !p.local) {
        to.push((p.identity, format!("{text}, just between us")));
    }
    for (who, said) in to {
        let Some(body) = call.keys.seal_message(&who, &json!({"t": said})) else {
            println!("chat: no key for {who} yet");
            continue;
        };
        println!("chat to {who}: {:?}", server.send_chat(&code, &who, &body, None).await.map(|m| m.id));
    }
}
