//! What opens above the toolbar and under the top bar, as popovers pointing
//! at the button that opened them (popover.rs): the microphone's and
//! camera's devices, reactions, More, Leave, Security, the view, the
//! meeting's information; and the right-click menus (context.rs) and the
//! emoji picker (picker.rs), placed the same way.

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, ElementId, SharedString, Stateful, Window, div, px};
use serde_json::json;

use super::cinema::Show;
use super::film_bar::size_name;
use super::{MeetingView, Pop, View};
use crate::palette::Palette;
use crate::popover::{LEAVE, Place, Popover, Side};
use crate::store::{prefs, update};
use crate::ui::{ghost, menu_choice, menu_heading, menu_item, menu_panel, menu_separator, tip};

fn key(prefix: &str, n: impl std::fmt::Display) -> ElementId {
    ElementId::Name(SharedString::from(format!("{prefix}-{n}")))
}

impl MeetingView {
    fn mic_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(call) = &self.call else {
            return menu_panel(p, Pop::Mic.width()).child(menu_heading(p, "Microphones")).child(self.settings_item(
                p,
                "mic-settings",
                "Audio settings",
                "audio",
                cx,
            ));
        };
        let chosen = prefs(cx);
        let mut menu = menu_panel(p, Pop::Mic.width()).child(menu_heading(p, "Microphones"));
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
        menu = menu.child(menu_heading(p, "Speakers"));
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
        menu.child(menu_separator(p)).child(self.settings_item(p, "mic-settings", "Audio settings", "audio", cx))
    }

    fn camera_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let chosen = prefs(cx);
        let current = self.call.as_ref().and_then(|c| c.camera_id()).or(chosen.camera.clone());
        let mut menu = menu_panel(p, Pop::Camera.width()).child(menu_heading(p, "Cameras"));
        let cameras = room_core::camera::list();
        if cameras.is_empty() {
            menu = menu.child(div().px(px(10.)).py(px(6.)).text_size(px(13.5)).text_color(p.faint).child("None found"));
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
            .child(menu_choice(p, "mirror", "Mirror my video", self.choices.mirror).on_click(cx.listener(
                |this, _, _, cx| {
                    let mirror = !this.choices.mirror;
                    this.set_pref("mirror", json!(mirror), cx);
                    this.close_pop(cx);
                },
            )))
            .child(
                menu_item(p, "cam-background", Some("background"), "Choose a background", false)
                    .on_click(cx.listener(|this, _, _, cx| this.open_settings("background", cx))),
            )
            .child(self.settings_item(p, "cam-settings", "Video settings", "video", cx))
    }

    /// Reactions as the web app's popover: a row of emoji (with my skin
    /// tone on the two that take one), the feedback as a row of its own,
    /// and Raise hand across the foot.
    fn react_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let extra: &[&'static str] = if self.is_theater() { &room_core::protocol::THEATER_REACTIONS } else { &[] };
        let tone = self.config.as_ref().and_then(|c| c.prefs.get("reaction_tone")).and_then(|v| v.as_str());
        let tone = tone.and_then(|t| u32::from_str_radix(t, 16).ok()).and_then(char::from_u32);
        let button = |id: ElementId, face: String, on: bool| {
            div()
                .id(id)
                .size(px(42.))
                .rounded(px(10.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(24.))
                .when(on, |d| d.bg(p.wash).border_1().border_color(p.accent))
                .hover(|s| s.bg(p.wash))
                .child(face)
        };
        let row = || crate::assets::emoji_fallback(div()).flex().flex_wrap().justify_center().gap(px(4.));
        let emoji = row().children(room_core::protocol::REACTIONS.iter().chain(extra).enumerate().map(|(i, e)| {
            let face = match tone.filter(|_| i < 2) {
                Some(t) => format!("{e}{t}"),
                None => (*e).to_owned(),
            };
            let sent = face.clone();
            tip(button(key("react", i), face.clone(), false), format!("React {face}")).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.react(&sent, cx);
                    this.close_pop(cx);
                },
            ))
        }));
        let mine = self.myself().map(|m| m.attrs.feedback.clone()).unwrap_or_default();
        let feedback = row().children(room_core::protocol::FEEDBACK.iter().map(|(value, emoji, words)| {
            let on = mine == *value;
            let value = *value;
            tip(button(key("fb", value), (*emoji).to_owned(), on), *words).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.act("feedback", json!({"value": if on { "" } else { value }}), cx);
                    this.close_pop(cx);
                },
            ))
        }));
        let hand = self.my_hand();
        menu_panel(p, Pop::React.width()).p(px(10.)).child(emoji).child(menu_separator(p)).child(feedback).child(
            ghost(p, "hand", if hand { "Lower hand" } else { "Raise hand" })
                .mt(px(8.))
                .w_full()
                .h(px(40.))
                .justify_center()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.act("hand", json!({"value": !hand}), cx);
                    this.close_pop(cx);
                })),
        )
    }

    /// Sharing, as the web app's share menu: a video file in a theater,
    /// the screen, and for a host who may share and how many at once.
    fn share_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let sharing = self.call.as_ref().is_some_and(|c| c.sharing());
        let may = self.is_host() || self.meta.state.get("share").and_then(|v| v.as_str()) != Some("host");
        let mut menu = menu_panel(p, Pop::Share.width());
        if self.is_theater() && !sharing && room_core::film::available() && may {
            menu = menu.child(menu_item(p, "share-film", Some("film"), "Play a video file", false).on_click(
                cx.listener(|this, _, _, cx| {
                    this.close_pop(cx);
                    this.pick_film(cx);
                }),
            ));
        }
        menu = menu.child(
            menu_item(p, "share-screen", Some("share"), if sharing { "Stop sharing" } else { "Share screen" }, false)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.close_pop(cx);
                    this.toggle_share(cx);
                })),
        );
        if !sharing {
            menu =
                menu.child(menu_item(p, "share-sound", Some("volume"), "Share screen with its sound", false).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.close_pop(cx);
                        this.share_with(true, cx);
                    }),
                ));
        }
        menu = menu.child(menu_item(p, "share-board", Some("whiteboard"), "Whiteboard", false).on_click(cx.listener(
            |this, _, _, cx| {
                this.close_pop(cx);
                this.toggle_board(cx);
            },
        )));
        if !self.is_host() {
            return menu;
        }
        let set = |id: &'static str, text: &'static str, on: bool, values: serde_json::Value| {
            menu_choice(p, id, text, on).on_click(cx.listener(move |this, _, _, cx| {
                this.close_pop(cx);
                this.act("setting", json!({"values": values.clone()}), cx);
            }))
        };
        let host_only = self.meta.state.get("share").and_then(|v| v.as_str()) == Some("host");
        let several = self.meta.on("multi_share");
        menu.child(menu_separator(p))
            .child(menu_heading(p, "Who can share"))
            .child(set("share-host", "Only the host", host_only, json!({"share": "host"})))
            .child(set("share-all", "All participants", !host_only, json!({"share": "all"})))
            .child(menu_heading(p, "How many can share at once"))
            .child(set("share-one", "One at a time", !several, json!({"multi_share": false})))
            .child(set("share-many", "Several at once", several, json!({"multi_share": true})))
    }

    /// The copy of someone's film or screen to receive, as the web app's
    /// (m-watch.js): Auto, then each copy the sender sends, largest first.
    fn quality_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let current = self.call.as_ref().and_then(|c| c.screen_quality());
        let layers = self.watched_layers();
        let mut choices = vec![(None, "Auto".to_owned())];
        for (quality, _, height, bits) in layers {
            let mbps = if bits > 0 { format!(" · {:.1} Mbps", bits as f64 / 1e6) } else { String::new() };
            choices.push((Some(quality), format!("{}{mbps}", size_name(height))));
        }
        let mut menu = menu_panel(p, Pop::Quality.width()).child(menu_heading(p, "Picture quality"));
        for (i, (quality, words)) in choices.into_iter().enumerate() {
            menu = menu.child(menu_choice(p, key("quality", i), words, current == quality).on_click(cx.listener(
                move |this, _, _, cx| {
                    if let Some(call) = &this.call {
                        call.set_screen_quality(quality);
                    }
                    this.close_pop(cx);
                },
            )));
        }
        menu
    }

    /// A host's More under Participants, as the web app's m-host.js
    /// hostMenu: for everyone at once, then the meeting's own switches.
    fn people_more_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let once = |id: &'static str, text: &'static str, action: &'static str, data: serde_json::Value| {
            menu_item(p, id, None, text, false).on_click(cx.listener(move |this, _, _, cx| {
                this.close_pop(cx);
                this.act(action, data.clone(), cx);
            }))
        };
        let toggle = |name: &'static str, text: &'static str| {
            let on = self.meta.on(name);
            menu_choice(p, name, text, on).on_click(cx.listener(move |this, _, _, cx| {
                this.close_pop(cx);
                this.act("setting", json!({"values": {name: !on}}), cx);
            }))
        };
        let lit = !self.meta.spotlight().is_empty();
        menu_panel(p, Pop::PeopleMore.width())
            .child(once("pm-ask-all", "Ask all to unmute", "ask", json!({"what": "unmute"})))
            .child(once("pm-lower-all", "Lower all hands", "lower_hands", json!({})))
            .child(
                once("pm-clear-spot", "Clear spotlight", "spotlight", json!({"mode": "clear"}))
                    .when(!lit, |d| d.opacity(0.45)),
            )
            .child(menu_separator(p))
            .child(toggle("mute_on_entry", "Mute participants on entry"))
            .child(toggle("allow_unmute", "Allow participants to unmute themselves"))
            .child(toggle("allow_rename", "Allow participants to rename themselves"))
            .child(toggle("sound_on_join", "Play a sound when someone joins or leaves"))
            .child(toggle("show_count", "Show the number of participants"))
            .child(toggle("locked", "Lock meeting"))
    }

    /// The tools without a toolbar button of their own, as the web app's
    /// More (m-more.js), in its order.
    fn more_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let entry =
            |id: &'static str, glyph: &'static str, text: &'static str| menu_item(p, id, Some(glyph), text, false);
        let rooms = (self.is_host() && self.meta.allowed("breakout_rooms")) || self.plan().is_some();
        let board = self.is_host() || self.meta.allowed("whiteboard");
        menu_panel(p, Pop::More.width())
            .when(board, |d| {
                d.child(entry("more-board", "whiteboard", "Whiteboard").on_click(cx.listener(|this, _, _, cx| {
                    this.close_pop(cx);
                    this.toggle_board(cx);
                })))
            })
            .when(self.polls_allowed(), |d| {
                d.child(entry("more-polls", "poll", "Polls").on_click(cx.listener(|this, _, _, cx| {
                    this.close_pop(cx);
                    this.open_polls(cx);
                })))
            })
            .when(rooms, |d| {
                d.child(entry("more-rooms", "rooms", "Breakout rooms").on_click(cx.listener(|this, _, _, cx| {
                    this.close_pop(cx);
                    this.toggle_panel(super::Panel::Rooms, cx);
                })))
            })
            .when(self.captions_offered(), |d| {
                let on = self.captions.shown;
                d.child(entry("more-captions", "captions", "Captions").on_click(cx.listener(move |this, _, _, cx| {
                    this.close_pop(cx);
                    this.set_captions(!on, cx);
                })))
                .child(entry("more-transcript", "text", "Transcript").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.close_pop(cx);
                        this.toggle_panel(super::Panel::Transcript, cx);
                    },
                )))
            })
            .child(entry("more-record", "record", "Record").on_click(cx.listener(|this, _, _, cx| {
                this.close_pop(cx);
                this.toggle_record(cx);
            })))
            .child(entry("more-save-chat", "download", "Save chat").on_click(cx.listener(|this, _, _, cx| {
                this.close_pop(cx);
                this.save_chat(cx);
            })))
            .child(menu_separator(p))
            .child(
                entry("more-info", "info", "Meeting information")
                    .on_click(cx.listener(|this, _, _, cx| this.open_dialog(super::dialogs::Dialog::Info, cx))),
            )
            .child(entry("more-invite", "link", "Copy invite link").on_click(cx.listener(|this, _, _, cx| {
                this.copy_invite(cx);
                this.close_pop(cx);
            })))
            .child(entry("more-stats", "stats", "Connection statistics").on_click(cx.listener(|this, _, _, cx| {
                this.close_pop(cx);
                this.open_stats(cx);
            })))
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
        let all_record = self.meta.state.get("record").and_then(|v| v.as_str()) == Some("all");
        menu_panel(p, Pop::Security.width())
            .child(flag("locked", "Lock meeting", self.meta.on("locked")))
            .child(flag("waiting_room", "Enable waiting room", self.meta.on("waiting_room")))
            .child(flag("focus_mode", "Focus mode", self.meta.on("focus_mode")))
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
            .child(flag("reactions", "Send reactions", self.meta.allowed("reactions")))
            .child(menu_choice(p, "record", "Record", all_record).on_click(cx.listener(move |this, _, _, cx| {
                setting(this, "record", json!(if all_record { "host" } else { "all" }), cx);
                this.close_pop(cx);
            })))
            .child(menu_separator(p))
            .child(self.suspend_item(p, cx))
    }

    /// Suspend everyone's activities (after asking), or let them resume.
    fn suspend_item(&self, p: &Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        if self.meta.on("suspended") {
            return menu_item(p, "resume", None, "Resume participant activities", false).on_click(cx.listener(
                |this, _, _, cx| {
                    this.close_pop(cx);
                    this.act("setting", json!({"values": {"suspended": false}}), cx);
                    this.say("Participants can talk, show video and share again", cx);
                },
            ));
        }
        menu_item(p, "suspend", None, "Suspend participant activities", true).on_click(cx.listener(|this, _, _, cx| {
            this.close_pop(cx);
            let then = super::asks::Confirm::Act("setting", json!({"values": {"suspended": true, "locked": true}}));
            let text = "Everyone's video, audio and screen sharing stop, and the meeting is locked.".to_owned();
            this.confirm("Suspend participant activities?".into(), text, "Suspend", then, cx);
        }))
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
                .child(self.view_choices(p, cx))
                .child(menu_item(p, "pip", Some("pip"), "Picture in picture", false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.close_pop(cx);
                        this.picture_in_picture(cx);
                    },
                )));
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
    pub fn security_code(&self) -> String {
        let code = self.call.as_ref().and_then(|c| c.keys.code(&c.room));
        code.unwrap_or_else(|| "Waiting for everyone's keys".to_owned())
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
            Pop::PeopleMore => (self.people_more_menu(p, cx), Side::Above),
            Pop::Assign(id) => (self.assign_menu(p, id, cx), Side::Auto),
            Pop::PollKind(qi) => (self.poll_kind_menu(p, *qi, cx), Side::Auto),
            Pop::Choose(what) => (self.choose_menu(p, what, cx), Side::Below),
            Pop::Security => (self.security_menu(p, cx), Side::Above),
            Pop::View => (self.view_menu(p, cx), Side::Below),
            Pop::Person(id) => (self.person_menu(p, id, cx), Side::Auto),
            Pop::Message(id) => (self.message_menu(p, *id, cx), Side::Auto),
            Pop::Waiting(id) => (self.waiting_menu(p, id, cx), Side::Auto),
            Pop::Stage => (self.stage_menu(p, window, cx), Side::Auto),
            Pop::Emoji(_) => (self.picker(p, cx), Side::Auto),
            Pop::NewChat => (self.new_chat_menu(p, cx), Side::Below),
            Pop::ChatLook => (self.chat_look_menu(p, cx), Side::Below),
            Pop::Share => (self.share_menu(p, cx), Side::Above),
            Pop::Quality => (self.quality_menu(p, cx), Side::Above),
            Pop::FilmQuality => (self.film_quality_menu(p, cx), Side::Above),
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
            Pop::More => 290.,
            Pop::PeopleMore => 370.,
            Pop::Assign(_) | Pop::PollKind(_) => 220.,
            Pop::Choose(_) => 300.,
            Pop::Share => 280.,
            Pop::Person(_) | Pop::Stage | Pop::ChatLook => 260.,
            Pop::Message(_) => 250.,
            Pop::Waiting(_) | Pop::NewChat => 240.,
            Pop::Emoji(_) => super::picker::PICKER_W,
            Pop::Quality => 220.,
            Pop::View => 280.,
            Pop::FilmQuality => 300.,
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
            Pop::PeopleMore => "people-more".into(),
            Pop::Assign(id) => format!("assign-{id}"),
            Pop::PollKind(qi) => format!("poll-kind-{qi}"),
            Pop::Choose(what) => format!("set-{what}"),
            Pop::Security => "security".into(),
            Pop::View => "view".into(),
            Pop::Person(id) => format!("person-{id}"),
            Pop::Message(id) => format!("message-{id}"),
            Pop::Waiting(id) => format!("waiting-{id}"),
            Pop::Stage => "stage".into(),
            Pop::Emoji(_) => "emoji".into(),
            Pop::NewChat => "new-chat".into(),
            Pop::ChatLook => "chat-look".into(),
            Pop::Share => "share".into(),
            Pop::Quality => "quality".into(),
            Pop::FilmQuality => "film-stream".into(),
        }
    }
}
