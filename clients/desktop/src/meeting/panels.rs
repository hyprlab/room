//! The sidebar, open from joining: a segmented control at its head switches
//! between Chat (chat.rs) and Participants, with the waiting room at its
//! head for hosts (as the web app's panels.html, m-people.js). No rules
//! divide it: spacing and the panel's own shade do.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, SharedString, Window, div, px};
use room_core::call::Person;
use serde_json::json;

use super::{MeetingView, Panel, Pop};
use crate::palette::Palette;
use crate::ui::{avatar, count, ghost, icon, icon_button, label, segment, segmented};

pub const PANEL_W: f32 = 340.;

impl MeetingView {
    /// The sidebar's head: Chat and Participants side by side, each with
    /// what waits there unseen, `on` the one showing. The caller pads its
    /// sides.
    pub fn head(&self, p: &Palette, on: Option<Panel>, cx: &mut Context<Self>) -> Div {
        let waiting =
            (self.is_host() && on != Some(Panel::People) && !self.waiting.is_empty()).then_some(self.waiting.len());
        let tab = |id: &'static str, panel: Panel, text: String, badge: Option<usize>| {
            segment(p, id, text, on == Some(panel))
                .children(badge.map(|n| count(p, n)))
                .on_click(cx.listener(move |this, _, _, cx| this.show_panel(panel, cx)))
        };
        div().flex_none().pt(px(14.)).pb(px(6.)).child(segmented(
            p,
            "sidebar-tabs",
            usize::from(on == Some(Panel::People)),
            vec![
                tab("tab-chat", Panel::Chat, "Chat".into(), (self.unread_count() > 0).then_some(self.unread_count())),
                tab("tab-people", Panel::People, format!("Participants ({})", self.people.len()), waiting),
            ],
        ))
    }

    fn person_row(&self, p: &Palette, person: &Person, cx: &mut Context<Self>) -> Div {
        let role = match self.meta.role(&person.identity) {
            "host" => "Host",
            "cohost" => "Co-host",
            _ => "",
        };
        let tags: Vec<&str> =
            [role, if person.local { "me" } else { "" }].into_iter().filter(|t| !t.is_empty()).collect();
        let name = if tags.is_empty() { person.name.clone() } else { format!("{} ({})", person.name, tags.join(", ")) };
        let identity = person.identity.clone();
        let menu = (self.is_host() && !person.local).then(|| {
            let key = format!("pm-{identity}");
            icon_button(p, ElementId::Name(SharedString::from(key.clone())), "more", 16.)
                .relative()
                .child(crate::popover::anchor(key.clone()))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_pop(Pop::Person(identity.clone()), &key, window, cx)
                }))
        });
        self.with_menu(div(), Pop::Person(person.identity.clone()), cx)
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(10.))
            .py(px(6.))
            .rounded(px(10.))
            .hover(|s| s.bg(p.hover))
            .child(avatar(&person.name, 30.))
            .child(div().flex_1().min_w_0().truncate().text_size(px(14.)).child(name))
            .when(!person.attrs.hand.is_empty(), |d| d.child(icon("hand", 16., p.accent)))
            .child(icon(
                if person.mic_on { "mic" } else { "mic-off" },
                16.,
                if person.mic_on { p.muted } else { p.live },
            ))
            .child(icon(
                if person.camera.is_some() { "video" } else { "video-off" },
                16.,
                if person.camera.is_some() { p.muted } else { p.live },
            ))
            .children(menu)
    }

    pub fn admit(&mut self, identity: &str, cx: &mut Context<Self>) {
        self.act("admit", json!({"target": identity}), cx);
        self.waiting.retain(|x| x.identity != identity);
    }

    pub fn deny(&mut self, identity: &str, cx: &mut Context<Self>) {
        self.act("deny", json!({"target": identity}), cx);
        self.waiting.retain(|x| x.identity != identity);
    }

    fn waiting_room(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        if !self.is_host() || self.waiting.is_empty() {
            return None;
        }
        let rows = self.waiting.iter().map(|w| {
            let (admit, deny) = (w.identity.clone(), w.identity.clone());
            self.with_menu(div(), Pop::Waiting(w.identity.clone()), cx)
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .py(px(5.))
                .child(avatar(&w.name, 26.))
                .child(div().flex_1().min_w_0().truncate().text_size(px(14.)).child(w.name.clone()))
                .child(
                    ghost(p, ElementId::Name(SharedString::from(format!("admit-{admit}"))), "Admit")
                        .on_click(cx.listener(move |this, _, _, cx| this.admit(&admit, cx))),
                )
                .child(
                    icon_button(p, ElementId::Name(SharedString::from(format!("deny-{deny}"))), "close", 15.)
                        .on_click(cx.listener(move |this, _, _, cx| this.deny(&deny, cx))),
                )
        });
        Some(
            div()
                .pb(px(6.))
                .mb(px(10.))
                .rounded(px(12.))
                .bg(p.surface)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .px(px(10.))
                        .py(px(6.))
                        .child(label(p, format!("Waiting room ({})", self.waiting.len())).flex_1())
                        .child(ghost(p, "admit-all", "Admit all").on_click(cx.listener(|this, _, _, cx| {
                            this.act("admit", json!({"all": true}), cx);
                            this.waiting.clear();
                        }))),
                )
                .children(rows),
        )
    }

    /// Everyone, with the waiting room for hosts, and under them Invite and
    /// a host's Mute all and Lower hands.
    pub fn people_body(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut foot = div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .p(px(12.))
            .child(ghost(p, "invite", "Invite").on_click(cx.listener(|this, _, _, cx| this.copy_invite(cx))));
        if self.is_host() {
            foot = foot
                .child(
                    ghost(p, "mute-all", "Mute all")
                        .on_click(cx.listener(|this, _, _, cx| this.act("mute_all", json!({}), cx))),
                )
                .child(
                    ghost(p, "lower-hands", "Lower hands")
                        .on_click(cx.listener(|this, _, _, cx| this.act("lower_hands", json!({}), cx))),
                );
        }
        let list = div()
            .id("people-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(8.))
            .children(self.waiting_room(p, cx))
            .children(self.people.iter().map(|person| self.person_row(p, person, cx)));
        div().flex_1().min_h_0().flex().flex_col().child(list).child(foot)
    }

    /// The panel, sliding in or out: its full width drawn, as much of it
    /// showing as the slide has reached.
    pub fn panel_view(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let body = match self.panel_shown()? {
            Panel::People => self.people_body(p, cx),
            Panel::Chat => self.chat_body(p, window, cx),
        };
        let head = self.head(p, self.panel_shown(), cx).px(px(16.));
        let body = div().size_full().flex().flex_col().child(head).child(body);
        let share = self.panel_share();
        Some(
            div()
                .w(px(PANEL_W * share))
                .h_full()
                .flex_none()
                .overflow_hidden()
                .flex()
                .justify_end()
                .bg(p.panel)
                .text_color(p.ink)
                .child(div().w(px(PANEL_W)).h_full().flex_none().opacity(share).child(body)),
        )
    }
}
