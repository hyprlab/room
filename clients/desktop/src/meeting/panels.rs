//! The side panel, as Zoom's and the web app's (panels.html, m-people.js,
//! m-chat.js): Participants, with the waiting room at its head for hosts;
//! and Chat.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, SharedString, Window, div, px};
use room_core::call::Person;
use room_core::models::local;
use serde_json::json;

use super::{MeetingView, Panel, Pop};
use crate::palette::Palette;
use crate::ui::{avatar, ghost, icon, icon_button, label, text_box};

pub const PANEL_W: f32 = 340.;

impl MeetingView {
    fn head(&self, p: &Palette, title: String, cx: &mut Context<Self>) -> Div {
        div()
            .h(px(52.))
            .flex_none()
            .px(px(16.))
            .flex()
            .items_center()
            .border_b_1()
            .border_color(p.line)
            .child(div().flex_1().text_size(px(15.)).font_weight(FontWeight::BOLD).child(title))
            .child(icon_button(p, "panel-close", "close", 17.).on_click(cx.listener(|this, _, _, cx| {
                this.panel = None;
                cx.notify();
            })))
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
            icon_button(p, ElementId::Name(SharedString::from(format!("pm-{identity}"))), "more", 16.).on_click(
                cx.listener(move |this, _, window, cx| this.open_pop(Pop::Person(identity.clone()), window, cx)),
            )
        });
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(10.))
            .py(px(6.))
            .rounded(px(8.))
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

    fn waiting_room(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        if !self.is_host() || self.waiting.is_empty() {
            return None;
        }
        let rows = self.waiting.iter().map(|w| {
            let (admit, deny) = (w.identity.clone(), w.identity.clone());
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .py(px(5.))
                .child(avatar(&w.name, 26.))
                .child(div().flex_1().min_w_0().truncate().text_size(px(14.)).child(w.name.clone()))
                .child(ghost(p, ElementId::Name(SharedString::from(format!("admit-{admit}"))), "Admit").on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.act("admit", json!({"target": admit}), cx);
                        this.waiting.retain(|x| x.identity != admit);
                    }),
                ))
                .child(
                    icon_button(p, ElementId::Name(SharedString::from(format!("deny-{deny}"))), "close", 15.).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.act("deny", json!({"target": deny}), cx);
                            this.waiting.retain(|x| x.identity != deny);
                        }),
                    ),
                )
        });
        Some(
            div()
                .pb(px(8.))
                .mb(px(8.))
                .border_b_1()
                .border_color(p.line)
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

    fn people_panel(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut foot = div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .p(px(12.))
            .border_t_1()
            .border_color(p.line)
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
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.head(p, format!("Participants ({})", self.people.len()), cx))
            .child(list)
            .child(foot)
    }

    fn chat_input(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::Entity<InputState> {
        if let Some(input) = &self.chat_input {
            return input.clone();
        }
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Message everyone"));
        self._subs.push(cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = ev {
                this.send_chat(window, cx);
            }
        }));
        self.chat_input = Some(input.clone());
        input
    }

    fn chat_panel(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let input = self.chat_input(window, cx);
        let messages = self.chat.iter().map(|m| {
            let when = local(&m.at).map(|t| t.format("%-I:%M %p").to_string()).unwrap_or_default();
            let to = if m.to == "everyone" {
                String::new()
            } else {
                format!(" to {}", if m.to_name.is_empty() { "hosts" } else { &m.to_name })
            };
            let body = if m.deleted { "This message was deleted.".to_owned() } else { m.body.clone() };
            let file =
                m.file.as_ref().map(|f| div().text_size(px(13.)).text_color(p.accent).child(format!("📎 {}", f.name)));
            crate::assets::emoji_fallback(div())
                .px(px(14.))
                .py(px(6.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .items_baseline()
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::BOLD)
                                .child(format!("{}{to}", m.from_name)),
                        )
                        .child(div().text_size(px(11.5)).text_color(p.faint).child(when)),
                )
                .child(div().text_size(px(14.)).text_color(if m.deleted { p.faint } else { p.ink }).child(body))
                .children(file)
        });
        let chat_off = !self.is_host() && self.meta.state.get("chat").and_then(|v| v.as_str()) == Some("none");
        let composer = if chat_off {
            div().p(px(14.)).text_size(px(13.)).text_color(p.faint).child("The host has turned chat off.")
        } else {
            div().p(px(12.)).border_t_1().border_color(p.line).child(text_box(p, &input))
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.head(p, "Chat".into(), cx))
            .child(div().id("chat-list").flex_1().min_h_0().overflow_y_scroll().py(px(8.)).children(messages))
            .child(composer)
    }

    pub fn panel_view(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let body = match self.panel? {
            Panel::People => self.people_panel(p, cx),
            Panel::Chat => self.chat_panel(p, window, cx),
        };
        Some(
            div()
                .w(px(PANEL_W))
                .h_full()
                .flex_none()
                .bg(p.panel)
                .border_l_1()
                .border_color(p.line)
                .text_color(p.ink)
                .child(body),
        )
    }
}
