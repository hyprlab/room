//! Breakout rooms, as the web app's (m-rooms.js, m-rooms-host.js): hosts
//! create the rooms, see and change who goes where, name them, set the
//! options, open and close them, visit one and broadcast to all; everyone
//! else sees their room, chooses one when allowed, asks for help, leaves,
//! and is brought back when the rooms close. A move is a reconnection
//! (events.rs move_rooms) with a fresh token for the room I now belong in.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{AppContext, Context, Div, ElementId, Entity, FontWeight, SharedString, Stateful, Window, div, px};
use serde::Deserialize;
use serde_json::{Value, json};

use super::asks::Confirm;
use super::dialogs::Dialog;
use super::motion::BannerDo;
use super::{MeetingView, Panel, Pop};
use crate::palette::Palette;
use crate::ui::{error_line, field, ghost, icon, menu_choice, menu_panel, primary, select_box, text_box};

/// The plan as the host last set it (breakouts.py).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Plan {
    pub rooms: Vec<Breakout>,
    pub assign: HashMap<String, i64>,
    pub open: bool,
    pub allow_choose: bool,
    pub allow_return: bool,
    pub auto_move: bool,
    pub minutes: i64,
    pub countdown: i64,
    pub opened_at: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Breakout {
    pub id: i64,
    pub name: String,
    /// The media server's room it is.
    pub room: String,
}

/// What the rooms panel keeps between draws.
#[derive(Default)]
pub struct RoomsUi {
    /// The Create dialog's number, and its way of assigning.
    pub count: Option<Entity<InputState>>,
    pub mode: &'static str,
    pub broadcast: Option<Entity<InputState>>,
    pub minutes: Option<Entity<InputState>>,
    pub countdown: Option<Entity<InputState>>,
    pub names: HashMap<i64, Entity<InputState>>,
    pub options_open: bool,
    /// The opening I've been invited to, so it is said once.
    pub invited: String,
    /// When the rooms close under me, counting down.
    pub closing: Option<Instant>,
    /// The time limit closed the rooms already (the host's app does it).
    pub closed_at: String,
    /// Who was here, by identity, kept as they move to other rooms.
    pub known: HashMap<String, String>,
}

/// A clock for the time left: 4:05.
fn clock(seconds: i64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl MeetingView {
    pub fn plan(&self) -> Option<Plan> {
        self.meta.state.get("breakouts").filter(|v| !v.is_null()).and_then(|v| serde_json::from_value(v.clone()).ok())
    }

    /// The breakout room I'm connected to, or None in the main room.
    pub fn my_room(&self) -> Option<Breakout> {
        self.plan()?.rooms.into_iter().find(|r| r.room == self.room_name)
    }

    fn room_by_id(&self, id: i64) -> Option<Breakout> {
        self.plan()?.rooms.into_iter().find(|r| r.id == id)
    }

    fn known_name(&self, identity: &str) -> String {
        self.rooms.known.get(identity).cloned().unwrap_or_else(|| "Participant".into())
    }

    /// Seconds until the rooms close on their own, or None without a limit.
    fn seconds_left(&self) -> Option<i64> {
        let plan = self.plan().filter(|p| p.open && p.minutes > 0)?;
        let opened = room_core::models::local(plan.opened_at.as_deref()?)?;
        let ends = opened + chrono::Duration::minutes(plan.minutes);
        Some((ends - chrono::Local::now()).num_seconds().max(0))
    }

    /// A host's step on the plan (breakouts.py host_step).
    pub fn room_op(&mut self, data: Value, cx: &mut Context<Self>) {
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        let path = format!("/api/m/{code}/breakouts");
        self.run(async move { server.post_value(&path, &data).await.map(|_| ()).map_err(|e| e.to_string()) }, cx);
    }

    /// To a room by id, or back to the main room with None.
    pub fn go_to_room(&mut self, room: Option<i64>, cx: &mut Context<Self>) {
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        cx.spawn(async move |this, cx| {
            let path = format!("/api/m/{code}/breakouts/go");
            let went = room_core::rt::io(async move { server.post_value(&path, &json!({"room": room})).await }).await;
            let _ = this.update(cx, |this, cx| match went {
                Ok(_) => this.move_rooms(cx),
                Err(err) => this.say(err.to_string(), cx),
            });
        })
        .detach();
    }

    fn ask_help(&mut self, cx: &mut Context<Self>) {
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        cx.spawn(async move |this, cx| {
            let path = format!("/api/m/{code}/breakouts/help");
            let asked = room_core::rt::io(async move { server.post_value(&path, &json!({})).await }).await;
            let _ = this.update(cx, |this, cx| match asked {
                Ok(_) => this.say("The host has been asked to join you.", cx),
                Err(err) => this.say(err.to_string(), cx),
            });
        })
        .detach();
    }

    // ———— telling participants ————

    /// The plan changed: invite me to my room, or to choose one.
    pub fn rooms_changed(&mut self) {
        for p in &self.people {
            self.rooms.known.insert(p.identity.clone(), p.name.clone());
        }
        let Some(plan) = self.plan() else { return };
        let key = plan.opened_at.clone().unwrap_or_default();
        if !plan.open || self.is_host() || self.my_room().is_some() || self.rooms.invited == key {
            return;
        }
        let mine = plan.assign.get(&self.me).and_then(|id| self.room_by_id(*id));
        match mine {
            Some(room) if !plan.auto_move => {
                self.rooms.invited = key;
                let text = format!("The host invites you to join {}.", room.name);
                let actions = vec![("Join", true, BannerDo::Room(Some(room.id))), ("Later", false, BannerDo::Close)];
                self.banner(text, actions, None);
            }
            None if plan.allow_choose => {
                self.rooms.invited = key;
                let actions = vec![("Choose a room", true, BannerDo::Panel(Panel::Rooms))];
                self.banner("Breakout rooms are open.".into(), actions, None);
            }
            _ => {}
        }
    }

    /// The rooms close in `seconds`: a countdown, then back to the main room.
    pub fn rooms_closing(&mut self, seconds: i64, cx: &mut Context<Self>) {
        if self.my_room().is_none() {
            if self.is_host() {
                self.say("Breakout rooms are closing.", cx);
            }
            return;
        }
        self.rooms.closing = Some(Instant::now() + Duration::from_secs(seconds.max(0) as u64));
        self.closing_banner(cx);
    }

    fn closing_banner(&mut self, cx: &mut Context<Self>) {
        let Some(at) = self.rooms.closing else { return };
        let left = at.saturating_duration_since(Instant::now()).as_secs();
        if left == 0 {
            self.rooms.closing = None;
            self.banner = None;
            return self.move_rooms(cx);
        }
        let text = format!("Breakout rooms close in {left} {}.", if left == 1 { "second" } else { "seconds" });
        self.banner(text, vec![("Return now", true, BannerDo::ReturnNow)], None);
    }

    pub fn help_asked(&mut self, from: &str, room: Option<i64>) {
        let room = room.and_then(|id| self.room_by_id(id));
        let who = if from.is_empty() { "Someone" } else { from };
        let text =
            format!("{who} asked for help{}.", room.as_ref().map(|r| format!(" in {}", r.name)).unwrap_or_default());
        let actions = room.map(|r| vec![("Join room", true, BannerDo::Room(Some(r.id)))]).unwrap_or_default();
        self.banner(text, actions, Some(Duration::from_secs(20)));
    }

    /// Each second: the countdown, and the owner's app closing the rooms
    /// when their time is up.
    pub fn rooms_second(&mut self, cx: &mut Context<Self>) {
        if self.rooms.closing.is_some() {
            self.closing_banner(cx);
        }
        let Some(plan) = self.plan().filter(|p| p.open) else { return };
        let key = plan.opened_at.clone().unwrap_or_default();
        if self.is_owner_host() && self.seconds_left() == Some(0) && self.rooms.closed_at != key {
            self.rooms.closed_at = key;
            self.room_op(json!({"op": "close"}), cx);
        }
    }

    pub fn room_banner_then(&mut self, then: &BannerDo, cx: &mut Context<Self>) {
        match then {
            BannerDo::Room(id) => self.go_to_room(*id, cx),
            BannerDo::Panel(panel) => self.show_panel(*panel, cx),
            BannerDo::ReturnNow => {
                self.rooms.closing = Some(Instant::now());
                self.closing_banner(cx);
            }
            BannerDo::Close => {}
        }
    }

    // ———— the panel ————

    fn small(p: &Palette, id: impl Into<ElementId>, text: impl Into<SharedString>, kind: u8) -> Stateful<Div> {
        let b = match kind {
            1 => primary(p, id, text, false),
            2 => crate::ui::danger(p, id, text),
            _ => ghost(p, id, text),
        };
        b.h(px(28.)).px(px(10.)).text_size(px(12.5)).rounded(px(8.))
    }

    fn card(p: &Palette) -> Div {
        div()
            .p(px(12.))
            .mb(px(8.))
            .rounded(px(10.))
            .bg(p.surface)
            .border_1()
            .border_color(p.line)
            .flex()
            .flex_col()
            .gap(px(6.))
    }

    fn empty(p: &Palette, text: &str) -> Div {
        div().py(px(18.)).px(px(8.)).text_center().text_color(p.faint).text_size(px(13.)).child(text.to_owned())
    }

    /// A text box the panel keeps, Enter (or leaving it) doing `then`.
    fn kept_box(
        &mut self,
        value: String,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl Fn(&mut Self, String, &mut Context<Self>) + 'static,
    ) -> Entity<InputState> {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(value).placeholder(placeholder.to_owned()));
        self._subs.push(cx.subscribe(&input, move |this, input, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                then(this, input.read(cx).value().trim().to_owned(), cx);
            }
        }));
        input
    }

    fn guest_body(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(plan) = self.plan().filter(|p| p.open) else {
            return Self::empty(p, "Breakout rooms aren't open.");
        };
        if let Some(room) = self.my_room() {
            let left = self.seconds_left().map(|s| format!("Closing in {}", clock(s)));
            let tools = div()
                .flex()
                .gap(px(6.))
                .child(
                    Self::small(p, "room-help", "Ask for help", 0)
                        .on_click(cx.listener(|this, _, _, cx| this.ask_help(cx))),
                )
                .when(plan.allow_return, |d| {
                    d.child(
                        Self::small(p, "room-leave", "Leave room", 0)
                            .on_click(cx.listener(|this, _, _, cx| this.go_to_room(None, cx))),
                    )
                });
            return Self::card(p)
                .child(
                    div().text_size(px(14.)).font_weight(FontWeight::BOLD).child(format!("You are in {}", room.name)),
                )
                .children(left.map(|l| div().text_size(px(13.)).text_color(p.muted).child(l)))
                .child(tools);
        }
        let mine = plan.assign.get(&self.me).copied();
        let cards: Vec<Div> = plan
            .rooms
            .iter()
            .filter(|r| plan.allow_choose || Some(r.id) == mine)
            .map(|r| {
                let id = r.id;
                let yours = if Some(id) == mine { " (yours)" } else { "" };
                Self::card(p)
                    .child(div().text_size(px(14.)).font_weight(FontWeight::BOLD).child(format!("{}{yours}", r.name)))
                    .child(
                        div().flex().child(
                            Self::small(p, ("room-join", id as usize), "Join", 1)
                                .on_click(cx.listener(move |this, _, _, cx| this.go_to_room(Some(id), cx))),
                        ),
                    )
            })
            .collect();
        if cards.is_empty() {
            return Self::empty(p, "The host hasn't given you a room yet.");
        }
        div().children(cards)
    }

    /// Someone's line in a room card: their name and where they go.
    fn assign_row(
        &self,
        p: &Palette,
        identity: &str,
        current: Option<i64>,
        plan: &Plan,
        cx: &mut Context<Self>,
    ) -> Div {
        let words = match current.and_then(|id| plan.rooms.iter().find(|r| r.id == id)) {
            Some(r) => r.name.clone(),
            None => "Assign to…".into(),
        };
        let key = format!("assign-{identity}");
        let who = identity.to_owned();
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .py(px(3.))
            .child(div().flex_1().min_w_0().truncate().text_size(px(13.5)).child(self.known_name(identity)))
            .child(div().w(px(140.)).child(select_box(p, &key, words, false).h(px(30.)).text_size(px(12.5)).on_click(
                cx.listener(move |this, _, window, cx| this.open_pop(Pop::Assign(who.clone()), &key, window, cx)),
            )))
    }

    /// The menu of rooms someone can be assigned to.
    pub fn assign_menu(&self, p: &Palette, identity: &str, cx: &mut Context<Self>) -> Div {
        let Some(plan) = self.plan() else { return menu_panel(p, 220.) };
        let current = plan.assign.get(identity).copied();
        let choice = |room: Option<i64>, words: String| {
            let who = identity.to_owned();
            let id = ElementId::Name(SharedString::from(format!("as-{identity}-{}", room.unwrap_or(-1))));
            menu_choice(p, id, words, room == current).on_click(cx.listener(move |this, _, _, cx| {
                this.close_pop(cx);
                this.room_op(json!({"op": "assign", "target": who, "room": room}), cx);
            }))
        };
        let none = if current.is_some() { "Unassigned" } else { "Assign to…" };
        menu_panel(p, 220.)
            .child(choice(None, none.into()))
            .children(plan.rooms.iter().map(|r| choice(Some(r.id), r.name.clone())))
    }

    fn room_card(
        &mut self,
        p: &Palette,
        plan: &Plan,
        room: &Breakout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = room.id;
        let name = match self.rooms.names.get(&id) {
            Some(input) => input.clone(),
            None => {
                let input = self.kept_box(room.name.clone(), "Room name", window, cx, move |this, name, cx| {
                    this.room_op(json!({"op": "rename", "room": id, "name": name}), cx)
                });
                self.rooms.names.insert(id, input.clone());
                input
            }
        };
        let people: Vec<String> = plan.assign.iter().filter(|(_, r)| **r == id).map(|(who, _)| who.clone()).collect();
        let rows: Vec<Div> = people.iter().map(|who| self.assign_row(p, who, Some(id), plan, cx)).collect();
        let here = self.my_room().is_some_and(|r| r.id == id);
        let tool = if plan.open {
            Self::small(p, ("room-go", id as usize), if here { "You are here" } else { "Join" }, 0)
                .on_click(cx.listener(move |this, _, _, cx| this.go_to_room(Some(id), cx)))
        } else {
            Self::small(p, ("room-del", id as usize), "Delete room", 0)
                .on_click(cx.listener(move |this, _, _, cx| this.room_op(json!({"op": "delete_room", "room": id}), cx)))
        };
        Self::card(p)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().child(text_box(p, &name)))
                    .child(crate::ui::count(p, people.len()).bg(p.raised)),
            )
            .children(rows)
            .when(people.is_empty(), |d| {
                d.child(div().text_size(px(12.5)).text_color(p.faint).child("No one assigned yet."))
            })
            .child(div().flex().child(tool))
    }

    fn options_card(&mut self, p: &Palette, plan: &Plan, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let number = |this: &mut Self, key: &'static str, value: i64, window: &mut Window, cx: &mut Context<Self>| {
            let slot = if key == "minutes" { &this.rooms.minutes } else { &this.rooms.countdown };
            if let Some(input) = slot {
                return input.clone();
            }
            let input = this.kept_box(value.to_string(), "0", window, cx, move |this, v, cx| {
                this.room_op(json!({"op": "options", key: v.parse::<i64>().unwrap_or(0)}), cx)
            });
            if key == "minutes" {
                this.rooms.minutes = Some(input.clone())
            } else {
                this.rooms.countdown = Some(input.clone())
            }
            input
        };
        let minutes = number(self, "minutes", plan.minutes, window, cx);
        let countdown = number(self, "countdown", plan.countdown, window, cx);
        let check = |key: &'static str, words: &'static str, on: bool| {
            menu_choice(p, key, words, on).on_click(cx.listener(move |this, _, _, cx| {
                this.room_op(json!({"op": "options", key: !on}), cx);
            }))
        };
        let open = self.rooms.options_open;
        let head = div()
            .id("room-options")
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(13.5))
            .font_weight(FontWeight::BOLD)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.rooms.options_open = !open;
                cx.notify();
            }))
            .child(icon(if open { "chevron-down" } else { "chevron-right" }, 14., p.muted))
            .child("Options");
        let num_row = |words: &'static str, input: &Entity<InputState>| {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(13.))
                .child(div().flex_1().child(words))
                .child(div().w(px(80.)).child(text_box(p, input)))
        };
        Self::card(p).child(head).when(open, |d| {
            d.child(check("allow_choose", "Let participants choose a room", plan.allow_choose))
                .child(check("allow_return", "Let participants return to the main room", plan.allow_return))
                .child(check("auto_move", "Move participants into their rooms automatically", plan.auto_move))
                .child(num_row("Close rooms after (minutes, 0 for no limit)", &minutes))
                .child(num_row("Countdown when closing (seconds)", &countdown))
        })
    }

    fn broadcast_row(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let input = match &self.rooms.broadcast {
            Some(input) => input.clone(),
            None => {
                let input = self.kept_box(String::new(), "Message to every room", window, cx, |_, _, _| {});
                self.rooms.broadcast = Some(input.clone());
                input
            }
        };
        let send = cx.listener(|this, _, window, cx| {
            let Some(input) = this.rooms.broadcast.clone() else { return };
            let text = input.read(cx).value().trim().to_owned();
            if text.is_empty() {
                return;
            }
            this.room_op(json!({"op": "broadcast", "text": text}), cx);
            input.update(cx, |i, cx| i.set_value("", window, cx));
            this.say("Sent to every room", cx);
        });
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(div().flex_1().child(text_box(p, &input)))
            .child(Self::small(p, "room-broadcast", "Broadcast", 0).on_click(send))
    }

    fn host_foot(&self, p: &Palette, plan: &Plan, cx: &mut Context<Self>) -> Div {
        // Each shares the row, as the web's .panel-foot buttons.
        let small = |id: &'static str, text: &'static str, kind: u8| Self::small(p, id, text, kind).flex_1();
        let foot = div().flex().flex_wrap().gap(px(6.)).p(px(10.));
        let foot = if plan.open {
            foot.child(
                small("rooms-close", "Close all rooms", 2)
                    .on_click(cx.listener(|this, _, _, cx| this.room_op(json!({"op": "close"}), cx))),
            )
        } else {
            foot.child(
                small("rooms-open", "Open all rooms", 1)
                    .on_click(cx.listener(|this, _, _, cx| this.room_op(json!({"op": "open"}), cx))),
            )
        };
        foot.child(
            small("rooms-add", "Add a room", 0)
                .on_click(cx.listener(|this, _, _, cx| this.room_op(json!({"op": "add"}), cx))),
        )
        .when(!plan.open, |d| {
            d.child(small("rooms-recreate", "Recreate", 0).on_click(cx.listener(|this, _, _, cx| {
                let then = Confirm::RoomOp(json!({"op": "recreate"}));
                this.confirm(
                    "Start over?".into(),
                    "The rooms and who goes where will be cleared.".into(),
                    "Recreate",
                    then,
                    cx,
                );
            })))
        })
        .when(self.my_room().is_some(), |d| {
            d.child(
                small("rooms-return", "Return to main room", 0)
                    .on_click(cx.listener(|this, _, _, cx| this.go_to_room(None, cx))),
            )
        })
    }

    fn host_body(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> (Div, Option<Div>) {
        let Some(plan) = self.plan() else {
            let body = Self::empty(p, "Split the meeting into smaller groups, then bring everyone back.");
            let foot = div().p(px(10.)).child(
                Self::small(p, "rooms-create", "Create breakout rooms", 1)
                    .on_click(cx.listener(|this, _, window, cx| this.open_rooms_dialog(window, cx))),
            );
            return (body, Some(foot));
        };
        let left = self.seconds_left();
        let status = if plan.open {
            format!("Rooms are open{}", left.map(|s| format!(", closing in {}", clock(s))).unwrap_or_default())
        } else {
            "Rooms are not open yet".into()
        };
        let mut body = div().child(div().px(px(4.)).pb(px(8.)).text_size(px(13.)).text_color(p.muted).child(status));
        for room in plan.rooms.clone() {
            body = body.child(self.room_card(p, &plan, &room, window, cx));
        }
        let left_out: Vec<String> = self
            .people
            .iter()
            .filter(|x| {
                !matches!(self.meta.role(&x.identity), "host" | "cohost") && !plan.assign.contains_key(&x.identity)
            })
            .map(|x| x.identity.clone())
            .collect();
        if !left_out.is_empty() {
            let rows: Vec<Div> = left_out.iter().map(|who| self.assign_row(p, who, None, &plan, cx)).collect();
            body = body.child(
                Self::card(p)
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::BOLD)
                            .child(format!("Not assigned ({})", left_out.len())),
                    )
                    .children(rows),
            );
        }
        body = body.child(self.options_card(p, &plan, window, cx)).child(self.broadcast_row(p, window, cx));
        let foot = self.host_foot(p, &plan, cx);
        (body, Some(foot))
    }

    pub fn rooms_body(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let (body, foot) = if self.is_host() { self.host_body(p, window, cx) } else { (self.guest_body(p, cx), None) };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(div().id("rooms-list").flex_1().min_h_0().overflow_y_scroll().p(px(8.)).child(body))
            .children(foot)
    }

    // ———— the Create dialog ————

    pub fn open_rooms_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value("2"));
        self._subs.push(cx.subscribe(&input, |_, _, ev: &InputEvent, cx| {
            if let InputEvent::Change = ev {
                cx.notify();
            }
        }));
        self.rooms.count = Some(input);
        self.rooms.mode = "auto";
        self.dialog_error = None;
        self.open_dialog(Dialog::Rooms, cx);
    }

    pub fn rooms_dialog(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(input) = &self.rooms.count else { return div() };
        let count = input.read(cx).value().trim().parse::<usize>().unwrap_or(1).max(1);
        let guests = self.people.iter().filter(|x| !matches!(self.meta.role(&x.identity), "host" | "cohost")).count();
        let per = (guests as f64 / count as f64 * 10.).round() / 10.;
        let mode = self.rooms.mode;
        let seg = |id: &'static str, value: &'static str, words: &'static str| {
            crate::ui::segment(p, id, words, mode == value).on_click(cx.listener(move |this, _, _, cx| {
                this.rooms.mode = value;
                cx.notify();
            }))
        };
        let chosen = ["auto", "manual", "choose"].iter().position(|m| *m == mode).unwrap_or(0);
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(div().w(px(180.)).child(field(p, "Number of rooms", input)))
            .child(crate::ui::segmented(
                p,
                "rooms-mode",
                chosen,
                vec![
                    seg("rooms-auto", "auto", "Assign automatically"),
                    seg("rooms-manual", "manual", "Assign manually"),
                    seg("rooms-choose", "choose", "Let people choose"),
                ],
            ))
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(p.faint)
                    .child(format!("About {per} {} per room.", if per == 1. { "person" } else { "people" })),
            )
            .children(self.dialog_error.clone().map(|e| error_line(p, e)))
            .child(primary(p, "rooms-create-go", "Create", false).w_full().on_click(cx.listener(|this, _, _, cx| {
                let count = this
                    .rooms
                    .count
                    .as_ref()
                    .map(|i| i.read(cx).value().trim().parse::<i64>().unwrap_or(2))
                    .unwrap_or(2);
                this.room_op(json!({"op": "create", "count": count, "mode": this.rooms.mode}), cx);
                this.close_dialog(cx);
            })))
    }
}

#[cfg(test)]
mod tests {
    use super::{Plan, clock};

    #[test]
    fn the_plan_reads_as_the_server_writes_it() {
        let plan: Plan = serde_json::from_value(serde_json::json!({
            "rooms": [{"id": 1, "name": "Room 1", "room": "abc-1"}],
            "assign": {"ann": 1}, "open": true, "allow_choose": false, "minutes": 10
        }))
        .unwrap();
        assert_eq!(plan.rooms[0].name, "Room 1");
        assert_eq!(plan.assign["ann"], 1);
        assert!(plan.open && !plan.allow_return);
        assert_eq!(clock(245), "4:05");
    }
}
