//! What opens above the toolbar and under the top bar, as popovers pointing
//! at the button that opened them (popover.rs): the microphone's and
//! camera's devices, reactions, More, Leave, Security, the view, the
//! meeting's information, and a participant's menu for hosts.

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, ElementId, SharedString, Window, div, px};
use serde_json::json;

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
            return menu_panel(p, Pop::Mic.width()).child(menu_heading(p, "Join to choose a microphone"));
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
        menu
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
        menu.child(menu_separator(p)).child(menu_choice(p, "mirror", "Mirror my video", chosen.mirror).on_click(
            cx.listener(|this, _, _, cx| {
                let mirror = !prefs(cx).mirror;
                update(cx, |s| s.prefs.mirror = mirror);
                if let Some(call) = &this.call {
                    call.set_mirror(mirror);
                }
                this.close_pop(cx);
            }),
        ))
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
                    .cursor_pointer()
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

    fn more_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let (hide_self, hide_no_video) = (self.hide_self, self.hide_no_video);
        menu_panel(p, Pop::More.width())
            .child(menu_item(p, "more-invite", Some("link"), "Copy invite link", false).on_click(cx.listener(
                |this, _, _, cx| {
                    this.copy_invite(cx);
                    this.close_pop(cx);
                },
            )))
            .child(menu_separator(p))
            .child(menu_choice(p, "more-hide-self", "Hide self view", hide_self).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.hide_self = !hide_self;
                    update(cx, |s| s.prefs.hide_self = !hide_self);
                    this.want_cameras();
                    this.close_pop(cx);
                },
            )))
            .child(menu_choice(p, "more-hide-novideo", "Hide non-video participants", hide_no_video).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.hide_no_video = !hide_no_video;
                    update(cx, |s| s.prefs.hide_no_video = !hide_no_video);
                    this.want_cameras();
                    this.close_pop(cx);
                }),
            ))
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
        menu_panel(p, Pop::View.width()).child(choice(View::Speaker, "Speaker")).child(choice(View::Gallery, "Gallery"))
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
            .child(div().pt(px(8.)).child(menu_item(p, "info-copy", Some("link"), "Copy invite link", false).on_click(
                cx.listener(|this, _, _, cx| {
                    this.copy_invite(cx);
                    this.close_pop(cx);
                }),
            )))
    }

    /// What a host may do to someone (moderation.py, control.py).
    fn person_menu(&self, p: &Palette, identity: &str, cx: &mut Context<Self>) -> Div {
        let Some(person) = self.people.iter().find(|x| x.identity == identity) else { return menu_panel(p, 260.) };
        let target = identity.to_owned();
        let item = |id: &'static str, text: &str, danger: bool, action: &'static str, extra: serde_json::Value| {
            let target = target.clone();
            menu_item(p, id, None, text.to_owned(), danger).on_click(cx.listener(move |this, _, _, cx| {
                let mut data = extra.clone();
                data["target"] = json!(target);
                this.act(action, data, cx);
                this.close_pop(cx);
            }))
        };
        let role = self.meta.role(identity).to_owned();
        let mut menu = menu_panel(p, 260.);
        if person.mic_on {
            menu = menu.child(item("pm-mute", "Mute", false, "mute", json!({})));
        } else {
            menu = menu.child(item("pm-ask", "Ask to unmute", false, "ask", json!({"what": "unmute"})));
        }
        menu = if person.camera.is_some() {
            menu.child(item("pm-stop-video", "Stop video", false, "mute", json!({"what": "video"})))
        } else {
            menu.child(item("pm-ask-video", "Ask to start video", false, "ask", json!({"what": "video"})))
        };
        menu =
            menu.child(item("pm-spotlight", "Spotlight for everyone", false, "spotlight", json!({"mode": "replace"})));
        if !person.attrs.hand.is_empty() {
            menu = menu.child(item("pm-lower", "Lower hand", false, "lower_hands", json!({})));
        }
        if self.is_owner_host() {
            menu = menu.child(menu_separator(p)).child(item(
                "pm-host",
                "Make host",
                false,
                "role",
                json!({"role": "host"}),
            ));
            menu = if role == "cohost" {
                menu.child(item("pm-uncohost", "Withdraw co-host", false, "role", json!({"role": "attendee"})))
            } else {
                menu.child(item("pm-cohost", "Make co-host", false, "role", json!({"role": "cohost"})))
            };
        }
        menu.child(menu_separator(p))
            .child(item("pm-waiting", "Put in waiting room", false, "to_waiting", json!({})))
            .child(item("pm-remove", "Remove", true, "remove", json!({})))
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
            Pop::Leave | Pop::Person(_) => 260.,
            Pop::View | Pop::Quality => 220.,
            Pop::Camera | Pop::React | Pop::Security => 300.,
        }
    }

    /// A name for it, which keys its opening animation.
    fn name(&self) -> &str {
        match self {
            Pop::Mic => "mic",
            Pop::Camera => "camera",
            Pop::React => "react",
            Pop::More => "more",
            Pop::Leave => "leave",
            Pop::Security => "security",
            Pop::View => "view",
            Pop::Info => "info",
            Pop::Person(id) => id,
            Pop::Share => "share",
            Pop::Quality => "quality",
        }
    }
}
