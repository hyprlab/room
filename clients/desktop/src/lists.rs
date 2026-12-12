//! The Meetings page (Upcoming, Always available, Previous, Personal room)
//! and Recordings, as the web app lists them (meetings.html, recordings.html).

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, SharedString, div, px};
use room_core::models::{Meeting, PastSession, Recording, local};
use room_core::rt::io;

use crate::pages::{facts, panel, panel_head, plain, strong, table, tool};
use crate::palette::Palette;
use crate::portal::{Page, Portal, PortalEvent, Tab};
use crate::ui::{card, ghost, label, primary};

const TABS: [(Tab, &str); 4] = [
    (Tab::Upcoming, "Upcoming"),
    (Tab::Anytime, "Always available"),
    (Tab::Previous, "Previous"),
    (Tab::Personal, "Personal room"),
];

pub fn minutes(seconds: i64) -> String {
    let total = seconds / 60;
    match (total / 60, total % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

impl Portal {
    fn tabs(&self, p: &Palette, on: Tab, cx: &mut Context<Self>) -> Div {
        div().flex().gap(px(4.)).border_b_1().border_color(p.line).mb(px(20.)).children(TABS.map(|(tab, text)| {
            let chosen = tab == on;
            div()
                .id(ElementId::Name(SharedString::from(format!("tab-{}", tab.key()))))
                .px(px(14.))
                .py(px(10.))
                .text_size(px(14.))
                .font_weight(if chosen { FontWeight::BOLD } else { FontWeight::MEDIUM })
                .text_color(if chosen { p.ink } else { p.muted })
                .border_b_2()
                .border_color(if chosen { p.accent } else { gpui_kit::transparent_black() })
                .on_click(cx.listener(move |this, _, _, cx| this.go(Page::Meetings(tab), cx)))
                .child(text)
        }))
    }

    /// Previous, as the web app's table: started, topic, ID, length,
    /// people, and its Report.
    fn sessions_table(&self, p: &Palette, sessions: &[PastSession], cx: &mut Context<Self>) -> Div {
        let rows = sessions
            .iter()
            .map(|s| {
                let when =
                    local(&s.started).map(|t| t.format("%a, %b %-d · %-I:%M %p").to_string()).unwrap_or_default();
                let id = s.id;
                let report = ghost(p, ElementId::Name(SharedString::from(format!("report-{id}"))), "Report")
                    .py(px(3.))
                    .px(px(9.))
                    .text_size(px(12.5))
                    .on_click(cx.listener(move |this, _, _, cx| this.go(Page::Report(id), cx)));
                vec![
                    plain(when),
                    strong(p, s.topic.clone()),
                    plain(s.pretty.clone()),
                    plain(minutes(s.seconds)),
                    plain(s.people.to_string()),
                    div().flex().justify_end().child(report).into_any_element(),
                ]
            })
            .collect();
        table(p, &["Started", "Topic", "Meeting ID", "Length", "People", ""], &[0.2, 0.3, 0.16, 0.1, 0.1, 0.14], rows)
    }

    /// The Personal room tab, as the web app's personal_room.html.
    fn personal_card(&self, p: &Palette, m: &Meeting, host_key: &str, cx: &mut Context<Self>) -> Div {
        let (go, link, id) = (m.clone(), m.clone(), m.id);
        let start = primary(p, "pr-start", "Start", false)
            .w(px(90.))
            .on_click(cx.listener(move |this, _, _, cx| this.start(&go, cx)));
        let passcode = if m.passcode.is_empty() { "None".to_owned() } else { m.passcode.clone() };
        panel(p)
            .child(panel_head(label(p, "Personal room"), &m.topic, Some(start.into_any_element())))
            .child(facts(
                p,
                vec![
                    ("Meeting ID", m.pretty.clone()),
                    ("Passcode", passcode),
                    ("Host key", host_key.to_owned()),
                    ("Link", m.url.clone()),
                ],
            ))
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .child(
                        tool(p, "pr-link", "link", "Copy link")
                            .on_click(cx.listener(move |this, _, _, cx| this.copy_link(&link, cx))),
                    )
                    .child(
                        tool(p, "pr-invite", "copy", "Copy invitation")
                            .on_click(cx.listener(move |this, _, _, cx| this.copy_invitation(id, cx))),
                    )
                    .child(
                        tool(p, "pr-edit", "edit", "Edit")
                            .on_click(cx.listener(move |this, _, _, cx| this.edit(id, cx))),
                    ),
            )
            .child(div().text_size(px(13.)).text_color(p.faint).child(
                "The host key lets you take over as host from any device, signed in or not. Keep it to yourself.",
            ))
    }

    /// A tab with nothing in it, as the web app's, with its button.
    fn empty_tab(&self, p: &Palette, tab: Tab, cx: &mut Context<Self>) -> Div {
        let (title, text, button): (&str, &str, Option<(&str, bool)>) = match tab {
            Tab::Upcoming => (
                "No upcoming meetings",
                "Meetings you schedule, or are an alternative host of, show here.",
                Some(("Schedule a meeting", false)),
            ),
            Tab::Anytime => (
                "No meetings without a set time",
                "A meeting with no set time keeps one link and opens whenever someone joins.",
                Some(("Create a meeting", true)),
            ),
            _ => ("No meetings yet", "When a meeting ends, its attendance and polls are kept here.", None),
        };
        self.empty(p, title, text).children(button.map(|(words, anytime)| {
            primary(p, "empty-go", words, false).mt(px(10.)).px(px(18.)).on_click(cx.listener(move |this, _, _, cx| {
                let account = this.account.clone();
                cx.emit(if anytime { PortalEvent::ScheduleAnytime(account) } else { PortalEvent::Schedule(account) });
            }))
        }))
    }

    pub fn meetings_page(&self, p: &Palette, tab: Tab, cx: &mut Context<Self>) -> Div {
        let mut page = div().max_w(px(860.)).flex().flex_col().gap(px(10.)).child(self.tabs(p, tab, cx));
        let Some((shown, list)) = self.list.as_ref().filter(|(t, _)| *t == tab) else {
            return page.child(div().text_color(p.faint).child(self.error.clone().unwrap_or("Loading…".into())));
        };
        let _ = shown;
        if tab == Tab::Previous {
            if list.sessions.is_empty() {
                return page.child(self.empty_tab(p, tab, cx));
            }
            return page.child(self.sessions_table(p, &list.sessions, cx));
        }
        if tab == Tab::Personal
            && let Some(m) = list.meetings.first()
        {
            return page.child(self.personal_card(p, m, &list.host_key, cx));
        }
        if list.meetings.is_empty() {
            return page.child(self.empty_tab(p, tab, cx));
        }
        for m in list.meetings.clone() {
            page = page.child(self.meeting_row(p, "list", &m, tab != Tab::Personal, cx));
        }
        page
    }

    /// A recording as the web app's card: its picture (here it opens in
    /// this computer's player), what and when, its size, who made it, and
    /// Download and Delete.
    fn recording_card(&self, p: &Palette, r: &Recording, cx: &mut Context<Self>) -> Div {
        let when = local(&r.created).map(|t| t.format("%a, %b %-d · %-I:%M %p").to_string()).unwrap_or_default();
        let size = format!("{:.1} MB", r.size as f64 / 1_048_576.);
        let key = |what: &str| ElementId::Name(SharedString::from(format!("rec-{what}-{}", r.token)));
        let (play, save) = (r.clone(), r.clone());
        let ask = crate::portal::Ask {
            title: "Delete this recording?".into(),
            text: "The file is removed from the server for good.".into(),
            yes: "Delete",
            then: crate::portal::PortalDo::DeleteRecording(r.token.clone()),
        };
        let picture = div()
            .id(key("play"))
            .w_full()
            .h(px(170.))
            .rounded_t(px(14.))
            .bg(gpui_kit::black())
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.download(&play, cx)))
            .child(crate::ui::icon("play", 34., gpui_kit::white().opacity(0.85)));
        let sub = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .text_size(px(12.5))
            .text_color(p.faint)
            .child(format!("{when} · {} · {size} · by {}", minutes(r.seconds), r.by))
            .when(r.status != "done", |d| {
                d.child(" · ").child(crate::ui::chip(p, "in progress").bg(p.field).text_color(p.muted))
            });
        card(p).flex().flex_col().child(picture).child(
            div()
                .p(px(14.))
                .flex()
                .items_start()
                .gap(px(8.))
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
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(r.topic.clone()),
                        )
                        .child(sub),
                )
                .child(
                    crate::ui::tip(crate::ui::icon_button(p, key("download"), "download", 16.), "Download")
                        .on_click(cx.listener(move |this, _, _, cx| this.download(&save, cx))),
                )
                .child(
                    crate::ui::tip(crate::ui::icon_button(p, key("delete"), "delete", 16.), "Delete")
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(PortalEvent::Confirm(ask.clone())))),
                ),
        )
    }

    /// Saves a recording to Downloads (it needs the account's sign-in, which
    /// a browser opened on its link wouldn't have), then shows it.
    fn download(&mut self, rec: &Recording, cx: &mut Context<Self>) {
        let name = format!(
            "{} {}.{}",
            rec.topic,
            rec.created.get(..10).unwrap_or(""),
            rec.url.rsplit('.').next().unwrap_or("webm")
        );
        self.save_and_open(rec.url.clone(), name, cx);
    }

    /// Saves what the server has at `url` (with the account's sign-in) to
    /// Downloads as `name`, then opens it.
    pub fn save_and_open(&mut self, url: String, name: String, cx: &mut Context<Self>) {
        let server = self.account.server.clone();
        self.say("Downloading…", cx);
        cx.spawn(async move |this, cx| {
            let saved = io(async move {
                let bytes = server.download(&url).await.map_err(|e| e.to_string())?;
                crate::downloads::save(&name, &bytes)
            })
            .await;
            let _ = this.update(cx, |this, cx| match saved {
                Ok(path) => {
                    this.say(format!("Saved to {}", path.display()), cx);
                    cx.open_url(&format!("file://{}", path.display()));
                }
                Err(err) => this.say(err, cx),
            });
        })
        .detach();
    }

    pub fn recordings_page(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut page = div().max_w(px(860.)).flex().flex_col().gap(px(10.));
        match &self.recordings {
            None => page.child(div().text_color(p.faint).child(self.error.clone().unwrap_or("Loading…".into()))),
            Some(list) if list.is_empty() => {
                page.child(self.empty(
                    p,
                    "No recordings here",
                    "Meetings are end-to-end encrypted, so a recording is saved on the computer of the person who records it. Recordings made before then are listed here until you delete them.",
                ))
            }
            Some(list) => {
                // Two to a row, as the web app's grid.
                for pair in list.clone().chunks(2) {
                    let mut row = div().flex().gap(px(16.));
                    for r in pair {
                        row = row.child(div().flex_1().min_w_0().child(self.recording_card(p, r, cx)));
                    }
                    if pair.len() == 1 {
                        row = row.child(div().flex_1());
                    }
                    page = page.child(row);
                }
                page
            }
        }
    }
}
