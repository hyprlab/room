//! The sidebar, open from joining: a segmented control at its head switches
//! between Chat (chat.rs) and Participants, with the waiting room at its
//! head for hosts (as the web app's panels.html, m-people.js). No rules
//! divide it: spacing and the panel's own shade do.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{AppContext, Context, Div, ElementId, Entity, FontWeight, SharedString, Window, div, px};
use room_core::call::Person;
use serde_json::json;

use super::asks::Confirm;
use super::dialogs::Dialog;
use super::{MeetingView, Panel, Pop};
use crate::palette::Palette;
use crate::ui::{avatar, count, ghost, icon, icon_button, label, segment, segmented, text_box};

pub const PANEL_W: f32 = 340.;

impl MeetingView {
    /// The sidebar's head: Chat and Participants side by side, each with
    /// what waits there unseen, `on` the one showing. The caller pads its
    /// sides.
    pub fn head(&self, p: &Palette, on: Option<Panel>, cx: &mut Context<Self>) -> Div {
        if let Some(panel) = on.filter(|o| !o.tabbed()) {
            // Outside full screen it closes; in it, the sidebar's own
            // buttons beside it do.
            let close = (!self.cinema.on).then(|| {
                icon_button(p, "panel-close", "close", 18.)
                    .on_click(cx.listener(|this, _, _, cx| this.hide_sidebar(cx)))
            });
            return div()
                .flex_none()
                .h(px(54.))
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_size(px(15.)).font_weight(FontWeight::EXTRA_BOLD).child(panel.title()))
                .children(close);
        }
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
                tab("tab-people", Panel::People, self.people_tab(), waiting),
            ],
        ))
    }

    /// Participants' tab, with how many are here unless the host hides
    /// the number from everyone else.
    fn people_tab(&self) -> String {
        if self.meta.allowed("show_count") || self.is_host() {
            format!("Participants ({})", self.people.len())
        } else {
            "Participants".into()
        }
    }

    /// Someone in Participants, as the web app's m-people.js row: their
    /// face, name over their role, a raised hand, microphone and camera,
    /// and a "…" for their menu.
    fn person_row(&self, p: &Palette, person: &Person, cx: &mut Context<Self>) -> Div {
        let role = match self.meta.role(&person.identity) {
            "host" => "Host",
            "cohost" => "Co-host",
            _ => "",
        };
        let tags: Vec<&str> =
            [role, if person.local { "me" } else { "" }].into_iter().filter(|t| !t.is_empty()).collect();
        let sub = (!tags.is_empty()).then(|| format!("({})", tags.join(", ")));
        let identity = person.identity.clone();
        let key = format!("pm-{identity}");
        let menu = icon_button(p, ElementId::Name(SharedString::from(key.clone())), "more", 16.)
            .relative()
            .child(crate::popover::anchor(key.clone()))
            .on_click(
                cx.listener(move |this, _, window, cx| this.open_pop(Pop::Person(identity.clone()), &key, window, cx)),
            );
        let who = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(div().truncate().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child(person.name.clone()))
            .children(sub.map(|s| div().text_size(px(11.5)).text_color(p.faint).child(s)));
        self.with_menu(div(), Pop::Person(person.identity.clone()), cx)
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(8.))
            .py(px(6.))
            .rounded(px(10.))
            .hover(|s| s.bg(p.hover))
            .child(self.face(person, 32.))
            .child(who)
            .when(!person.attrs.hand.is_empty(), |d| d.child(div().text_size(px(16.)).child("✋")))
            .child(icon(
                if person.mic_on { "mic" } else { "mic-off" },
                17.,
                if person.mic_on { p.muted } else { p.live },
            ))
            .child(icon(
                if person.camera.is_some() { "video" } else { "video-off" },
                17.,
                if person.camera.is_some() { p.muted } else { p.live },
            ))
            .child(menu)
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
                    small_primary(p, ElementId::Name(SharedString::from(format!("admit-{admit}"))), "Admit")
                        .on_click(cx.listener(move |this, _, _, cx| this.admit(&admit, cx))),
                )
                .child(
                    ghost(p, ElementId::Name(SharedString::from(format!("deny-{deny}"))), "Remove")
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
                        .child(small_primary(p, "admit-all", "Admit all").on_click(cx.listener(|this, _, _, cx| {
                            this.act("admit", json!({"all": true}), cx);
                            this.waiting.clear();
                        }))),
                )
                .children(rows),
        )
    }

    /// Everyone in the web app's order (m-people.js sorted): me, the
    /// hosts, raised hands by when they went up, the unmuted, the rest by
    /// name; those matching the search.
    fn sorted_people(&self, query: &str) -> Vec<&Person> {
        let weight = |x: &Person| match () {
            _ if x.local => 0,
            _ if matches!(self.meta.role(&x.identity), "host" | "cohost") => 1,
            _ if !x.attrs.hand.is_empty() => 2,
            _ if x.mic_on => 3,
            _ => 4,
        };
        let mut list: Vec<&Person> =
            self.people.iter().filter(|x| x.name.to_lowercase().contains(&query.to_lowercase())).collect();
        list.sort_by(|a, b| {
            weight(a).cmp(&weight(b)).then_with(|| a.attrs.hand.cmp(&b.attrs.hand)).then_with(|| a.name.cmp(&b.name))
        });
        list
    }

    /// The search over Participants, made once the window is there.
    pub fn people_search(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(input) = &self.people_search {
            return input.clone();
        }
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Find a participant"));
        self._subs.push(cx.subscribe(&input, |_, _, ev: &InputEvent, cx| {
            if let InputEvent::Change = ev {
                cx.notify();
            }
        }));
        self.people_search = Some(input.clone());
        input
    }

    /// Under the list: Invite, and for a host Mute all and More; for anyone
    /// else Raise hand.
    fn people_foot(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let foot = div().flex().flex_wrap().gap(px(6.)).p(px(10.)).child(
            wide(ghost(p, "invite", "Invite"))
                .on_click(cx.listener(|this, _, _, cx| this.open_dialog(Dialog::Info, cx))),
        );
        if !self.is_host() {
            return foot.child(wide(ghost(p, "raise-hand", "Raise hand")).on_click(cx.listener(|this, _, _, cx| {
                let hand = this.my_hand();
                this.act("hand", json!({"value": !hand}), cx);
            })));
        }
        let allow = self.meta.allowed("allow_unmute");
        foot.child(wide(ghost(p, "mute-all", "Mute all")).on_click(cx.listener(move |this, _, _, cx| {
            let then = Confirm::Act("mute_all", json!({"allow_unmute": allow}));
            this.confirm("Mute everyone?".into(), "Everyone except hosts will be muted.".into(), "Mute all", then, cx);
        })))
        .child(
            wide(ghost(p, "people-more", "More"))
                .relative()
                .child(crate::popover::anchor("people-more"))
                .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::PeopleMore, "people-more", window, cx))),
        )
    }

    /// Everyone, with the waiting room for hosts and a search over them,
    /// and under them the footer.
    pub fn people_body(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let search = self.people_search(window, cx);
        let query = search.read(cx).value().trim().to_owned();
        let rows: Vec<Div> = self.sorted_people(&query).into_iter().map(|x| self.person_row(p, x, cx)).collect();
        let none = rows.is_empty().then(|| {
            div().py(px(18.)).px(px(8.)).text_center().text_color(p.faint).text_size(px(13.)).child("No one matches.")
        });
        let list = div()
            .id("people-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(8.))
            .children(self.waiting_room(p, cx))
            .child(panel_label(p, format!("In the meeting ({})", self.people.len())))
            .children(rows)
            .children(none);
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(div().px(px(8.)).pt(px(8.)).child(text_box(p, &search)))
            .child(list)
            .child(self.people_foot(p, cx))
    }

    /// What a panel holds, under its head.
    pub fn panel_body(&mut self, panel: Panel, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        match panel {
            Panel::People => self.people_body(p, window, cx),
            Panel::Chat => self.chat_body(p, window, cx),
            Panel::Rooms => self.rooms_body(p, window, cx),
            Panel::Polls => self.polls_body(p, window, cx),
            Panel::Transcript => self.transcript_body(p, window, cx),
        }
    }

    /// The panel, sliding in or out: its full width drawn, as much of it
    /// showing as the slide has reached.
    pub fn panel_view(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let shown = self.panel_shown()?;
        let body = self.panel_body(shown, p, window, cx);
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

/// A footer button that shares the row with the others, as .panel-foot's.
fn wide(b: gpui_kit::Stateful<Div>) -> gpui_kit::Stateful<Div> {
    b.flex_1().justify_center().h(px(34.))
}

/// A small yellow button, as the web's .btn--primary.btn--xs.
fn small_primary(p: &Palette, id: impl Into<ElementId>, text: &'static str) -> gpui_kit::Stateful<Div> {
    crate::ui::primary(p, id, text, false).h(px(28.)).px(px(10.)).text_size(px(12.5)).rounded(px(8.))
}

/// The small capitals over a part of a panel, with its count.
fn panel_label(p: &Palette, text: String) -> Div {
    div().px(px(8.)).pt(px(10.)).pb(px(6.)).child(label(p, text))
}
