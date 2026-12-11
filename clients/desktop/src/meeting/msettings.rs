//! The meeting's own Settings, as the web app's dialog (meeting/settings.html,
//! m-settings.js): Audio, Video, Background and General, open before the
//! meeting and during it. A change applies at once and is kept, on the
//! account when signed in and on this computer for a guest, as the web app
//! keeps a guest's in the browser.

use std::time::Instant;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, ImageSource, ObjectFit, SharedString, div, img, px};
use serde_json::{Value, json};

use super::choices::Choices;
use super::dialogs::Dialog;
use super::{MeetingView, Pop};
use crate::palette::Palette;
use crate::store::{prefs, update};
use crate::ui::{checkbox, ghost, label, menu_choice, menu_panel, segment, segmented, select_box};

const TABS: [(&str, &str); 4] =
    [("audio", "Audio"), ("video", "Video"), ("background", "Background"), ("general", "General")];

const SKIN: [(&str, &str); 6] = [
    ("", "Default"),
    ("1f3fb", "Light"),
    ("1f3fc", "Medium light"),
    ("1f3fd", "Medium"),
    ("1f3fe", "Medium dark"),
    ("1f3ff", "Dark"),
];

/// The shortcuts, as the web app lists them in General.
pub const KEYS: [(&str, &str); 12] = [
    ("Alt+A", "Mute or unmute"),
    ("Space", "Hold to talk while muted"),
    ("Alt+V", "Start or stop video"),
    ("Alt+S", "Share screen"),
    ("Alt+H", "Chat"),
    ("Alt+U", "Participants"),
    ("Alt+Y", "Raise or lower hand"),
    ("Alt+R", "Record"),
    ("Alt+W", "Whiteboard"),
    ("Alt+C", "Captions"),
    ("Alt+F", "Full screen"),
    ("Alt+Q", "Leave"),
];

/// Which tab is open, and the microphone's level while Audio is.
#[derive(Default)]
pub struct SettingsUi {
    pub tab: &'static str,
    level: f64,
    asked: Option<Instant>,
}

impl MeetingView {
    /// A meeting preference (options.py PREFS) changed here: kept on the
    /// account when signed in, on this computer for a guest, and applied.
    pub fn set_pref(&mut self, key: &str, value: Value, cx: &mut Context<Self>) {
        let Some(config) = self.config.as_mut() else { return };
        if let Some(map) = config.prefs.as_object_mut() {
            map.insert(key.to_owned(), value.clone());
        } else {
            config.prefs = json!({ key: value.clone() });
        }
        let signed_in = config.signed_in;
        if signed_in {
            let server = self.target.server.clone();
            let body = json!({"prefs": { key: value.clone() }});
            room_core::rt::spawn(async move {
                let _ = server.post_value("/settings", &body).await;
            });
        } else {
            let (key, value) = (key.to_owned(), value.clone());
            update(cx, move |s| {
                let on = value.as_bool().unwrap_or(false);
                match key.as_str() {
                    "mirror" => s.prefs.mirror = on,
                    "hide_self" => s.prefs.hide_self = on,
                    "hide_non_video" => s.prefs.hide_no_video = on,
                    "mute_on_join" => s.prefs.join_muted = on,
                    "video_off_on_join" => s.prefs.join_video_off = on,
                    _ => {}
                }
                s.prefs.meeting.insert(key, value);
            });
        }
        let config = self.config.clone().expect("the meeting's config");
        self.choices = Choices::new(&config, &prefs(cx));
        self.pref_changed(key, cx);
        cx.notify();
    }

    /// What follows a preference at once.
    fn pref_changed(&mut self, key: &str, cx: &mut Context<Self>) {
        match key {
            "mirror" => {
                if let Some(call) = &self.call {
                    call.set_mirror(self.choices.mirror);
                }
            }
            "hd" => {
                if self.call.as_ref().is_some_and(|c| c.camera_on()) {
                    let current = self.call.as_ref().and_then(|c| c.camera_id());
                    self.use_camera(current, cx);
                }
            }
            "hide_self" | "hide_non_video" => {
                (self.hide_self, self.hide_no_video) = (self.choices.hide_self, self.choices.hide_non_video);
                self.want_cameras();
            }
            "noise_suppression" | "echo_cancellation" | "auto_gain" => {
                if let Some(call) = &self.call {
                    let c = &self.choices;
                    call.set_processing(c.noise_suppression, c.echo_cancellation, c.auto_gain);
                }
            }
            "captions" if self.choices.captions && !self.captions.shown => self.set_captions(true, cx),
            "low_light" | "background" => self.apply_background(),
            _ => {}
        }
    }

    /// A preference's value now, as the meeting runs with it.
    pub fn pref(&self, key: &str) -> Value {
        self.config.as_ref().and_then(|c| c.prefs.get(key).cloned()).unwrap_or(Value::Null)
    }

    fn pref_on(&self, key: &str) -> bool {
        match key {
            "mute_on_join" => self.choices.mute_on_join,
            "video_off_on_join" => self.choices.video_off_on_join,
            "always_preview" => self.choices.always_preview,
            "confirm_leave" => self.choices.confirm_leave,
            "mirror" => self.choices.mirror,
            "hd" => self.choices.hd,
            "show_names" => self.choices.show_names,
            "noise_suppression" => self.choices.noise_suppression,
            "echo_cancellation" => self.choices.echo_cancellation,
            "auto_gain" => self.choices.auto_gain,
            "captions" => self.choices.captions,
            "push_to_talk" => self.choices.push_to_talk,
            "chat_sound" => self.choices.chat_sound,
            _ => self.pref(key).as_bool().unwrap_or(false),
        }
    }

    pub fn open_settings(&mut self, tab: &'static str, cx: &mut Context<Self>) {
        self.settings.tab = tab;
        self.open_dialog(Dialog::Settings, cx);
    }

    /// Every second, and faster while Audio shows: the microphone's level.
    pub fn settings_tick(&mut self, cx: &mut Context<Self>) {
        let due = self.settings.asked.is_none_or(|at| at.elapsed().as_millis() > 150);
        if self.dialog != Some(Dialog::Settings) || self.settings.tab != "audio" || !due {
            return;
        }
        let Some(call) = self.call.clone() else { return };
        self.settings.asked = Some(Instant::now());
        cx.spawn(async move |this, cx| {
            let level = room_core::rt::io(async move { call.mic_level().await }).await;
            let _ = this.update(cx, |this, cx| {
                this.settings.level = level;
                cx.notify();
            });
        })
        .detach();
    }

    fn check(
        &self,
        p: &Palette,
        key: &'static str,
        words: &'static str,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<Div> {
        let on = self.pref_on(key);
        checkbox(p, ElementId::Name(SharedString::from(format!("set-{key}"))), words, on)
            .on_click(cx.listener(move |this, _, _, cx| this.set_pref(key, json!(!on), cx)))
    }

    /// A labeled drop-down whose list opens as a menu (Pop::Choose).
    fn choose(
        &self,
        p: &Palette,
        what: &'static str,
        title: &'static str,
        words: String,
        cx: &mut Context<Self>,
    ) -> Div {
        let key = format!("set-{what}");
        div().flex().flex_col().gap(px(7.)).child(label(p, title)).child(select_box(p, &key, words, false).on_click(
            cx.listener(move |this, _, window, cx| {
                this.open_pop(Pop::Choose(what), &format!("set-{what}"), window, cx)
            }),
        ))
    }

    /// The choices of a drop-down: devices, the people per page, the tone.
    fn choices_of(&self, what: &str, cx: &Context<Self>) -> (Vec<(String, String)>, String) {
        let kept = prefs(cx);
        match what {
            "mic" => {
                let list = self.call.as_ref().map(|c| c.microphones()).unwrap_or_default();
                let now = kept.microphone.or_else(|| list.first().map(|d| d.0.clone())).unwrap_or_default();
                (list, now)
            }
            "speaker" => {
                let list = self.call.as_ref().map(|c| c.speakers()).unwrap_or_default();
                let now = kept.speaker.or_else(|| list.first().map(|d| d.0.clone())).unwrap_or_default();
                (list, now)
            }
            "camera" => {
                let list: Vec<(String, String)> =
                    room_core::camera::list().into_iter().map(|c| (c.id, c.name)).collect();
                let now = self
                    .call
                    .as_ref()
                    .and_then(|c| c.camera_id())
                    .or(kept.camera)
                    .or_else(|| list.first().map(|d| d.0.clone()));
                (list, now.unwrap_or_default())
            }
            "gallery" => {
                ([9, 16, 25, 49].map(|n| (n.to_string(), n.to_string())).to_vec(), self.choices.per_page.to_string())
            }
            _ => {
                let tone = self.pref("reaction_tone").as_str().unwrap_or("").to_owned();
                (SKIN.iter().map(|(v, w)| ((*v).to_owned(), (*w).to_owned())).collect(), tone)
            }
        }
    }

    fn chosen_words(&self, what: &str, cx: &Context<Self>) -> String {
        let (list, now) = self.choices_of(what, cx);
        list.into_iter().find(|(v, _)| *v == now).map(|(_, w)| w).unwrap_or_else(|| "None found".into())
    }

    /// A drop-down's list, as a menu under it.
    pub fn choose_menu(&self, p: &Palette, what: &'static str, cx: &mut Context<Self>) -> Div {
        let (list, now) = self.choices_of(what, cx);
        let mut menu = menu_panel(p, 300.);
        if list.is_empty() {
            return menu
                .child(div().px(px(10.)).py(px(6.)).text_size(px(13.5)).text_color(p.faint).child("None found"));
        }
        for (i, (value, words)) in list.into_iter().enumerate() {
            let on = value == now;
            menu = menu.child(
                menu_choice(p, ElementId::Name(SharedString::from(format!("ch-{what}-{i}"))), words, on).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.close_pop(cx);
                        this.chose(what, value.clone(), cx);
                    }),
                ),
            );
        }
        menu
    }

    fn chose(&mut self, what: &str, value: String, cx: &mut Context<Self>) {
        match what {
            "mic" => {
                if let Some(call) = &self.call {
                    let _ = call.use_microphone(&value);
                }
                update(cx, move |s| s.prefs.microphone = Some(value));
            }
            "speaker" => {
                if let Some(call) = &self.call {
                    let _ = call.use_speaker(&value);
                }
                update(cx, move |s| s.prefs.speaker = Some(value));
            }
            "camera" => {
                let kept = Some(value);
                update(cx, |s| s.prefs.camera = kept.clone());
                if self.call.as_ref().is_some_and(|c| c.camera_on()) {
                    self.use_camera(kept, cx);
                }
            }
            "gallery" => self.set_pref("gallery_size", json!(value.parse::<i64>().unwrap_or(25)), cx),
            _ => self.set_pref("reaction_tone", json!(value), cx),
        }
        cx.notify();
    }

    fn audio_pane(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let level = (self.settings.level * 3.).clamp(0., 1.) as f32;
        let meter = div()
            .h(px(4.))
            .rounded(px(4.))
            .bg(gpui_kit::white().opacity(0.12))
            .child(div().h_full().rounded(px(4.)).bg(p.accent).w(gpui_kit::relative(level)));
        pane()
            .child(self.choose(p, "mic", "Microphone", self.chosen_words("mic", cx), cx))
            .child(meter)
            .child(self.choose(p, "speaker", "Speaker", self.chosen_words("speaker", cx), cx))
            .child(
                div().flex().child(
                    crate::meeting::polls::small_button(p, "set-test-speaker", "Test speaker", 0)
                        .on_click(|_, _, _| room_core::sound::play(room_core::sound::Sound::Test)),
                ),
            )
            .child(self.check(p, "noise_suppression", "Suppress background noise", cx))
            .child(self.check(p, "echo_cancellation", "Echo cancellation", cx))
            .child(self.check(p, "auto_gain", "Adjust microphone volume automatically", cx))
            .child(self.check(p, "mute_on_join", "Mute my microphone when joining", cx))
            .child(self.check(p, "push_to_talk", "Hold Space to talk while muted", cx))
    }

    /// My own camera, as the preview in Video and Background.
    fn settings_preview(&self, p: &Palette) -> Div {
        let picture = self.image(&format!("{}:cam", self.me)).or_else(|| self.image("preview"));
        div()
            .w_full()
            .h(px(220.))
            .rounded(px(12.))
            .overflow_hidden()
            .bg(p.tile)
            .flex()
            .items_center()
            .justify_center()
            .children(picture.map(|image| img(ImageSource::Render(image)).size_full().object_fit(ObjectFit::Cover)))
    }

    fn video_pane(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        pane()
            .child(self.settings_preview(p))
            .child(self.choose(p, "camera", "Camera", self.chosen_words("camera", cx), cx))
            .child(self.check(p, "hd", "HD video (720p)", cx))
            .child(self.check(p, "mirror", "Mirror my video", cx))
            .child(self.check(p, "low_light", "Adjust for low light", cx))
            .child(self.check(p, "video_off_on_join", "Turn off my video when joining", cx))
            .child(self.check(p, "show_names", "Show names on video", cx))
            .child(div().w(px(220.)).child(self.choose(
                p,
                "gallery",
                "Gallery: people per page",
                self.chosen_words("gallery", cx),
                cx,
            )))
    }

    fn general_pane(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let keys = KEYS.iter().map(|(k, what)| {
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .py(px(3.))
                .text_size(px(13.5))
                .child(
                    div().w(px(84.)).flex_none().child(
                        div()
                            .px(px(6.))
                            .py(px(2.))
                            .rounded(px(5.))
                            .bg(p.field)
                            .border_1()
                            .border_color(p.line)
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(*k),
                    ),
                )
                .child(div().text_color(p.muted).child(*what))
        });
        pane()
            .child(self.check(p, "always_preview", "Show my video preview before joining", cx))
            .child(self.check(p, "confirm_leave", "Ask before leaving a meeting", cx))
            .child(self.check(p, "chat_sound", "Play a sound for new chat messages", cx))
            .child(self.check(p, "captions", "Show captions when they're available", cx))
            .child(div().w(px(220.)).child(self.choose(
                p,
                "tone",
                "Reaction skin tone",
                self.chosen_words("tone", cx),
                cx,
            )))
            .child(label(p, "Keyboard shortcuts").pt(px(10.)))
            .children(keys)
    }

    pub fn settings_dialog(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let tab = if self.settings.tab.is_empty() { "audio" } else { self.settings.tab };
        let chosen = TABS.iter().position(|(id, _)| *id == tab).unwrap_or(0);
        let tabs = TABS
            .iter()
            .map(|(id, words)| {
                segment(p, ElementId::Name(SharedString::from(format!("mset-{id}"))), *words, *id == tab).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.settings.tab = id;
                        cx.notify();
                    }),
                )
            })
            .collect();
        let body = match tab {
            "video" => self.video_pane(p, cx),
            "background" => self.background_pane(p, cx),
            "general" => self.general_pane(p, cx),
            _ => self.audio_pane(p, cx),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(segmented(p, "mset-tabs", chosen, tabs))
            .child(div().id("mset-body").max_h(px(460.)).overflow_y_scroll().child(body))
    }

    /// Settings, from the device menus and the waiting screens: the
    /// meeting's own dialog at its tab.
    pub fn settings_item(
        &self,
        p: &Palette,
        id: &'static str,
        text: &'static str,
        tab: &'static str,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<Div> {
        crate::ui::menu_item(p, id, Some("settings"), text, false)
            .on_click(cx.listener(move |this, _, _, cx| this.open_settings(tab, cx)))
    }

    pub fn test_av_button(&self, p: &Palette, cx: &mut Context<Self>) -> gpui_kit::Stateful<Div> {
        ghost(p, "lobby-test", "Test audio and video")
            .h(px(42.))
            .px(px(18.))
            .text_size(px(14.5))
            .on_click(cx.listener(|this, _, _, cx| this.open_settings("audio", cx)))
    }
}

impl MeetingView {
    /// Background: my camera, a word on it, and the choices.
    fn background_pane(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        pane()
            .child(self.settings_preview(p))
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(p.faint)
                    .child("Blur or replace what's behind you. Works best in good light."),
            )
            .child(self.background_choices(p, cx))
    }
}

fn pane() -> Div {
    div().flex().flex_col().gap(px(12.))
}
