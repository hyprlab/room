//! Audio & video, as the web app's section (settings/av.html), and first the
//! camera, microphone and speaker this computer uses, which it keeps itself
//! (store.rs). Signed out, the joining choices are this computer's too.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, div, px};
use room_core::camera::CameraInfo;
use room_core::rt::io;
use serde_json::json;

use super::SettingsDialog;
use crate::palette::Palette;
use crate::store::{prefs, update};
use crate::ui::{check, hint, setting_label};

#[derive(Default)]
pub struct Devices {
    cameras: Vec<CameraInfo>,
    mics: Vec<(String, String)>,
    speakers: Vec<(String, String)>,
}

const JOINING: [&str; 5] = ["always_preview", "join_audio", "mute_on_join", "video_off_on_join", "confirm_leave"];
const VIDEO: [&str; 6] = ["mirror", "hd", "low_light", "show_names", "hide_self", "hide_non_video"];
const AUDIO: [&str; 4] = ["noise_suppression", "echo_cancellation", "auto_gain", "push_to_talk"];
const CHAT: [&str; 2] = ["chat_sound", "captions"];

impl SettingsDialog {
    pub fn find_devices(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let found = io(async move {
                let audio = room_core::call::platform_audio();
                let (mics, speakers) = match &audio {
                    Some(a) => (
                        a.recording_devices().map(|d| (d.id.as_str().to_owned(), d.name.clone())).collect(),
                        a.playout_devices().map(|d| (d.id.as_str().to_owned(), d.name.clone())).collect(),
                    ),
                    None => Default::default(),
                };
                Devices { cameras: room_core::camera::list(), mics, speakers }
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                this.devices = Some(found);
                cx.notify();
            });
        })
        .detach();
    }

    fn devices_part(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(devices) = &self.devices else {
            return hint(p, "Looking for cameras and microphones…");
        };
        let chosen = prefs(cx);
        let none = || vec![(String::new(), "None found".to_owned())];
        let or_none = |list: Vec<(String, String)>| if list.is_empty() { none() } else { list };
        let first = |list: &Vec<(String, String)>, kept: Option<String>| kept.unwrap_or_else(|| list[0].0.clone());
        let cameras = or_none(devices.cameras.iter().map(|c| (c.id.clone(), c.name.clone())).collect());
        let (mics, speakers) = (or_none(devices.mics.clone()), or_none(devices.speakers.clone()));
        let (cam_now, mic_now, spk_now) =
            (first(&cameras, chosen.camera), first(&mics, chosen.microphone), first(&speakers, chosen.speaker));
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(self.dropdown(
                p,
                ("camera", "Camera"),
                cameras,
                &cam_now,
                |_, v, cx| update(cx, |s| s.prefs.camera = Some(v)),
                cx,
            ))
            .child(self.dropdown(
                p,
                ("mic", "Microphone"),
                mics,
                &mic_now,
                |_, v, cx| update(cx, |s| s.prefs.microphone = Some(v)),
                cx,
            ))
            .child(self.dropdown(
                p,
                ("speaker", "Speaker"),
                speakers,
                &spk_now,
                |_, v, cx| update(cx, |s| s.prefs.speaker = Some(v)),
                cx,
            ))
            .child(hint(p, "Remembered on this computer."))
    }

    /// Signed out: what this computer joins meetings with.
    fn local_joining(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let chosen = prefs(cx);
        let row = |id: &'static str, text: &'static str, on: bool, flip: fn(&mut room_core::accounts::Prefs)| {
            div().child(check(p, id, text, on).on_click(move |_, _, cx| update(cx, |s| flip(&mut s.prefs))))
        };
        div()
            .child(row("local-muted", "Mute my microphone when joining", chosen.join_muted, |p| {
                p.join_muted = !p.join_muted
            }))
            .child(row("local-video", "Turn off my video when joining", chosen.join_video_off, |p| {
                p.join_video_off = !p.join_video_off
            }))
            .child(row("local-mirror", "Mirror my video", chosen.mirror, |p| p.mirror = !p.mirror))
    }

    pub fn media_pane(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let pane =
            div().flex().flex_col().child(setting_label(p, "Devices").mt(px(0.))).child(self.devices_part(p, cx));
        if self.data.is_none() {
            return pane.child(setting_label(p, "Joining")).child(self.local_joining(p, cx));
        }
        let size = self.data.as_ref().and_then(|d| d.prefs.get("gallery_size")).and_then(|v| v.as_i64()).unwrap_or(25);
        let sizes = [9, 16, 25, 49].map(|n| (n.to_string(), n.to_string())).to_vec();
        let gallery = self.dropdown(
            p,
            ("gallery", "People per page in gallery view"),
            sizes,
            &size.to_string(),
            |this, v, cx| this.set("prefs", "gallery_size".into(), json!(v.parse::<i64>().unwrap_or(25)), cx),
            cx,
        );
        let group = |keys: &[&str], cx: &mut Context<Self>| {
            div().children(keys.iter().map(|k| self.flag_row(p, "prefs", k, cx)).collect::<Vec<_>>())
        };
        pane.child(setting_label(p, "Joining"))
            .child(group(&JOINING, cx))
            .child(setting_label(p, "Video"))
            .child(group(&VIDEO, cx))
            .child(div().mt(px(8.)).w(px(300.)).child(gallery))
            .child(setting_label(p, "Audio"))
            .child(group(&AUDIO, cx))
            .child(setting_label(p, "Chat and captions"))
            .child(group(&CHAT, cx))
            .child(
                div()
                    .mt(px(10.))
                    .child(hint(p, "These are your account's, the same in the web app and on every computer.")),
            )
    }
}
