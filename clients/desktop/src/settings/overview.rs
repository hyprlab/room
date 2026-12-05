//! Settings, Server, Overview: the web app's dashboard (dashboard.html).
//! The server's numbers, and the meetings running now, each to join in a
//! meeting window or to end (pressed twice). Fetched when opened and every
//! 15 seconds while it stays open. Admins only.

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, SharedString, Task, div, px};
use room_core::models::LiveMeeting;
use room_core::rt::io;
use serde_json::json;

use super::SettingsPage;
use crate::palette::Palette;
use crate::ui::{card, ghost, hint, setting_label};

const EVERY: Duration = Duration::from_secs(15);

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_048_576.)
}

impl SettingsPage {
    /// Fetches the overview now and every 15 seconds, until dropped.
    pub fn watch_overview(&mut self, cx: &mut Context<Self>) -> Task<()> {
        let Some(server) = self.account.as_ref().map(|a| a.server.clone()) else { return Task::ready(()) };
        cx.spawn(async move |this, cx| {
            loop {
                let probe = server.clone();
                let found = io(async move { probe.server_overview().await }).await;
                let kept = this.update(cx, |this, cx| {
                    match found {
                        Ok(overview) => this.overview = Some(overview),
                        Err(err) if err.status() == 404 => {
                            this.error = Some("This server runs a Room from before Overview came to the app. Update the server to see it; the other Server sections work.".into())
                        }
                        Err(err) => this.error = Some(err.to_string()),
                    }
                    cx.notify();
                });
                if kept.is_err() {
                    return;
                }
                cx.background_executor().timer(EVERY).await;
            }
        })
    }

    fn end_meeting(&mut self, id: i64, cx: &mut Context<Self>) {
        self.ending = None;
        self.post(format!("/dashboard/sessions/{id}/end"), json!({}), cx, |this, _, cx| {
            this.say("Meeting ended for everyone.", cx);
            this._refresh = Some(this.watch_overview(cx));
        });
    }

    fn join_live(&self, live: &LiveMeeting, cx: &mut Context<Self>) {
        let Some(account) = &self.account else { return };
        let target = crate::meeting::Target {
            server: account.server.clone(),
            code: live.code.clone(),
            passcode: live.passcode.clone(),
            name: account.me.name.clone(),
        };
        crate::meeting::open(target, cx);
    }

    fn live_row(&self, p: &Palette, live: &LiveMeeting, cx: &mut Context<Self>) -> Div {
        let id = live.id;
        let key = |what: &str| ElementId::Name(SharedString::from(format!("live-{what}-{id}")));
        let started = room_core::models::local(&live.started).map(|t| t.format("%-I:%M %p").to_string());
        let people = if live.present == 1 { "1 person".to_owned() } else { format!("{} people", live.present) };
        let facts = [Some(live.host.clone()), started.map(|s| format!("since {s}")), Some(people)];
        let row = live.clone();
        let end = if self.ending == Some(id) {
            ghost(p, key("end"), "End for all?")
                .text_color(p.danger)
                .border_color(p.danger)
                .on_click(cx.listener(move |this, _, _, cx| this.end_meeting(id, cx)))
        } else {
            ghost(p, key("end"), "End").on_click(cx.listener(move |this, _, _, cx| {
                this.ending = Some(id);
                cx.notify();
            }))
        };
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .py(px(10.))
            .border_b_1()
            .border_color(p.line)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(live.topic.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.5))
                            .text_color(p.faint)
                            .child(facts.into_iter().flatten().collect::<Vec<_>>().join(" · ")),
                    ),
            )
            .child(ghost(p, key("join"), "Join").on_click(cx.listener(move |this, _, _, cx| this.join_live(&row, cx))))
            .child(end)
    }

    pub fn overview_pane(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(o) = self.overview.clone() else {
            return div().text_color(p.faint).child(if self.error.is_some() { "" } else { "Loading…" });
        };
        let t = &o.totals;
        let present: i64 = o.live.iter().map(|l| l.present).sum();
        let stats = [
            ("Live meetings", o.live.len().to_string()),
            ("People in meetings", present.to_string()),
            ("Meetings this week", t.sessions_week.to_string()),
            ("Meeting minutes", t.minutes.to_string()),
            ("Accounts", t.users.to_string()),
            ("Recordings", megabytes(t.recordings)),
            ("Shared files", megabytes(t.uploads)),
        ];
        let tiles = div().flex().flex_wrap().gap(px(10.)).children(stats.map(|(name, value)| {
            card(p)
                .w(px(170.))
                .p(px(14.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().text_size(px(22.)).font_weight(FontWeight::BOLD).child(value))
                .child(div().text_size(px(12.5)).text_color(p.muted).child(name))
        }));
        let server = self.host().unwrap_or_default();
        let live = if o.live.is_empty() {
            div().child(hint(
                p,
                "No meetings running. Meetings in progress on this server show here, with how many people are in each.",
            ))
        } else {
            div().children(o.live.iter().map(|l| self.live_row(p, l, cx)))
        };
        div()
            .flex()
            .flex_col()
            .child(hint(p, format!("{server} runs Room {}.", o.version)).mb(px(14.)))
            .child(tiles)
            .child(setting_label(p, "Live now"))
            .child(live)
    }
}
