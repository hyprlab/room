//! What opens above the toolbar and under the top bar: the microphone's and
//! camera's devices, reactions, More, Leave, Security, the view, the
//! meeting's information, and a participant's menu for hosts.

use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, AnyElement, Context, Div, ElementId, MouseButton, SharedString, Window, anchored, deferred, div, point, px,
};
use serde_json::json;

use super::{MeetingView, Pop, View};
use crate::palette::Palette;
use crate::store::{prefs, update};
use crate::ui::{menu_choice, menu_heading, menu_item, menu_panel, menu_separator};

fn key(prefix: &str, n: impl std::fmt::Display) -> ElementId {
    ElementId::Name(SharedString::from(format!("{prefix}-{n}")))
}

impl MeetingView {
    fn close_pop(&mut self, cx: &mut Context<Self>) {
        self.pop = None;
        cx.notify();
    }

    fn mic_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(call) = &self.call else {
            return menu_panel(p, 300.).child(menu_heading(p, "Join to choose a microphone"));
        };
        let chosen = prefs(cx);
        let mut menu = menu_panel(p, 320.).child(menu_heading(p, "Microphone"));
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
        let mut menu = menu_panel(p, 300.).child(menu_heading(p, "Camera"));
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
                    .hover(|s| s.bg(p.wash))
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
        menu_panel(p, 300.)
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
        menu_panel(p, 280.)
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
        let mut menu = menu_panel(p, 220.).child(menu_heading(p, "Picture quality"));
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
        menu_panel(p, 290.)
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
        let mut menu = menu_panel(p, 260.);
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
        menu_panel(p, 300.)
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
        menu_panel(p, 220.).child(choice(View::Speaker, "Speaker")).child(choice(View::Gallery, "Gallery"))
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
        menu_panel(p, 380.)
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
        let Some(person) = self.people.iter().find(|x| x.identity == identity) else { return menu_panel(p, 200.) };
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

    /// The open menu, over everything, with the layer that closes it.
    pub fn render_pop(&self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (pop, at) = self.pop.clone()?;
        let (panel, corner) = match &pop {
            Pop::Mic => (self.mic_menu(p, cx), Anchor::BottomLeft),
            Pop::Camera => (self.camera_menu(p, cx), Anchor::BottomLeft),
            Pop::React => (self.react_menu(p, cx), Anchor::BottomCenter),
            Pop::More => (self.more_menu(p, cx), Anchor::BottomCenter),
            Pop::Leave => (self.leave_menu(p, cx), Anchor::BottomRight),
            Pop::Security => (self.security_menu(p, cx), Anchor::BottomCenter),
            Pop::View => (self.view_menu(p, cx), Anchor::TopRight),
            Pop::Info => (self.info_menu(p, cx), Anchor::TopLeft),
            Pop::Person(id) => (self.person_menu(p, id, cx), Anchor::TopRight),
            Pop::Share => (self.share_menu(p, cx), Anchor::BottomCenter),
            Pop::Quality => (self.quality_menu(p, cx), Anchor::BottomRight),
        };
        let size = window.viewport_size();
        let layer = div()
            .w(size.width)
            .h(size.height)
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| this.close_pop(cx)));
        let panel = panel.occlude().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        let offset = match corner {
            Anchor::TopLeft | Anchor::TopRight => point(at.x, at.y + px(14.)),
            _ => point(at.x, at.y - px(30.)),
        };
        let both = div()
            .child(anchored().position(point(px(0.), px(0.))).child(layer))
            .child(anchored().position(offset).anchor(corner).snap_to_window_with_margin(px(8.)).child(panel));
        Some(deferred(both).with_priority(1).into_any_element())
    }
}
