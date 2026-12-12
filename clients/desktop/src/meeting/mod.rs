//! A meeting, in a window of its own as Zoom has it: the preview before
//! joining (prejoin.rs), the waiting room, then the meeting (the stage,
//! stage.rs; the bars, bar.rs; menus, menus.rs, and right-click menus,
//! context.rs; Participants and Chat, panels.rs, chat.rs and its
//! conversations, convos.rs; the emoji picker, picker.rs; a theater's full
//! screen, cinema.rs). It joins as the web app's meeting page does (join.py and
//! m-room.js): the server lets the person in and signs a LiveKit token,
//! and room-core's call carries the media.

mod actions;
mod annotate;
mod asks;
mod backgrounds;
mod bar;
mod board;
mod captions;
mod chat;
mod choices;
mod cinema;
mod composer;
mod context;
mod convos;
mod dialogs;
mod drawpad;
mod events;
mod files;
mod film_bar;
mod menus;
mod motion;
mod msettings;
mod panels;
mod picker;
mod pip;
mod polls;
mod prejoin;
mod recorder;
mod render;
mod rooms;
mod stage;
mod stats;
mod theater;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Context, Entity, FocusHandle, Global, Pixels, RenderImage, ScrollHandle,
    Subscription, TitlebarOptions, UniformListScrollHandle, Window, WindowBounds, WindowDecorations, WindowOptions, px,
    size,
};
use room_core::api::Server;
use room_core::call::{Call, Person};
use room_core::camera::Camera;
use room_core::frames::Feed;
use room_core::models::{ChatMessage, MeetingConfig, Waiting};
use room_core::protocol::Meta;
use room_core::rt::io;

use self::choices::Choices;
use crate::motion::Leaving;
use crate::store::prefs;

/// Which meeting to join, on which server, as whom.
#[derive(Clone)]
pub struct Target {
    pub server: Arc<Server>,
    pub code: String,
    pub passcode: String,
    pub name: String,
}

#[derive(Clone, PartialEq)]
pub enum Phase {
    Loading,
    Prejoin,
    Joining,
    /// In the waiting room, with the host's message.
    Waiting(String),
    /// The meeting hasn't started and only its host can start it.
    WaitHost,
    In,
    /// Out, and why: "left", "ended", "removed", "denied", "elsewhere",
    /// "lost", or "error" with what went wrong.
    Ended(String, String),
}

#[derive(Clone, Copy, PartialEq)]
pub enum View {
    Gallery,
    Speaker,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Panel {
    People,
    Chat,
    Polls,
    Rooms,
    Transcript,
}

impl Panel {
    /// Chat and Participants share the sidebar's segmented head; the rest
    /// have a title and a close button, as on the web.
    pub fn tabbed(self) -> bool {
        matches!(self, Panel::People | Panel::Chat)
    }

    pub fn title(self) -> &'static str {
        match self {
            Panel::People => "Participants",
            Panel::Chat => "Chat",
            Panel::Polls => "Polls",
            Panel::Rooms => "Breakout rooms",
            Panel::Transcript => "Transcript",
        }
    }
}

/// What opens over the meeting beside the control that opened it: a
/// toolbar button's menu, or the menu of someone in Participants.
#[derive(Clone, PartialEq)]
pub enum Pop {
    Mic,
    Camera,
    React,
    More,
    Security,
    View,
    /// A host's More under Participants.
    PeopleMore,
    /// Which breakout room someone goes to, by identity.
    Assign(String),
    /// One answer or several, for a question being written.
    PollKind(usize),
    /// A drop-down's list in Settings: "mic", "speaker", "camera",
    /// "gallery" or "tone".
    Choose(&'static str),
    /// What can be done to someone, from Participants or their tile.
    Person(String),
    /// A chat message's right-click menu.
    Message(i64),
    /// Someone in the waiting room: admit or deny.
    Waiting(String),
    /// The stage's right-click menu: the view and what it shows.
    Stage,
    /// Every emoji, for a reaction or the message being written.
    Emoji(EmojiFor),
    /// Whom a new private chat can be with.
    NewChat,
    /// In a theater's full screen: where the chat sits, and its background.
    ChatLook,
    /// In a theater: a video file or a screen.
    Share,
    /// The quality of someone else's film or screen.
    Quality,
    /// How much my own film streams at.
    FilmQuality,
}

/// Where a picked emoji goes.
#[derive(Clone, Copy, PartialEq)]
pub enum EmojiFor {
    /// A reaction on this message.
    Message(i64),
    /// Into the message being written.
    Composer,
}

/// A picture on screen, and which frame of its feed it is.
struct Shown {
    count: u64,
    image: Arc<RenderImage>,
}

pub struct MeetingView {
    pub target: Target,
    pub config: Option<MeetingConfig>,
    pub phase: Phase,
    pub error: Option<String>,
    name_input: Option<Entity<InputState>>,
    pass_input: Option<Entity<InputState>>,
    chat_input: Option<Entity<TextareaState>>,
    /// How long the message being written is, in characters.
    typed: usize,
    /// Enter was pressed on a message too long for one: offer to split it.
    split_offer: bool,
    /// The emoji picker's search, while open.
    emoji_search: Option<Entity<InputState>>,
    /// Where the emoji picker is scrolled to.
    emoji_scroll: UniformListScrollHandle,
    /// The open conversation's messages, kept at the newest.
    chat_scroll: ScrollHandle,
    /// What the open picker or rename box listens to.
    pop_sub: Option<Subscription>,
    /// The preferences it runs with (choices.rs).
    pub choices: Choices,
    pub want_mic: bool,
    pub want_cam: bool,
    preview: Option<Camera>,
    self_view: Arc<Feed>,
    pub call: Option<Arc<Call>>,
    pub me: String,
    pub people: Vec<Person>,
    pub meta: Meta,
    pub view: View,
    pub page: usize,
    pub panel: Option<Panel>,
    /// The dialog open over the meeting (dialogs.rs).
    pub dialog: Option<dialogs::Dialog>,
    /// In the open dialog: the value its drop-down has chosen, and whether
    /// its list is open.
    pub dialog_pick: Option<String>,
    pub dialog_list: bool,
    /// The open dialog's text box, and what the server said was wrong.
    pub dialog_input: Option<Entity<InputState>>,
    pub dialog_error: Option<String>,
    /// The search over Participants.
    pub people_search: Option<Entity<InputState>>,
    /// What the sidebar shows (in full screen, while it is away too).
    pub side_tab: Panel,
    /// The last of Chat and Participants, where the Sidebar opens again.
    pub last_tab: Panel,
    /// The open menu, and where its control is.
    pub pop: Option<(Pop, Bounds<Pixels>)>,
    /// The menu just closed, fading out.
    pub pop_leaving: Option<Leaving<(Pop, Bounds<Pixels>)>>,
    /// When the side panel began to slide in, and the one sliding out.
    pub panel_since: Instant,
    pub panel_leaving: Option<Leaving<Panel>>,
    /// The chat message under the pointer, whose reactions drawer is out.
    pub hovered_message: Option<i64>,
    /// The message whose drawer is under the pointer, which keeps it out.
    pub drawer_hovered: Option<i64>,
    /// The message the next one answers.
    pub replying: Option<i64>,
    /// The conversation chosen (convos.rs): "everyone", "hosts", or the
    /// identity of whom it is private with. The next message goes there.
    pub talking_to: String,
    /// Private chats opened with nothing said in them yet.
    pub started: Vec<convos::Convo>,
    /// What the message box says before anything is typed, as set.
    placeholder_for: String,
    pub chat: Vec<ChatMessage>,
    /// Messages unread, by conversation.
    pub unread: HashMap<String, usize>,
    pub waiting: Vec<Waiting>,
    /// Emoji shown on someone's tile, and since when.
    pub reactions: HashMap<String, (String, Instant)>,
    /// A theater's rain of reactions and its films' news (theater.rs).
    pub theater: theater::Theater,
    /// A theater in full screen (cinema.rs).
    pub cinema: cinema::Cinema,
    /// The films' volume, apart from voices: others' and my own.
    pub film_volume: Entity<SliderState>,
    /// How solid the chat's background is in a theater's full screen.
    pub chat_shade: Entity<SliderState>,
    pub notices: Vec<motion::Notice>,
    /// The banner across the stage, if any (motion.rs).
    pub banner: Option<motion::Banner>,
    /// Breakout rooms (rooms.rs), and the media server's room I'm in.
    pub rooms: rooms::RoomsUi,
    /// Polls (polls.rs).
    pub polls: polls::PollsUi,
    /// Captions and the transcript (captions.rs).
    pub captions: captions::CaptionsUi,
    /// The whiteboard (board.rs) and the marks on shared screens (annotate.rs).
    pub board: board::BoardUi,
    pub marks: annotate::MarksUi,
    /// Recording on this computer (recorder.rs).
    pub record: recorder::RecordUi,
    /// Connection statistics, while their dialog is open (stats.rs).
    pub stats: stats::StatsUi,
    /// The meeting's own Settings dialog (msettings.rs).
    pub settings: msettings::SettingsUi,
    pub room_name: String,
    pub last_speaker: Option<String>,
    /// Who spoke lately, most recent first (not me).
    pub recent: Vec<String>,
    /// Space is held to talk while muted.
    pub talking: bool,
    /// Whose share shows when several share at once.
    pub chosen_share: Option<String>,
    /// The picture-in-picture window, while open (pip.rs).
    pub pip: Option<AnyWindowHandle>,
    /// The connection dropped and is being made again.
    pub reconnecting: bool,
    /// The microphone's level before joining, and why the camera won't show.
    pub meter: Option<room_core::sound::Meter>,
    pub camera_note: Option<String>,
    pub hide_self: bool,
    pub hide_no_video: bool,
    /// Who I pinned, on this screen only, first first.
    pub pins: Vec<String>,
    images: HashMap<String, Shown>,
    focus: FocusHandle,
    _subs: Vec<Subscription>,
}

/// The meeting windows open, by meeting ID: one window a meeting, as the
/// server knows one person a browser.
#[derive(Default)]
struct Open(HashMap<String, AnyWindowHandle>);

impl Global for Open {}

/// Opens the meeting's window, or brings it forward when it is open.
pub fn open(target: Target, cx: &mut App) {
    let code = target.code.clone();
    if let Some(handle) = cx.default_global::<Open>().0.get(&code).copied()
        && handle.update(cx, |_, window, _| window.activate_window()).is_ok()
    {
        return;
    }
    let options = WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(format!("Room meeting {}", target.code).into()),
            ..gpui_kit::component::TitleBar::title_bar_options()
        }),
        window_decorations: Some(WindowDecorations::Client),
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1280.), px(800.)), cx))),
        window_min_size: Some(size(px(640.), px(440.))),
        app_id: Some("org.hyprlab.Room".into()),
        ..gpui_kit::component::TitleBar::window_options()
    };
    let opened = gpui_kit::open_window(options, cx, |window, cx| {
        crate::palette::apply(window, cx);
        let view = cx.new(|cx| MeetingView::new(target, window, cx));
        let weak = view.downgrade();
        // Closing the window leaves the meeting.
        window.on_window_should_close(cx, move |_, cx| {
            let _ = weak.update(cx, |this, cx| this.leave_quietly(cx));
            true
        });
        view
    });
    match opened {
        Ok((handle, _)) => {
            cx.default_global::<Open>().0.insert(code, handle);
        }
        Err(err) => eprintln!("the meeting window didn't open: {err}"),
    }
}

/// A window closed by its own button, or the app quitting, still leaves
/// the meeting, so no one lingers on everyone else's screen.
impl Drop for MeetingView {
    fn drop(&mut self) {
        let Some(call) = self.call.take() else { return };
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        room_core::rt::spawn(async move {
            let _ = server.act(&code, "leave", serde_json::json!({})).await;
            let _ = server.presence(&code, false).await;
            call.leave().await;
        });
    }
}

impl MeetingView {
    fn new(target: Target, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let choices = Choices::local(&prefs(cx));
        let film_volume = cx.new(|_| SliderState::new().min(0.).max(1.).step(0.05).default_value(1.));
        let volume_sub = cx.subscribe(&film_volume, |this: &mut Self, _, event: &SliderEvent, cx| {
            let SliderEvent::Change(value) = event else { return };
            if let Some(call) = &this.call {
                call.set_film_volume(value.start());
            }
            cx.notify();
        });
        let (chat_shade, shade_sub) = cinema::shade_slider(cx);
        let mut view = Self {
            target,
            config: None,
            phase: Phase::Loading,
            error: None,
            name_input: None,
            pass_input: None,
            chat_input: None,
            typed: 0,
            split_offer: false,
            emoji_search: None,
            emoji_scroll: UniformListScrollHandle::default(),
            chat_scroll: ScrollHandle::new(),
            pop_sub: None,
            want_mic: !choices.mute_on_join,
            want_cam: !choices.video_off_on_join,
            preview: None,
            self_view: Feed::new(),
            call: None,
            me: String::new(),
            people: Vec::new(),
            meta: Meta::default(),
            view: View::Gallery,
            page: 0,
            panel: None,
            dialog: None,
            dialog_pick: None,
            dialog_list: false,
            dialog_input: None,
            dialog_error: None,
            people_search: None,
            side_tab: Panel::Chat,
            last_tab: Panel::Chat,
            pop: None,
            pop_leaving: None,
            panel_since: Instant::now(),
            panel_leaving: None,
            hovered_message: None,
            drawer_hovered: None,
            replying: None,
            talking_to: convos::EVERYONE.to_owned(),
            started: Vec::new(),
            placeholder_for: String::new(),
            chat: Vec::new(),
            unread: HashMap::new(),
            waiting: Vec::new(),
            reactions: HashMap::new(),
            theater: theater::Theater::default(),
            cinema: cinema::Cinema::default(),
            film_volume,
            chat_shade,
            notices: Vec::new(),
            banner: None,
            rooms: rooms::RoomsUi::default(),
            polls: polls::PollsUi::default(),
            captions: captions::CaptionsUi::default(),
            board: board::BoardUi::default(),
            marks: annotate::MarksUi::default(),
            record: recorder::RecordUi::default(),
            stats: stats::StatsUi::default(),
            settings: msettings::SettingsUi::default(),
            room_name: String::new(),
            last_speaker: None,
            recent: Vec::new(),
            talking: false,
            chosen_share: None,
            pip: None,
            reconnecting: false,
            meter: None,
            camera_note: None,
            hide_self: choices.hide_self,
            hide_no_video: choices.hide_non_video,
            pins: Vec::new(),
            choices,
            images: HashMap::new(),
            focus: cx.focus_handle(),
            _subs: vec![volume_sub, shade_sub],
        };
        view.load(cx);
        view.tick(cx);
        view
    }

    /// What the meeting is, before showing the preview.
    fn load(&mut self, cx: &mut Context<Self>) {
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        cx.spawn(async move |this, cx| {
            let found = io(async move {
                server.hello().await?;
                server.meeting_config(&code).await
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                match found {
                    Ok(config) => this.loaded(config, cx),
                    Err(err) => this.phase = Phase::Ended("error".into(), err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The meeting known: how to join it, by the preferences it brings, and
    /// straight in when the preview is turned off and nothing is missing.
    fn loaded(&mut self, mut config: room_core::models::MeetingConfig, cx: &mut Context<Self>) {
        // A guest's own preferences, kept on this computer, over the server's.
        if !config.signed_in
            && let Some(map) = config.prefs.as_object_mut()
        {
            map.extend(prefs(cx).meeting);
        }
        let c = Choices::new(&config, &prefs(cx));
        let video_allowed = if config.owner { config.host_video } else { config.participant_video };
        self.want_cam = !c.video_off_on_join && video_allowed;
        self.want_mic = c.join_audio && !c.mute_on_join && (!config.mute_on_entry || config.owner);
        (self.hide_self, self.hide_no_video) = (c.hide_self, c.hide_non_video);
        let straight_in = !c.always_preview
            && !self.target.name.is_empty()
            && (!config.needs_passcode || !self.target.passcode.is_empty());
        self.choices = c;
        self.config = Some(config);
        self.apply_background();
        self.phase = Phase::Prejoin;
        self.meter = room_core::sound::Meter::start();
        if self.want_cam {
            self.start_preview(cx);
        }
        if straight_in {
            self.join(cx);
        }
    }

    /// Back into the meeting after leaving it, as a fresh start: the
    /// web app reloads its page.
    pub fn rejoin(&mut self, cx: &mut Context<Self>) {
        let Some(config) = self.config.clone() else { return };
        self.chat.clear();
        self.unread.clear();
        self.started.clear();
        self.talking_to = convos::EVERYONE.to_owned();
        self.replying = None;
        self.waiting.clear();
        self.reactions.clear();
        self.pins.clear();
        self.dialog = None;
        self.panel = None;
        self.error = None;
        self.loaded(config, cx);
        cx.notify();
    }

    pub fn start_preview(&mut self, cx: &mut Context<Self>) {
        let chosen = prefs(cx);
        let (mirror, hd) = (self.choices.mirror, self.choices.hd);
        match room_core::camera::start(chosen.camera.as_deref(), self.self_view.clone(), mirror, hd) {
            Ok(camera) => {
                self.preview = Some(camera);
                self.camera_note = None;
            }
            Err(err) => {
                self.want_cam = false;
                self.camera_note = Some(err);
            }
        }
        cx.notify();
    }

    pub fn stop_preview(&mut self) {
        self.preview = None;
    }

    /// Every frame time (30 a second, 60 in a theater): new pictures from
    /// the feeds and the rain; every second, the timer and what has run its
    /// course (notices, reactions), and where my film is.
    fn tick(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut last = Instant::now();
            let mut fast = false;
            loop {
                let ms = if fast { 16 } else { 33 };
                cx.background_executor().timer(std::time::Duration::from_millis(ms)).await;
                let second = last.elapsed().as_secs() >= 1;
                if second {
                    last = Instant::now();
                }
                let Ok(()) = this.update(cx, |this, cx| {
                    fast = this.is_theater();
                    let fresh = this.refresh_images(cx);
                    this.record_scene();
                    this.settings_tick(cx);
                    let moving = (fast && this.theater.step()) | this.in_motion();
                    if second {
                        this.expire();
                        this.each_second();
                        this.rooms_second(cx);
                        this.stats_second(cx);
                    }
                    if fresh || moving || second {
                        cx.notify();
                    }
                }) else {
                    return;
                };
            }
        })
        .detach();
    }

    fn each_second(&mut self) {
        if !self.is_theater() {
            return;
        }
        let count = self.sharer().and_then(|s| s.screen.as_ref()).map_or(0, |f| f.count());
        self.theater.count_frames(count);
        self.tell_film();
    }

    fn expire(&mut self) {
        self.notices.retain(|n| n.at.elapsed() < motion::TOAST_LIFE);
        self.reactions.retain(|_, (_, at)| at.elapsed().as_secs() < 10);
    }

    /// Shows a notice at the foot of the stage for a few seconds (motion.rs).
    pub fn say(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.notice(text.into(), None, cx);
    }

    /// A notice with a button that does `then`, as the web app's toasts
    /// with an action ("Admit", "View", "Open").
    pub fn say_then(
        &mut self,
        text: impl Into<String>,
        label: &'static str,
        then: motion::Then,
        cx: &mut Context<Self>,
    ) {
        self.notice(text.into(), Some((label, then)), cx);
    }

    fn notice(&mut self, text: String, action: Option<(&'static str, motion::Then)>, cx: &mut Context<Self>) {
        self.push_notice(text, action);
        cx.notify();
    }

    /// A notice, for whoever draws next.
    pub fn push_notice(&mut self, text: String, action: Option<(&'static str, motion::Then)>) {
        self.notices.push(motion::Notice { text, at: Instant::now(), action });
        if self.notices.len() > 3 {
            self.notices.remove(0);
        }
    }

    pub fn is_host(&self) -> bool {
        matches!(self.meta.role(&self.me), "host" | "cohost")
    }

    pub fn is_owner_host(&self) -> bool {
        self.meta.role(&self.me) == "host"
    }

    pub fn myself(&self) -> Option<&Person> {
        self.people.iter().find(|p| p.local)
    }

    /// The picture to draw for a feed: `key` names it in the cache.
    pub fn image(&self, key: &str) -> Option<Arc<RenderImage>> {
        self.images.get(key).map(|s| s.image.clone())
    }

    /// New frames into pictures; true when any changed.
    fn refresh_images(&mut self, cx: &mut Context<Self>) -> bool {
        let mut feeds: Vec<(String, Arc<Feed>)> = Vec::new();
        if matches!(self.phase, Phase::Prejoin | Phase::Joining) && self.preview.is_some() {
            feeds.push(("preview".into(), self.self_view.clone()));
        }
        for person in &self.people {
            if let Some(feed) = &person.camera {
                feeds.push((format!("{}:cam", person.identity), feed.clone()));
            }
            if let Some(feed) = &person.screen {
                feeds.push((format!("{}:screen", person.identity), feed.clone()));
            }
        }
        let mut changed = false;
        for (key, feed) in &feeds {
            let count = feed.count();
            if self.images.get(key).is_some_and(|s| s.count == count) {
                continue;
            }
            let Some(frame) = feed.take() else { continue };
            let Some(buffer) = image::RgbaImage::from_raw(frame.width, frame.height, frame.bgra) else { continue };
            let image = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
            if let Some(old) = self.images.insert(key.clone(), Shown { count, image }) {
                cx.drop_image(old.image, None);
            }
            changed = true;
        }
        let gone: Vec<String> = self.images.keys().filter(|k| !feeds.iter().any(|(f, _)| f == *k)).cloned().collect();
        for key in gone {
            if let Some(old) = self.images.remove(&key) {
                cx.drop_image(old.image, None);
            }
            changed = true;
        }
        changed
    }
}
