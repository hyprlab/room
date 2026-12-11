//! Right-click menus, in meetings and theaters alike: on someone (their
//! tile, their row in Participants), on a chat message, on someone in the
//! waiting room, and on the stage. Each opens at the pointer as a popover
//! (popover.rs), like the toolbar's menus, and says only what this person
//! may do: a host's moderation appears for hosts.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, ClipboardItem, Context, Div, ElementId, MouseButton, MouseDownEvent, SharedString, Stateful, Window,
    div, px, size,
};
use serde_json::{Value, json};

use super::{EmojiFor, MeetingView, Pop, View};
use crate::palette::Palette;
use crate::store::update;
use crate::ui::{menu_choice, menu_heading, menu_item, menu_panel, menu_separator, primary, text_box};

impl MeetingView {
    /// A right-click handler that opens `pop` at the pointer, and keeps the
    /// click from the menus of what is under it (a tile on the stage).
    pub fn right_click(
        &self,
        pop: Pop,
        cx: &Context<Self>,
    ) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            this.pop_leaving = None;
            this.pop = Some((pop.clone(), Bounds::new(window.mouse_position(), size(px(1.), px(1.)))));
            cx.notify();
        })
    }

    /// `el` with `pop` on a right-click.
    pub fn with_menu<E: InteractiveElement>(&self, el: E, pop: Pop, cx: &Context<Self>) -> E {
        el.on_mouse_down(MouseButton::Right, self.right_click(pop, cx))
    }

    /// Opens `pop` where the menu just closed was: Rename and Add reaction
    /// open from a menu in its place.
    pub fn swap_pop(&mut self, pop: Pop, cx: &mut Context<Self>) {
        let at = self.pop.as_ref().map(|(_, b)| *b).or(self.pop_leaving.as_ref().map(|l| l.what.1));
        if let Some(at) = at {
            self.pop_leaving = None;
            self.pop = Some((pop, at));
            cx.notify();
        }
    }

    /// A menu line that closes the menu and does `run`.
    fn entry(
        &self,
        p: &Palette,
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        cx: &Context<Self>,
        run: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        menu_item(p, id, None, text, false).on_click(cx.listener(move |this, _, window, cx| {
            this.close_pop(cx);
            run(this, window, cx);
        }))
    }

    /// A host's action on `target` (control.py, moderation.py).
    fn order(
        &self,
        p: &Palette,
        id: &'static str,
        text: &str,
        target: &str,
        act: (&'static str, Value),
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let (target, (action, extra)) = (target.to_owned(), act);
        self.entry(p, id, text.to_owned(), cx, move |this, _, cx| {
            let mut data = extra.clone();
            data["target"] = json!(target);
            this.act(action, data, cx);
        })
    }

    /// What I can do to myself: my microphone, camera, hand and name.
    fn my_items(&self, p: &Palette, cx: &Context<Self>) -> Div {
        let me = self.myself();
        let (mic, cam) = (me.is_some_and(|m| m.mic_on), me.is_some_and(|m| m.camera.is_some()));
        let hand = self.my_hand();
        let mut menu = div()
            .child(
                self.entry(p, "pm-my-mic", if mic { "Mute" } else { "Unmute" }, cx, |this, _, cx| this.toggle_mic(cx)),
            )
            .child(self.entry(p, "pm-my-cam", if cam { "Stop video" } else { "Start video" }, cx, |this, _, cx| {
                this.toggle_camera(cx)
            }))
            .child(self.entry(
                p,
                "pm-my-hand",
                if hand { "Lower hand" } else { "Raise hand" },
                cx,
                move |this, _, cx| this.act("hand", json!({"value": !hand}), cx),
            ));
        if self.is_host() || self.meta.allowed("allow_rename") {
            let me = self.me.clone();
            menu = menu.child(
                self.entry(p, "pm-my-rename", "Rename", cx, move |this, window, cx| this.open_rename(&me, window, cx)),
            );
        }
        menu.child(self.hide_self_choice(p, cx))
    }

    /// What a host may do to someone else, after messaging them.
    fn host_items(&self, p: &Palette, identity: &str, cx: &Context<Self>) -> Div {
        let Some(person) = self.people.iter().find(|x| x.identity == identity) else { return div() };
        let mut menu = div().child(menu_separator(p));
        menu = menu.child(if person.mic_on {
            self.order(p, "pm-mute", "Mute", identity, ("mute", json!({})), cx)
        } else {
            self.order(p, "pm-ask", "Ask to unmute", identity, ("ask", json!({"what": "unmute"})), cx)
        });
        menu = menu.child(if person.camera.is_some() {
            self.order(p, "pm-stop-video", "Stop video", identity, ("mute", json!({"what": "video"})), cx)
        } else {
            self.order(p, "pm-ask-video", "Ask to start video", identity, ("ask", json!({"what": "video"})), cx)
        });
        if !person.attrs.hand.is_empty() {
            menu = menu.child(self.order(p, "pm-lower", "Lower hand", identity, ("lower_hands", json!({})), cx));
        }
        let target = identity.to_owned();
        menu.child(
            self.entry(p, "pm-rename", "Rename", cx, move |this, window, cx| this.open_rename(&target, window, cx)),
        )
        .child(self.roles(p, identity, cx))
        .child(menu_separator(p))
        .child(self.order(p, "pm-waiting", "Put in waiting room", identity, ("to_waiting", json!({})), cx))
        .child(menu_item(p, "pm-remove", None, "Remove", true).on_click({
            let target = identity.to_owned();
            cx.listener(move |this, _, _, cx| {
                this.close_pop(cx);
                this.act("remove", json!({"target": target}), cx);
            })
        }))
    }

    /// Spotlight, and for the meeting's owner the roles.
    fn roles(&self, p: &Palette, identity: &str, cx: &Context<Self>) -> Div {
        let lit = self.meta.spotlight().iter().any(|s| s == identity);
        let mut menu = div().child(if lit {
            self.order(p, "pm-unspot", "Remove spotlight", identity, ("spotlight", json!({"mode": "clear"})), cx)
        } else {
            self.order(
                p,
                "pm-spotlight",
                "Spotlight for everyone",
                identity,
                ("spotlight", json!({"mode": "replace"})),
                cx,
            )
        });
        if self.is_owner_host() && self.meta.role(identity) != "host" {
            menu = menu.child(menu_separator(p)).child(self.order(
                p,
                "pm-host",
                "Make host",
                identity,
                ("role", json!({"role": "host"})),
                cx,
            ));
            menu = menu.child(if self.meta.role(identity) == "cohost" {
                self.order(p, "pm-uncohost", "Withdraw co-host", identity, ("role", json!({"role": "attendee"})), cx)
            } else {
                self.order(p, "pm-cohost", "Make co-host", identity, ("role", json!({"role": "cohost"})), cx)
            });
        }
        menu
    }

    /// Someone's menu: pin or unpin them, then for me my own controls, for
    /// anyone else a private message, and for a host the moderation.
    pub fn person_menu(&self, p: &Palette, identity: &str, cx: &Context<Self>) -> Div {
        let Some(person) = self.people.iter().find(|x| x.identity == identity) else { return menu_panel(p, 260.) };
        let who = identity.to_owned();
        let pin = if self.pins.contains(&who) { "Unpin" } else { "Pin" };
        let menu = menu_panel(p, 260.).child(menu_heading(p, person.name.clone())).child(self.entry(
            p,
            "pm-pin",
            pin,
            cx,
            move |this, _, cx| this.toggle_pin(&who, cx),
        ));
        if person.local {
            let spot = self.is_host().then(|| self.roles(p, identity, cx));
            return menu.child(self.my_items(p, cx)).children(spot.map(|s| div().child(menu_separator(p)).child(s)));
        }
        let (target, name) = (identity.to_owned(), person.name.clone());
        menu.child(self.entry(p, "pm-private", "Message privately", cx, move |this, window, cx| {
            this.start_private(&target, &name, window, cx)
        }))
        .when(self.is_host(), |d| d.child(self.host_items(p, identity, cx)))
    }

    /// A chat message's menu: reply, react with any emoji, copy, message
    /// its sender privately, delete.
    pub fn message_menu(&self, p: &Palette, id: i64, cx: &Context<Self>) -> Div {
        let Some(m) = self.chat.iter().find(|m| m.id == id) else { return menu_panel(p, 250.) };
        let body = m.said();
        let mut menu = menu_panel(p, 250.)
            .child(self.entry(p, "mm-reply", "Reply", cx, move |this, window, cx| this.start_reply(id, window, cx)))
            .child(self.entry(p, "mm-react", "Add reaction", cx, move |this, window, cx| {
                this.open_picker(EmojiFor::Message(id), None, window, cx)
            }))
            .child(self.entry(p, "mm-copy", "Copy text", cx, move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(body.clone()))
            }));
        if m.from != self.me && self.people.iter().any(|x| x.identity == m.from) {
            let (target, name) = (m.from.clone(), m.from_name.clone());
            menu = menu.child(self.entry(
                p,
                "mm-private",
                format!("Message {name} privately"),
                cx,
                move |this, window, cx| this.start_private(&target, &name, window, cx),
            ));
        }
        if m.from == self.me || self.is_host() {
            menu = menu.child(menu_separator(p)).child(
                menu_item(p, "mm-delete", None, "Delete message", true).on_click(cx.listener(move |this, _, _, cx| {
                    this.close_pop(cx);
                    this.delete_message(id, cx);
                })),
            );
        }
        menu
    }

    /// Someone in the waiting room: let them in or turn them away.
    pub fn waiting_menu(&self, p: &Palette, identity: &str, cx: &Context<Self>) -> Div {
        let name = self.waiting.iter().find(|w| w.identity == identity).map(|w| w.name.clone()).unwrap_or_default();
        let (admit, deny) = (identity.to_owned(), identity.to_owned());
        menu_panel(p, 240.)
            .child(menu_heading(p, name))
            .child(self.entry(p, "wm-admit", "Admit", cx, move |this, _, cx| this.admit(&admit, cx)))
            .child(menu_item(p, "wm-deny", None, "Remove", true).on_click(cx.listener(move |this, _, _, cx| {
                this.close_pop(cx);
                this.deny(&deny, cx);
            })))
    }

    fn hide_self_choice(&self, p: &Palette, cx: &Context<Self>) -> Stateful<Div> {
        let hide = self.hide_self;
        menu_choice(p, "hide-self", "Hide self view", hide).on_click(cx.listener(move |this, _, _, cx| {
            this.hide_self = !hide;
            update(cx, |s| s.prefs.hide_self = !hide);
            this.want_cameras();
            this.close_pop(cx);
        }))
    }

    /// Hide self view and Hide non-video participants (More has them too).
    pub fn view_choices(&self, p: &Palette, cx: &Context<Self>) -> Div {
        let hide_no_video = self.hide_no_video;
        div().child(self.hide_self_choice(p, cx)).child(
            menu_choice(p, "hide-novideo", "Hide non-video participants", hide_no_video).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.hide_no_video = !hide_no_video;
                    update(cx, |s| s.prefs.hide_no_video = !hide_no_video);
                    this.want_cameras();
                    this.close_pop(cx);
                },
            )),
        )
    }

    /// The stage's menu: the view, full screen, what shows; in a theater
    /// what to do with the screen.
    pub fn stage_menu(&self, p: &Palette, window: &Window, cx: &Context<Self>) -> Div {
        let mut menu = menu_panel(p, 260.);
        if self.is_theater() {
            if let Some(items) = self.screen_items(p, cx) {
                menu = menu.child(items).child(menu_separator(p));
            }
        } else {
            let view = |v: View, text: &'static str| {
                menu_choice(p, text, text, self.view == v).on_click(cx.listener(move |this, _, _, cx| {
                    this.view = v;
                    this.want_cameras();
                    this.close_pop(cx);
                }))
            };
            menu = menu
                .child(view(View::Speaker, "Speaker view"))
                .child(view(View::Gallery, "Gallery view"))
                .child(menu_separator(p));
        }
        let full = window.is_fullscreen();
        menu.child(self.entry(
            p,
            "sm-full",
            if full { "Exit full screen" } else { "Full screen" },
            cx,
            |_, window, _| window.toggle_fullscreen(),
        ))
        .child(self.view_choices(p, cx))
        .child(menu_separator(p))
        .child(self.entry(p, "sm-invite", "Copy invite link", cx, |this, _, cx| this.copy_invite(cx)))
    }

    /// A theater's screen: the picture's quality for those watching, stop
    /// for the one sharing, something to play for a host.
    fn screen_items(&self, p: &Palette, cx: &Context<Self>) -> Option<Div> {
        let sharing = self.call.as_ref().is_some_and(|c| c.sharing() || c.film().is_some());
        if sharing {
            return Some(
                div().child(self.entry(p, "sm-stop", "Stop sharing", cx, |this, _, cx| this.toggle_share(cx))),
            );
        }
        if self.sharer().is_some() {
            return Some(div().child(
                self.entry(p, "sm-quality", "Picture quality", cx, |this, _, cx| this.swap_pop(Pop::Quality, cx)),
            ));
        }
        self.is_host().then(|| {
            div()
                .child(self.entry(p, "sm-film", "Play a video file", cx, |this, _, cx| this.pick_film(cx)))
                .child(self.entry(p, "sm-share", "Share screen", cx, |this, _, cx| this.toggle_share(cx)))
        })
    }

    /// Opens the box to rename `identity` where the menu was.
    fn open_rename(&mut self, identity: &str, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.people.iter().find(|x| x.identity == identity).map(|x| x.name.clone()).unwrap_or_default();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
        self.pop_sub = Some(cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, _, cx| {
            if let InputEvent::PressEnter { .. } = ev {
                this.save_rename(cx);
            }
        }));
        input.update(cx, |i, cx| i.focus(window, cx));
        self.rename_input = Some(input);
        self.swap_pop(Pop::Rename(identity.to_owned()), cx);
    }

    fn save_rename(&mut self, cx: &mut Context<Self>) {
        let Some((Pop::Rename(identity), _)) = self.pop.clone() else { return };
        let Some(input) = &self.rename_input else { return };
        let name = input.read(cx).value().trim().to_owned();
        if name.is_empty() {
            return self.say("Names can't be empty.", cx);
        }
        let data = if identity == self.me { json!({"name": name}) } else { json!({"name": name, "target": identity}) };
        self.act("rename", data, cx);
        self.close_pop(cx);
    }

    /// The rename box.
    pub fn rename_menu(&self, p: &Palette, cx: &Context<Self>) -> Div {
        let Some(input) = &self.rename_input else { return menu_panel(p, 300.) };
        menu_panel(p, 300.)
            .p(px(12.))
            .gap(px(10.))
            .child(menu_heading(p, "Rename").px_0())
            .child(text_box(p, input))
            .child(
                div().flex().justify_end().child(
                    primary(p, "rename-save", "Save", false)
                        .h(px(34.))
                        .on_click(cx.listener(|this, _, _, cx| this.save_rename(cx))),
                ),
            )
    }
}
