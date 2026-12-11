//! Dashboard, for admins, as the web app's page (dashboard.html): the
//! server's numbers, and the meetings running now, each to join or to end
//! for everyone (asked first).

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, SharedString, div, px};
use room_core::models::{LiveMeeting, local};

use crate::pages::{plain, strong, table};
use crate::palette::Palette;
use crate::portal::{Ask, Portal, PortalDo, PortalEvent};
use crate::ui::{card, ghost, setting_label};

fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_048_576.)
}

impl Portal {
    fn running_row(&self, p: &Palette, live: &LiveMeeting, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let key = |what: &str| ElementId::Name(SharedString::from(format!("dash-{what}-{}", live.id)));
        let started = local(&live.started).map(|t| t.format("%a, %b %-d · %-I:%M %p").to_string()).unwrap_or_default();
        let (code, passcode) = (live.code.clone(), live.passcode.clone());
        let ask = Ask {
            title: "End this meeting for everyone in it?".into(),
            text: String::new(),
            yes: "End",
            then: PortalDo::EndSession(live.id),
        };
        let tools = div()
            .flex()
            .justify_end()
            .gap(px(6.))
            .child(
                ghost(p, key("join"), "Join")
                    .py(px(3.))
                    .text_size(px(12.5))
                    .on_click(cx.listener(move |this, _, _, cx| this.enter(&code, &passcode, cx))),
            )
            .child(
                crate::ui::danger(p, key("end"), "End")
                    .py(px(3.))
                    .text_size(px(12.5))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(PortalEvent::Confirm(ask.clone())))),
            );
        vec![
            strong(p, live.topic.clone()),
            plain(live.host.clone()),
            plain(started),
            plain(live.present.to_string()),
            tools.into_any_element(),
        ]
    }

    pub fn dashboard_page(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let page = div().max_w(px(860.)).flex().flex_col().gap(px(12.));
        let Some(o) = self.overview.clone() else {
            return page.child(div().text_color(p.faint).child(self.error.clone().unwrap_or("Loading…".into())));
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
        let tiles = div().flex().flex_wrap().gap(px(12.)).children(stats.map(|(name, value)| {
            card(p)
                .w(px(186.))
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().text_size(px(26.)).font_weight(FontWeight::EXTRA_BOLD).child(value))
                .child(div().text_size(px(13.)).text_color(p.muted).child(name))
        }));
        let live = if o.live.is_empty() {
            self.empty(
                p,
                "No meetings running",
                "Meetings in progress on this server show here, with how many people are in each.",
            )
        } else {
            let rows = o.live.iter().map(|l| self.running_row(p, l, cx)).collect();
            table(p, &["Topic", "Host", "Started", "People", ""], &[0.3, 0.2, 0.22, 0.1, 0.18], rows)
        };
        page.child(tiles).child(setting_label(p, "Live now")).child(live)
    }
}
