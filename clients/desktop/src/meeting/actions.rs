//! What the person does: joining, the microphone, the camera, sharing, a
//! raised hand and reactions, chat, the host's controls (one call each to
//! /api/m/<code>/do, as the web app's), and leaving.

use std::sync::Arc;

use gpui_kit::{ClipboardItem, Context};
use room_core::call::Call;
use room_core::models::{ChatMessage, Entry};
use room_core::rt::io;
use serde_json::{Value, json};

use super::{MeetingView, Panel, Phase};
use crate::store::prefs;

impl MeetingView {
    pub fn join(&mut self, cx: &mut Context<Self>) {
        let name = match &self.name_input {
            Some(input) => input.read(cx).value().trim().to_owned(),
            None => self.target.name.clone(),
        };
        if name.is_empty() {
            self.error = Some("Enter your name to join.".into());
            return cx.notify();
        }
        if let Some(pass) = &self.pass_input {
            self.target.passcode = pass.read(cx).value().trim().to_owned();
        }
        self.target.name = name;
        self.error = None;
        self.phase = Phase::Joining;
        cx.notify();
        self.ask_in(cx);
    }

    /// Asks the server to let me in; answers with the room, the waiting
    /// room, or waiting for the host, as join.py decides.
    fn ask_in(&mut self, cx: &mut Context<Self>) {
        let (server, t) = (self.target.server.clone(), self.target.clone());
        cx.spawn(async move |this, cx| {
            let entry = io(async move { server.join(&t.code, &t.name, &t.passcode).await }).await;
            let _ = this.update(cx, |this, cx| match entry {
                Ok(entry) => this.entered(entry, cx),
                Err(err) => {
                    this.phase = Phase::Prejoin;
                    this.error = Some(err.to_string());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn entered(&mut self, entry: Entry, cx: &mut Context<Self>) {
        match entry.state.as_str() {
            "in" => self.connect(entry, cx),
            "waiting" => {
                self.phase = Phase::Waiting(entry.message);
                self.wait(cx);
            }
            "wait_host" => {
                self.phase = Phase::WaitHost;
                self.wait(cx);
            }
            "ended" => self.phase = Phase::Ended("ended".into(), String::new()),
            _ => self.phase = Phase::Ended("denied".into(), String::new()),
        }
        cx.notify();
    }

    /// Asks again every few seconds while waiting.
    fn wait(&mut self, cx: &mut Context<Self>) {
        let (server, t) = (self.target.server.clone(), self.target.clone());
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(std::time::Duration::from_secs(3)).await;
                let Ok(phase) = this.update(cx, |this, _| this.phase.clone()) else { return };
                let (server, t) = (server.clone(), t.clone());
                let answer = match phase {
                    Phase::Waiting(_) => io(async move { server.lobby(&t.code).await }).await,
                    Phase::WaitHost => io(async move { server.join(&t.code, &t.name, &t.passcode).await }).await,
                    _ => return,
                };
                let Ok(entry) = answer else { continue };
                let unchanged = matches!(
                    (&phase, entry.state.as_str()),
                    (Phase::Waiting(_), "waiting") | (Phase::WaitHost, "wait_host")
                );
                if !unchanged {
                    let _ = this.update(cx, |this, cx| this.entered(entry, cx));
                    return;
                }
            }
        })
        .detach();
    }

    /// Into the LiveKit room with the server's token.
    fn connect(&mut self, entry: Entry, cx: &mut Context<Self>) {
        let Some(config) = self.config.clone() else { return };
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        let url = server.signal_url(config.signal_port);
        let feed = self.self_view.clone();
        self.me = entry.identity.clone();
        self.room_name = entry.room.clone();
        self.phase = Phase::Joining;
        let keys = room_core::e2ee::Keys::new(server.clone(), code.clone());
        cx.spawn(async move |this, cx| {
            let connected = io(async move { room_core::call::connect(&url, &entry.token, feed, keys).await }).await;
            let _ = this.update(cx, |this, cx| match connected {
                Ok((call, events)) => {
                    this.phase = Phase::In;
                    this.meter = None;
                    this.call = Some(call.clone());
                    this.load_polls(cx);
                    this.captions_joined(cx);
                    this.ask_for_board(cx);
                    this.listen(events, cx);
                    this.publish_start(call, cx);
                    let server = server.clone();
                    room_core::rt::spawn(async move {
                        let _ = server.presence(&code, true).await;
                    });
                    this.load_chat(cx);
                    this.set_panel(Some(Panel::Chat), cx);
                }
                Err(err) => {
                    this.phase = Phase::Prejoin;
                    this.error = Some(err);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The microphone and camera as chosen in the preview.
    fn publish_start(&mut self, call: Arc<Call>, cx: &mut Context<Self>) {
        let (mic, camera) = (self.want_mic, if self.want_cam { self.preview.take() } else { None });
        self.preview = None;
        let (mic_device, speaker) = (prefs(cx).microphone, prefs(cx).speaker);
        let c = self.choices.clone();
        cx.spawn(async move |this, cx| {
            let result = io(async move {
                if let Some(id) = mic_device {
                    let _ = call.use_microphone(&id);
                }
                // The speaker chosen in the menu or Settings, as the microphone.
                if let Some(id) = speaker {
                    let _ = call.use_speaker(&id);
                }
                call.set_processing(c.noise_suppression, c.echo_cancellation, c.auto_gain);
                if let Some(camera) = camera {
                    call.publish_camera(camera).await?;
                }
                if mic {
                    call.set_mic(true).await?;
                }
                Ok::<(), String>(())
            })
            .await;
            if let Err(err) = result {
                let _ = this.update(cx, |this, cx| this.say(err, cx));
            }
        })
        .detach();
    }

    // ———— microphone, camera, screen ————

    pub fn toggle_mic(&mut self, cx: &mut Context<Self>) {
        let Some(call) = self.call.clone() else {
            self.want_mic = !self.want_mic;
            return cx.notify();
        };
        let on = !call.mic_on();
        if on && !self.is_host() && !self.meta.allowed("allow_unmute") {
            return self.say("The host has muted you. Raise your hand to ask to speak.", cx);
        }
        self.run(async move { call.set_mic(on).await }, cx);
    }

    pub fn toggle_camera(&mut self, cx: &mut Context<Self>) {
        let Some(call) = self.call.clone() else {
            self.want_cam = !self.want_cam;
            if self.want_cam {
                self.start_preview(cx)
            } else {
                self.stop_preview()
            }
            return cx.notify();
        };
        if call.camera_on() {
            return self.run(
                async move {
                    call.stop_camera().await;
                    Ok(())
                },
                cx,
            );
        }
        if !self.is_host() && !self.meta.allowed("allow_video") {
            return self.say("The host has turned off participants' video.", cx);
        }
        self.use_camera(prefs(cx).camera, cx);
    }

    /// Starts (or switches to) the camera `id`.
    pub fn use_camera(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        let Some(call) = self.call.clone() else { return };
        let (feed, mirror, hd) = (self.self_view.clone(), self.choices.mirror, self.choices.hd);
        self.run(
            async move {
                call.stop_camera().await;
                let camera = room_core::camera::start(id.as_deref(), feed, mirror, hd)?;
                call.publish_camera(camera).await
            },
            cx,
        );
    }

    /// Share: in a theater, a choice of a video file or a screen, unless
    /// one is showing, which it stops.
    pub fn share_clicked(&mut self, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        let showing = self.call.as_ref().is_some_and(|c| c.sharing() || c.film().is_some());
        if self.is_theater() && !showing {
            return self.open_pop(super::Pop::Share, "btn-share", window, cx);
        }
        if let Some(call) = self.call.clone().filter(|c| c.film().is_some()) {
            return self.run(
                async move {
                    call.stop_film().await;
                    Ok(())
                },
                cx,
            );
        }
        self.toggle_share(cx);
    }

    pub fn toggle_share(&mut self, cx: &mut Context<Self>) {
        self.share_with(false, cx);
    }

    /// Share the screen, with its sound or not; or stop sharing it.
    pub fn share_with(&mut self, sound: bool, cx: &mut Context<Self>) {
        let Some(call) = self.call.clone() else { return };
        if call.sharing() {
            return self.run(
                async move {
                    call.stop_share().await;
                    Ok(())
                },
                cx,
            );
        }
        let only_host = self.meta.state.get("share").and_then(Value::as_str) == Some("host");
        if only_host && !self.is_host() {
            return self.say("Only the host can share in this meeting.", cx);
        }
        // One at a time, unless the host allows several: a host may share
        // over someone, after asking; anyone else is told.
        let several = self.meta.state.get("multi_share").and_then(Value::as_bool).unwrap_or(false);
        if let Some(other) = self.sharer().filter(|s| !s.local && !several).map(|s| s.name.clone()) {
            if !self.is_host() {
                return self.say(format!("{other} is sharing. Only one person can share at a time."), cx);
            }
            let text = format!("{other} is sharing. Your screen will show as well.");
            return self.confirm("Share your screen?".into(), text, "Share", super::asks::Confirm::Share(sound), cx);
        }
        self.start_share(sound, cx);
    }

    /// Shares my screen, as the platform's picker lets me choose it.
    pub fn start_share(&mut self, sound: bool, cx: &mut Context<Self>) {
        let Some(call) = self.call.clone() else { return };
        let smooth = self.is_theater();
        self.run(async move { call.start_share(smooth, sound).await }, cx);
    }

    /// Runs `job` on the network runtime; says what went wrong, if anything.
    pub fn run<F>(&mut self, job: F, cx: &mut Context<Self>)
    where
        F: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        cx.spawn(async move |this, cx| {
            let result = io(job).await;
            let _ = this.update(cx, |this, cx| {
                if let Err(err) = result {
                    this.say(err, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ———— the server's actions ————

    /// One action (control.py, moderation.py), its refusal shown.
    pub fn act(&mut self, action: &'static str, data: Value, cx: &mut Context<Self>) {
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        self.run(async move { server.act(&code, action, data).await.map(|_| ()).map_err(|e| e.to_string()) }, cx);
    }

    pub fn my_hand(&self) -> bool {
        self.myself().is_some_and(|p| !p.attrs.hand.is_empty())
    }

    pub fn react(&mut self, emoji: &str, cx: &mut Context<Self>) {
        if !self.is_host() && !self.meta.allowed("reactions") {
            return self.say("The host has turned reactions off.", cx);
        }
        self.reactions.insert(self.me.clone(), (emoji.to_owned(), std::time::Instant::now()));
        if self.is_theater() {
            let me = self.me.clone();
            self.rain(&me, emoji);
        }
        if let Some(call) = self.call.clone() {
            let data = json!({"emoji": emoji});
            room_core::rt::spawn(async move { call.send_peer("reaction", &data, false).await });
        }
        cx.notify();
    }

    pub fn copy_invite(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(self.invite_link()));
        self.say("Invite link copied", cx);
    }

    // ———— chat ————

    pub fn load_chat(&mut self, cx: &mut Context<Self>) {
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        cx.spawn(async move |this, cx| {
            let found = io(async move { server.chat_history(&code).await }).await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(list) = found {
                    this.chat = list.into_iter().map(|m| this.opened(m)).collect();
                    this.chat_scroll.scroll_to_bottom();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// A message as it arrived, opened with the meeting's keys when they
    /// have come.
    fn opened(&self, mut m: ChatMessage) -> ChatMessage {
        if !m.deleted {
            m.content = self.call.as_ref().and_then(|c| c.keys.open_message(&m.from, &m.to, &m.body));
        }
        m
    }

    /// A key came: the messages it seals open now.
    pub fn reopen_chat(&mut self) {
        let sealed: Vec<ChatMessage> =
            self.chat.iter().filter(|m| m.content.is_none() && !m.deleted).cloned().collect();
        for m in sealed {
            self.add_chat(m);
        }
    }

    pub fn add_chat(&mut self, message: ChatMessage) {
        let message = self.opened(message);
        match self.chat.iter_mut().find(|m| m.id == message.id) {
            Some(old) => *old = message,
            None => {
                // Down to it when it is mine, or when the newest were in
                // sight; not while I read back.
                let (at, end) = (self.chat_scroll.offset().y, self.chat_scroll.max_offset().y);
                if message.from == self.me || -at >= end - gpui_kit::px(60.) {
                    self.chat_scroll.scroll_to_bottom();
                }
                self.chat.push(message);
            }
        }
    }

    // ———— leaving ————

    /// Out of the meeting: the server told, the room closed.
    pub fn leave_quietly(&mut self, cx: &mut Context<Self>) {
        self.close_call(false, cx);
    }

    /// Ends the meeting for everyone first when `end`, then leaves it.
    fn close_call(&mut self, end: bool, cx: &mut Context<Self>) {
        self.preview = None;
        self.board = super::board::BoardUi::default();
        self.marks = super::annotate::MarksUi::default();
        self.close_pip(cx);
        self.stop_recording(cx);
        let Some(call) = self.call.take() else { return };
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        room_core::rt::spawn(async move {
            if end {
                let _ = server.act(&code, "end", json!({})).await;
            } else {
                let _ = server.act(&code, "leave", json!({})).await;
                let _ = server.presence(&code, false).await;
            }
            call.leave().await;
        });
        self.people.clear();
        cx.notify();
    }

    /// Leave, or end it for everyone, and say so, as the web app does:
    /// from there, Rejoin or Back to Room.
    pub fn leave(&mut self, end: bool, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        let _ = window;
        self.close_call(end, cx);
        self.dialog = None;
        self.phase = Phase::Ended(if end { "ended" } else { "left" }.into(), String::new());
        cx.notify();
    }
}
