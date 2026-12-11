//! What happens in the room: LiveKit's events from room-core's call, and
//! the server's messages, handled as the web app's m-notices.js does.

use std::collections::HashMap;

use gpui_kit::Context;
use room_core::call::CallEvent;
use room_core::protocol::ServerMsg;
use room_core::rt::io;
use serde_json::Value;
use tokio::sync::mpsc::UnboundedReceiver;

use super::cinema::Show;
use super::{MeetingView, Phase, View};

impl MeetingView {
    pub fn listen(&mut self, mut events: UnboundedReceiver<CallEvent>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            while let Some(event) = events.recv().await {
                if this.update(cx, |this, cx| this.on_event(event, cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn on_event(&mut self, event: CallEvent, cx: &mut Context<Self>) {
        match event {
            CallEvent::People => {
                self.refresh_people();
                self.record_follow();
            }
            CallEvent::Speakers(ids) => {
                if let Some(first) = ids.iter().find(|id| **id != self.me) {
                    self.last_speaker = Some(first.clone());
                }
                // The people who spoke lately, most recent first, kept on
                // the gallery's first page.
                for id in ids.iter().filter(|id| **id != self.me) {
                    self.recent.retain(|r| r != id);
                    self.recent.insert(0, id.clone());
                }
                self.recent.truncate(8);
                for p in &mut self.people {
                    p.speaking = ids.contains(&p.identity);
                }
                self.want_cameras();
            }
            CallEvent::Meta(meta) => {
                let was_host = self.is_host();
                self.meta = meta;
                self.recording_news();
                if self.is_host() && !was_host {
                    self.load_waiting(cx);
                }
                self.rooms_changed();
            }
            CallEvent::Server(msg) => self.on_server(msg, cx),
            CallEvent::Peer { topic, from, data } if topic == "reaction" => {
                if let Some(emoji) = data.get("emoji").and_then(Value::as_str).filter(|e| e.len() <= 16) {
                    if self.is_theater() {
                        self.rain(&from, emoji);
                    }
                    self.reactions.insert(from, (emoji.to_owned(), std::time::Instant::now()));
                }
            }
            CallEvent::Peer { topic, from, data } if topic == "film" => self.film_news(from, &data),
            CallEvent::Peer { topic, from, data } if topic == "caption" => self.caption_news(&from, &data),
            CallEvent::Peer { topic, from, data } if topic == "wb" => self.board_news(&from, &data),
            CallEvent::Peer { topic, from, data } if topic == "anno" => self.marks_news(&from, &data),
            CallEvent::Peer { topic, from, data } if topic == "caption-want" => self.caption_want(&from, &data),
            CallEvent::Peer { .. } => {}
            // A chip in the top bar while it lasts, as on the web.
            CallEvent::Reconnecting(on) => self.reconnecting = on,
            CallEvent::Rights => {}
            CallEvent::ShareEnded => {}
            CallEvent::KeyArrived => self.reopen_chat(),
            CallEvent::Gone(why) => self.gone(&why, cx),
        }
        cx.notify();
    }

    pub fn refresh_people(&mut self) {
        let Some(call) = &self.call else { return };
        let hands: Vec<String> =
            self.people.iter().filter(|p| !p.attrs.hand.is_empty()).map(|p| p.identity.clone()).collect();
        let before: Vec<String> = self.people.iter().map(|p| p.identity.clone()).collect();
        self.people = call.people();
        // The host's choice: a chime as people come and go.
        if self.meta.on("sound_on_join") && !before.is_empty() {
            let came = self.people.iter().any(|p| !before.contains(&p.identity));
            let went = before.iter().any(|id| !self.people.iter().any(|p| &p.identity == id));
            if came {
                room_core::sound::play(room_core::sound::Sound::Join);
            } else if went {
                room_core::sound::play(room_core::sound::Sound::Leave);
            }
        }
        // Hosts hear about a hand going up, as on the web.
        if self.is_host() {
            let raised: Vec<String> = self
                .people
                .iter()
                .filter(|p| !p.local && !p.attrs.hand.is_empty() && !hands.contains(&p.identity))
                .map(|p| format!("{} raised their hand", p.name))
                .collect();
            for text in raised {
                self.push_notice(text, Some(("View", super::motion::Then::People)));
            }
        }
        // The marks follow the share on screen.
        let showing = self
            .shares()
            .into_iter()
            .map(|s| s.0)
            .find(|id| *id != self.me && Some(id) == self.chosen_share.as_ref())
            .or_else(|| self.shares().into_iter().map(|s| s.0).rfind(|id| *id != self.me));
        self.marks_follow(showing.as_deref());
        self.want_cameras();
    }

    /// Asks the media server for the cameras on screen only: large ones in
    /// full, the rest at the small layer, as the web app's adaptive stream.
    pub fn want_cameras(&self) {
        let Some(call) = &self.call else { return };
        let (shown, large) = self.on_stage();
        let wanted: HashMap<String, bool> = shown.into_iter().map(|id| (id.clone(), large.contains(&id))).collect();
        call.want_cameras(&wanted);
    }

    fn on_server(&mut self, msg: ServerMsg, cx: &mut Context<Self>) {
        match msg {
            ServerMsg::Chat { message } | ServerMsg::ChatUpdate { message } => {
                if !self.chat.iter().any(|m| m.id == message.id) {
                    self.count_unread(&message);
                }
                self.add_chat(message);
            }
            ServerMsg::Ended => self.gone("ended", cx),
            ServerMsg::Removed => self.gone("removed", cx),
            ServerMsg::ToWaiting => {
                self.leave_quietly(cx);
                self.phase = Phase::Waiting("The host moved you to the waiting room.".into());
            }
            ServerMsg::Waiting => self.load_waiting(cx),
            ServerMsg::Host { identity, name } => {
                let text = if identity == self.me {
                    "You are now the host.".into()
                } else {
                    format!("{name} is now the host.")
                };
                self.say(text, cx);
            }
            ServerMsg::Muted { what, from } => {
                let text = if what == "camera" { "stopped your video" } else { "muted you" };
                self.say(format!("{} {text}.", or_host(&from)), cx);
                self.refresh_people();
            }
            ServerMsg::MutedAll { from } => self.say(format!("{} muted everyone.", or_host(&from)), cx),
            ServerMsg::Ask { what, from } => self.open_dialog(super::dialogs::Dialog::Ask(what, from), cx),
            ServerMsg::Suspended => self.say("The host has paused everyone's video, audio and sharing.", cx),
            ServerMsg::Broadcast { from, text } => {
                self.banner(format!("{}: {text}", or_host(&from)), Vec::new(), Some(std::time::Duration::from_secs(15)))
            }
            ServerMsg::Poll { poll } => self.poll_news(poll, false, cx),
            ServerMsg::PollResults { poll } => self.poll_news(poll, true, cx),
            ServerMsg::BreakoutMove { .. } => self.move_rooms(cx),
            ServerMsg::BreakoutClosing { seconds } => self.rooms_closing(seconds, cx),
            ServerMsg::Help { from, room } => self.help_asked(&from, room),
            ServerMsg::Rights | ServerMsg::Other => {}
        }
    }

    /// Out of the room for good, saying why.
    fn gone(&mut self, why: &str, cx: &mut Context<Self>) {
        if matches!(self.phase, Phase::Ended(..) | Phase::Waiting(_)) {
            return;
        }
        self.leave_quietly(cx);
        self.phase = Phase::Ended(why.into(), String::new());
    }

    /// Into or out of a breakout room: a new token, a new room.
    pub fn move_rooms(&mut self, cx: &mut Context<Self>) {
        self.board = super::board::BoardUi::default();
        self.marks = super::annotate::MarksUi::default();
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        if let Some(call) = self.call.take() {
            room_core::rt::spawn(async move { call.leave().await });
        }
        self.people.clear();
        cx.spawn(async move |this, cx| {
            let entry = io(async move { server.fresh_token(&code).await }).await;
            let _ = this.update(cx, |this, cx| match entry {
                Ok(entry) => {
                    this.want_cam = false;
                    this.entered(entry, cx);
                    this.say("You moved to another room.", cx);
                }
                Err(err) => this.gone(&err.to_string(), cx),
            });
        })
        .detach();
    }

    pub fn load_waiting(&mut self, cx: &mut Context<Self>) {
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        cx.spawn(async move |this, cx| {
            let found = io(async move { server.waiting(&code).await }).await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(list) = found {
                    let more = list.len() > this.waiting.len();
                    this.waiting = list;
                    if let Some(newest) = this.waiting.last().filter(|_| more).cloned() {
                        let text = format!("{} is in the waiting room", newest.name);
                        this.say_then(text, "Admit", super::motion::Then::Admit(newest.identity), cx);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Who is drawn now, and who of them large.
    pub fn on_stage(&self) -> (Vec<String>, Vec<String>) {
        let tiles = self.tiles();
        match self.cinema_shows() {
            Some(Show::Film) => return (Vec::new(), Vec::new()),
            Some(Show::FilmPeople) => return (tiles.iter().map(|p| p.identity.clone()).collect(), Vec::new()),
            Some(Show::People) => {}
            None if self.is_theater() => return (self.theater_strip(), Vec::new()),
            None => {}
        }
        if self.sharer().is_some() && !self.is_theater() {
            return (tiles.iter().take(6).map(|p| p.identity.clone()).collect(), Vec::new());
        }
        match self.view {
            View::Speaker => {
                let main = self.speaker().map(|p| p.identity.clone());
                let all = tiles.iter().take(8).map(|p| p.identity.clone()).collect();
                (all, main.into_iter().collect())
            }
            View::Gallery => {
                let page = self.page_of(&tiles);
                let large =
                    if page.len() <= 4 { page.iter().map(|p| p.identity.clone()).collect() } else { Vec::new() };
                (page.iter().map(|p| p.identity.clone()).collect(), large)
            }
        }
    }
}

fn or_host(name: &str) -> &str {
    if name.is_empty() { "The host" } else { name }
}
