//! The preferences a meeting runs with (Settings, Audio & video): the
//! account's, which the server hands over with the meeting (options.py
//! PREFS), so they are the same as in the web app; a guest's are this
//! computer's where it keeps them (store.rs), the server's defaults
//! otherwise.

use room_core::accounts::Prefs;
use room_core::models::MeetingConfig;
use serde_json::Value;

#[derive(Clone)]
pub struct Choices {
    pub mute_on_join: bool,
    pub video_off_on_join: bool,
    pub join_audio: bool,
    pub always_preview: bool,
    pub confirm_leave: bool,
    pub mirror: bool,
    pub hd: bool,
    pub show_names: bool,
    pub hide_self: bool,
    pub hide_non_video: bool,
    pub per_page: usize,
    pub noise_suppression: bool,
    pub echo_cancellation: bool,
    pub auto_gain: bool,
    /// Captions on from joining.
    pub captions: bool,
    /// Hold Space to talk while muted.
    pub push_to_talk: bool,
    /// A chime when a chat message comes.
    pub chat_sound: bool,
}

impl Choices {
    pub fn new(config: &MeetingConfig, local: &Prefs) -> Self {
        // A guest's own, kept on this computer, over the server's defaults.
        let mut kept = config.prefs.as_object().cloned().unwrap_or_default();
        if !config.signed_in {
            kept.extend(local.meeting.clone());
        }
        let prefs = Value::Object(kept);
        let flag = |key: &str, default: bool| prefs.get(key).and_then(Value::as_bool).unwrap_or(default);
        let mut choices = Self {
            mute_on_join: flag("mute_on_join", false),
            video_off_on_join: flag("video_off_on_join", false),
            join_audio: flag("join_audio", true),
            always_preview: flag("always_preview", true),
            confirm_leave: flag("confirm_leave", true),
            mirror: flag("mirror", true),
            hd: flag("hd", false),
            show_names: flag("show_names", true),
            hide_self: flag("hide_self", false),
            hide_non_video: flag("hide_non_video", false),
            per_page: prefs.get("gallery_size").and_then(Value::as_u64).map_or(25, |n| n as usize).clamp(4, 49),
            noise_suppression: flag("noise_suppression", true),
            echo_cancellation: flag("echo_cancellation", true),
            auto_gain: flag("auto_gain", true),
            captions: flag("captions", false),
            push_to_talk: flag("push_to_talk", false),
            chat_sound: flag("chat_sound", true),
        };
        if !config.signed_in {
            choices.mute_on_join = local.join_muted;
            choices.video_off_on_join = local.join_video_off;
            choices.mirror = local.mirror;
            choices.hide_self = local.hide_self;
            choices.hide_non_video = local.hide_no_video;
        }
        choices
    }

    /// Before the meeting's own answer arrives: this computer's.
    pub fn local(local: &Prefs) -> Self {
        let config: MeetingConfig = serde_json::from_value(serde_json::json!({
            "code": "", "pretty": "", "topic": "", "host": "", "needsPasscode": false, "owner": false,
            "signedIn": false, "name": "", "signalPort": 0, "hostVideo": true, "participantVideo": true,
            "muteOnEntry": false,
        }))
        .expect("a complete config");
        Self::new(&config, local)
    }
}
