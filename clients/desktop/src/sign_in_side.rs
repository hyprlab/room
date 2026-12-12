//! The accent panel beside the sign-in form, as the web app's
//! (signin_meetings.html): the meetings the server's hosts chose to show
//! on the sign-in page, each to join as a guest. It fills once the server's
//! address is typed.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, SharedString, div, px};
use room_core::models::{Listed, local};

use crate::palette::Palette;
use crate::sign_in::{SignIn, SignInEvent};

impl SignIn {
    fn listed_row(&self, p: &Palette, i: usize, m: &Listed, cx: &mut Context<Self>) -> Div {
        let at = local(&m.start);
        let day = at.map(|t| t.format("%a, %b %-d").to_string()).unwrap_or_default();
        let time = at.map(|t| t.format("%-I:%M %p").to_string()).unwrap_or_default();
        let link = format!("{}/j/{}", self.server_url(cx).unwrap_or_default(), m.code);
        let sub = div()
            .flex()
            .items_center()
            .gap(px(5.))
            .text_size(px(12.5))
            .opacity(0.75)
            .child(crate::lists::minutes(m.duration * 60))
            .when(m.live, |d| {
                d.child("·")
                    .child(div().size(px(7.)).rounded_full().bg(p.accent_ink))
                    .child(div().font_weight(FontWeight::BOLD).child("Live now"))
            });
        div()
            .flex()
            .items_center()
            .gap(px(14.))
            .px(px(16.))
            .py(px(12.))
            .rounded(px(14.))
            .bg(p.accent_ink.opacity(0.07))
            .child(
                div()
                    .w(px(96.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .child(
                        div().text_size(px(11.)).font_weight(FontWeight::BOLD).opacity(0.75).child(day.to_uppercase()),
                    )
                    .child(div().text_size(px(14.5)).font_weight(FontWeight::BOLD).child(time)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().truncate().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(m.topic.clone()))
                    .child(sub),
            )
            .child(
                div()
                    .id(ElementId::Name(SharedString::from(format!("listed-join-{i}"))))
                    .px(px(17.))
                    .py(px(8.))
                    .rounded_full()
                    .bg(p.accent_ink)
                    .text_color(p.accent)
                    .text_size(px(13.5))
                    .font_weight(FontWeight::BOLD)
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(SignInEvent::Join(link.clone()))))
                    .child("Join"),
            )
    }

    /// The panel: its title, then the meetings, or why there are none.
    pub fn listed_panel(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let empty = |text: &'static str| {
            div().max_w(px(320.)).mx_auto().text_center().text_size(px(15.5)).opacity(0.8).child(text)
        };
        let body = match &self.listed {
            None => empty("Enter your server's address to see the meetings its hosts list here."),
            Some(list) if list.is_empty() => {
                empty("Nothing to show here yet. A host can list a meeting on this page when they schedule it.")
            }
            Some(list) => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .children(list.iter().enumerate().map(|(i, m)| self.listed_row(p, i, m, cx))),
        };
        div()
            .flex_1()
            .h_full()
            .bg(p.accent)
            .text_color(p.accent_ink)
            .flex()
            .items_center()
            .justify_center()
            .px(px(56.))
            .child(
                div()
                    .w(px(460.))
                    .max_w_full()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .mb(px(24.))
                            .text_center()
                            .text_size(px(38.))
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .child("Upcoming meetings"),
                    )
                    .child(body),
            )
    }
}
