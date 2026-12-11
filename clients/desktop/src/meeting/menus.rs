//! What opens above the toolbar and under the top bar, as popovers pointing
//! at the button that opened them (popover.rs): the microphone's and
//! camera's devices, reactions, More, Leave, Security, the view, the
//! meeting's information; and the right-click menus (context.rs) and the
//! emoji picker (picker.rs), placed the same way.

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, ElementId, SharedString, Stateful, Window, div, px};
use serde_json::json;

use super::cinema::Show;
use super::{MeetingView, Pop, View};
use crate::palette::Palette;
use crate::popover::{LEAVE, Place, Popover, Side};
use crate::store::{prefs, update};
use crate::ui::{menu_choice, menu_heading, menu_item, menu_panel, menu_separator};

fn key(prefix: &str, n: impl std::fmt::Display) -> ElementId {
    ElementId::Name(SharedString::from(format!("{prefix}-{n}")))
}

impl MeetingView {
    fn mic_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(call) = &self.call else {
            return menu_panel(p, Pop::Mic.width())
                .child(menu_heading(p, "Join to choose a microphone"))
                .child(self.settings_item(p, "mic-settings", "Audio settings", cx));
        };
        let chosen = prefs(cx);
        let mut menu = menu_panel(p, Pop::Mic.width()).child(menu_heading(p, "Microphone"));
        for (i, (id, name)) in call.microphones().into_iter().enumerate() {
            let on = chosen.microphone.as_deref().map_or(i == 0, |c| c == id);
            let c = call.clone();
            menu = menu.child(menu_choice(p, key("mic", i), name, on).on_click(cx.listener(move |this, _, _, cx| {
                let _ = c.use_microphone(&id);
                let kept = Some(id.clone());
                update(cx, |s| s.prefs.microphone = kept);
                this.close_pop(cx);
            })));
        }
        menu = menu.child(menu_separator(p)).child(menu_heading(p, "Speaker"));
        for (i, (id, name)) in call.speakers().into_iter().enumerate() {
            let on = chosen.speaker.as_deref().map_or(i == 0, |c| c == id);
            let c = call.clone();
            menu = menu.child(menu_choice(p, key("spk", i), name, on).on_click(cx.listener(move |this, _, _, cx| {
                let _ = c.use_speaker(&id);
                let kept = Some(id.clone());
                update(cx, |s| s.prefs.speaker = kept);
                this.close_pop(cx);
            })));
        }
        menu.child(menu_separator(p)).child(self.settings_item(p, "mic-settings", "Audio settings", cx))
    }

    fn camera_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let chosen = prefs(cx);
        let current = self.call.as_ref().and_then(|c| c.camera_id()).or(chosen.camera.clone());
        let mut menu = menu_panel(p, Pop::Camera.width()).child(menu_heading(p, "Camera"));
        let cameras = room_core::camera::list();
        if cameras.is_empty() {
            menu = menu
                .child(div().px(px(10.)).py(px(6.)).text_size(px(13.5)).text_color(p.faint).child("No camera found"));
        }
        for (i, camera) in cameras.into_iter().enumerate() {
            let on = current.as_deref().map_or(i == 0, |c| c == camera.id);
            let id = camera.id.clone();
            menu = menu.child(menu_choice(p, key("cam", i), camera.name, on).on_click(cx.listener(
                move |this, _, _, cx| {
                    let kept = Some(id.clone());
                    update(cx, |s| s.prefs.camera = kept.clone());
                    if this.call.as_ref().is_some_and(|c| c.camera_on()) {
                        this.use_camera(kept, cx);
                    }
                    this.close_pop(cx);
                },
            )));
        }
        menu.child(menu_separator(p))
            .child(menu_choice(p, "mirror", "Mirror my video", chosen.mirror).on_click(cx.listener(
                |this, _, _, cx| {
                    let mirror = !prefs(cx).mirror;
                    update(cx, |s| s.prefs.mirror = mirror);
                    if let Some(call) = &this.call {
                        call.set_mirror(mirror);
                    }
                    this.close_pop(cx);
                },
            )))
            .child(menu_separator(p))
            .child(self.settings_item(p, "cam-settings", "Video settings", cx))
    }

    /// Opens Settings at Audio & video, in the main window.
    fn settings_item(
        &self,
        p: &Palette,
        id: &'static str,
        text: &'static str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        menu_item(p, id, Some("settings"), text, false).on_click(cx.listener(|this, _, _, cx| {
            this.close_pop(cx);
            crate::app::show_settings(crate::settings::Section::Media, cx);
        }))
    }

    fn react_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let extra: &[&'static str] = if self.is_theater() { &room_core::protocol::THEATER_REACTIONS } else { &[] };
        let emoji = crate::assets::emoji_fallback(div()).flex().flex_wrap().gap(px(4.)).children(
            room_core::protocol::REACTIONS.iter().chain(extra).enumerate().map(|(i, e)| {
                div()
                    .id(key("react", i))
                    .size(px(42.))
                    .rounded(px(10.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(24.))
                    .hover(|s| s.bg(p.hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.react(e, cx);
                        this.close_pop(cx);
                    }))
                    .child(*e)
            }),
        );
        let mine = self.myself().map(|m| m.attrs.feedback.clone()).unwrap_or_default();
        let feedback = room_core::protocol::FEEDBACK.iter().map(|(value, emoji, words)| {
            let on = mine == *value;
            let value = *value;
            menu_choice(p, key("fb", value), format!("{emoji}  {words}"), on).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.act("feedback", json!({"value": if on { "" } else { value }}), cx);
                    this.close_pop(cx);
                },
            ))
        });
        let hand = self.my_hand();
        menu_panel(p, Pop::React.width())
            .child(emoji)
            .child(menu_separator(p))
            .child(menu_item(p, "hand", Some("hand"), if hand { "Lower hand" } else { "Raise hand" }, false).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.act("hand", json!({"value": !hand}), cx);
                    this.close_pop(cx);
                }),
            ))
            .child(crate::assets::emoji_fallback(div()).children(feedback))
    }

    fn share_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        menu_panel(p, Pop::Share.width())
            .child(menu_item(p, "share-film", Some("film"), "Play a video file", false).on_click(cx.listener(
                |this, _, _, cx| {
                    this.close_pop(cx);
                    this.pick_film(cx);
                },
            )))
            .child(menu_item(p, "share-screen", Some("share"), "Share screen", false).on_click(cx.listener(
                |this, _, _, cx| {
                    this.close_pop(cx);
                    this.toggle_share(cx);
                },
            )))
    }

    /// The copy of someone's film or screen to receive, as the web app's.
    fn quality_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        use room_core::call::Quality;
        let current = self.call.as_ref().map(|c| c.screen_quality());
        let choices = [(Quality::High, "Auto"), (Quality::Medium, "720p"), (Quality::Low, "360p")];
        let mut menu = menu_panel(p, Pop::Quality.width()).child(menu_heading(p, "Picture quality"));
        for (i, (quality, words)) in choices.into_iter().enumerate() {
            menu = menu.child(menu_choice(p, key("quality", i), words, current == Some(quality)).on_click(
                cx.listener(move |this, _, _, cx| {
                    if let Some(call) = &this.call {
                        call.set_screen_quality(quality);
                    }
                    this.close_pop(cx);
                }),
            ));
        }
        menu
    }

    /// The tools without a toolbar button of their own, as the web app's
    /// More (m-more.js), in its order.
    fn more_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let entry =
            |id: &'static str, glyph: &'static str, text: &'static str| menu_item(p, id, Some(glyph), text, false);
        menu_panel(p, Pop::More.width())
            .child(entry("more-save-chat", "download", "Save chat").on_click(cx.listener(|this, _, _, cx| {
                this.close_pop(cx);
                this.save_chat(cx);
            })))
            .child(menu_separator(p))
            .child(
                entry("more-info", "info", "Meeting information")
                    .on_click(cx.listener(|this, _, _, cx| this.swap_pop(Pop::Info, cx))),
            )
            .child(entry("more-invite", "link", "Copy invite link").on_click(cx.listener(|this, _, _, cx| {
                this.copy_invite(cx);
                this.close_pop(cx);
            })))
    }

    fn leave_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut menu = menu_panel(p, Pop::Leave.width());
        if self.is_host() {
            menu = menu.child(
                menu_item(p, "end-all", None, "End meeting for all", true)
                    .on_click(cx.listener(|this, _, window, cx| this.leave(true, window, cx))),
            );
        }
        menu.child(
            menu_item(p, "leave-me", None, "Leave meeting", false)
                .on_click(cx.listener(|this, _, window, cx| this.leave(false, window, cx))),
        )
    }

    fn security_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let setting = |this: &mut Self, name: &'static str, value: serde_json::Value, cx: &mut Context<Self>| {
            this.act("setting", json!({"values": {name: value}}), cx);
        };
        let flag = |name: &'static str, text: &'static str, on: bool| {
            menu_choice(p, name, text, on).on_click(cx.listener(move |this, _, _, cx| {
                setting(this, name, json!(!on), cx);
                this.close_pop(cx);
            }))
        };
        let all_share = self.meta.state.get("share").and_then(|v| v.as_str()) != Some("host");
        let chat_on = self.meta.state.get("chat").and_then(|v| v.as_str()) != Some("none");
        menu_panel(p, Pop::Security.width())
            .child(flag("locked", "Lock meeting", self.meta.on("locked")))
            .child(flag("waiting_room", "Enable waiting room", self.meta.on("waiting_room")))
            .child(menu_separator(p))
            .child(menu_heading(p, "Allow participants to"))
            .child(menu_choice(p, "share", "Share screen", all_share).on_click(cx.listener(move |this, _, _, cx| {
                setting(this, "share", json!(if all_share { "host" } else { "all" }), cx);
                this.close_pop(cx);
            })))
            .child(menu_choice(p, "chat", "Chat", chat_on).on_click(cx.listener(move |this, _, _, cx| {
                setting(this, "chat", json!(if chat_on { "none" } else { "all" }), cx);
                this.close_pop(cx);
            })))
            .child(flag("allow_rename", "Rename themselves", self.meta.allowed("allow_rename")))
            .child(flag("allow_unmute", "Unmute themselves", self.meta.allowed("allow_unmute")))
            .child(flag("allow_video", "Start video", self.meta.allowed("allow_video")))
            .child(flag("reactions", "React", self.meta.allowed("reactions")))
    }

    fn view_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let choice = |view: View, text: &'static str| {
            menu_choice(p, text, text, self.view == view).on_click(cx.listener(move |this, _, _, cx| {
                this.view = view;
                this.want_cameras();
                this.close_pop(cx);
            }))
        };
        let menu = menu_panel(p, Pop::View.width());
        let Some(shows) = self.cinema_shows() else {
            return menu
                .child(choice(View::Speaker, "Speaker"))
                .child(choice(View::Gallery, "Gallery"))
                .child(self.view_choices(p, cx));
        };
        // A theater's full screen: the film alone or with everyone under
        // it, or everyone in place of it.
        let show = |id: &'static str, text: &'static str, to: Show, view: Option<View>| {
            let on = shows == to && view.is_none_or(|v| v == self.view);
            menu_choice(p, id, text, on).on_click(cx.listener(move |this, _, _, cx| {
                this.cinema.show = to;
                if let Some(view) = view {
                    this.view = view;
                }
                this.want_cameras();
                this.close_pop(cx);
            }))
        };
        menu.child(show("show-film", "Film", Show::Film, None))
            .child(show("show-strip", "Film and people", Show::FilmPeople, None))
            .child(show("show-speaker", "Speaker", Show::People, Some(View::Speaker)))
            .child(show("show-gallery", "Gallery", Show::People, Some(View::Gallery)))
    }

    /// The code everyone compares (e2ee.rs), or why there is none yet.
    fn security_code(&self) -> String {
        let code = self.call.as_ref().and_then(|c| c.keys.code(&c.room));
        code.unwrap_or_else(|| "Waiting for everyone's keys".to_owned())
    }

    fn info_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let pretty = self.config.as_ref().map(|c| c.pretty.clone()).unwrap_or_else(|| self.target.code.clone());
        let row = |k: &str, v: String| {
            div()
                .flex()
                .gap(px(12.))
                .py(px(3.))
                .text_size(px(13.5))
                .child(div().w(px(90.)).text_color(p.faint).child(k.to_owned()))
                .child(v)
        };
        menu_panel(p, Pop::Info.width())
            .p(px(14.))
            .gap(px(4.))
            .child(
                div()
                    .pb(px(6.))
                    .text_size(px(15.))
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(self.meta.topic.clone()),
            )
            .child(row("Meeting ID", pretty))
            .child(row("Host", self.meta.host.clone()))
            .when(!self.meta.passcode.is_empty(), |d| d.child(row("Passcode", self.meta.passcode.clone())))
            .child(row("Server", self.target.server.url.clone()))
            .child(row("Encryption", "End-to-end".to_owned()))
            .child(row("Security code", self.security_code()))
            .child(
                div()
                    .pt(px(2.))
                    .text_size(px(12.5))
                    .text_color(p.faint)
                    .child("Everyone in the meeting sees the same code. Compare it aloud: if someone's differs, someone may be listening in."),
            )
            .child(div().pt(px(8.)).child(menu_item(p, "info-copy", Some("link"), "Copy invite link", false).on_click(
                cx.listener(|this, _, _, cx| {
                    this.copy_invite(cx);
                    this.close_pop(cx);
                }),
            )))
    }

    /// The open menu, or the one fading out, beside its control.
    pub fn render_pop(&self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (leaving, (pop, target)) = match (&self.pop, &self.pop_leaving) {
            (Some(open), _) => (None, open.clone()),
            (None, Some(gone)) => (Some(gone.left(LEAVE)), gone.what.clone()),
            _ => return None,
        };
        let (panel, side) = match &pop {
            Pop::Mic => (self.mic_menu(p, cx), Side::Above),
            Pop::Camera => (self.camera_menu(p, cx), Side::Above),
            Pop::React => (self.react_menu(p, cx), Side::Above),
            Pop::More => (self.more_menu(p, cx), Side::Above),
            Pop::Leave => (self.leave_menu(p, cx), Side::Above),
            Pop::Security => (self.security_menu(p, cx), Side::Above),
            Pop::View => (self.view_menu(p, cx), Side::Below),
            Pop::Info => (self.info_menu(p, cx), Side::Below),
            Pop::Person(id) => (self.person_menu(p, id, cx), Side::Auto),
            Pop::Message(id) => (self.message_menu(p, *id, cx), Side::Auto),
            Pop::Waiting(id) => (self.waiting_menu(p, id, cx), Side::Auto),
            Pop::Stage => (self.stage_menu(p, window, cx), Side::Auto),
            Pop::Rename(_) => (self.rename_menu(p, cx), Side::Auto),
            Pop::Emoji(_) => (self.picker(p, cx), Side::Auto),
            Pop::NewChat => (self.new_chat_menu(p, cx), Side::Below),
            Pop::ChatLook => (self.chat_look_menu(p, cx), Side::Below),
            Pop::Share => (self.share_menu(p, cx), Side::Above),
            Pop::Quality => (self.quality_menu(p, cx), Side::Above),
        };
        let place = Place::menu(target, side, pop.width());
        let weak = cx.entity().downgrade();
        let close = move |_: &mut Window, cx: &mut gpui_kit::App| {
            let _ = weak.update(cx, |this, cx| this.close_pop(cx));
        };
        Some(Popover { id: key("pop", pop.name()), place, panel, leaving }.render(
            p,
            crate::chrome::content_bounds(window),
            close,
        ))
    }
}

impl Pop {
    /// How wide its menu is.
    pub fn width(&self) -> f32 {
        match self {
            Pop::Mic => 320.,
            Pop::Info => 380.,
            Pop::More => 290.,
            Pop::Share => 280.,
            Pop::Leave | Pop::Person(_) | Pop::Stage | Pop::ChatLook => 260.,
            Pop::Message(_) => 250.,
            Pop::Waiting(_) | Pop::NewChat => 240.,
            Pop::Rename(_) => 300.,
            Pop::Emoji(_) => super::picker::PICKER_W,
            Pop::View | Pop::Quality => 220.,
            Pop::Camera | Pop::React | Pop::Security => 300.,
        }
    }

    /// A name for it, which keys its opening animation.
    fn name(&self) -> String {
        match self {
            Pop::Mic => "mic".into(),
            Pop::Camera => "camera".into(),
            Pop::React => "react".into(),
            Pop::More => "more".into(),
            Pop::Leave => "leave".into(),
            Pop::Security => "security".into(),
            Pop::View => "view".into(),
            Pop::Info => "info".into(),
            Pop::Person(id) => format!("person-{id}"),
            Pop::Message(id) => format!("message-{id}"),
            Pop::Waiting(id) => format!("waiting-{id}"),
            Pop::Stage => "stage".into(),
            Pop::Rename(id) => format!("rename-{id}"),
            Pop::Emoji(_) => "emoji".into(),
            Pop::NewChat => "new-chat".into(),
            Pop::ChatLook => "chat-look".into(),
            Pop::Share => "share".into(),
            Pop::Quality => "quality".into(),
        }
    }
}
