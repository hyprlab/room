//! A meeting's page and a session's report, as the web app's
//! (meeting_detail.html, report.html), and the pieces they share with the
//! Meetings tabs: the panel card, its facts, and the data table.

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, ElementId, FontWeight, SharedString, Stateful, div, px, relative};
use room_core::models::{Attendee, Meeting, PastSession, local};

use crate::lists::minutes;
use crate::palette::Palette;
use crate::portal::{Ask, Page, Portal, PortalDo, PortalEvent};
use crate::ui::{card, ghost, icon, label, primary};

/// A card of the page, as the web app's `.panel-card`.
pub fn panel(p: &Palette) -> Div {
    card(p).px(px(22.)).py(px(20.)).flex().flex_col().gap(px(14.))
}

/// The card's head: a small label over the title, and what goes right of it.
pub fn panel_head(kicker: impl IntoElement, title: &str, side: Option<AnyElement>) -> Div {
    div()
        .flex()
        .items_start()
        .justify_between()
        .gap(px(14.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(kicker)
                .child(div().text_size(px(21.)).font_weight(FontWeight::EXTRA_BOLD).child(title.to_owned())),
        )
        .children(side)
}

/// Facts as the web app's `<dl class="facts">`: names left, values right.
pub fn facts(p: &Palette, rows: Vec<(&str, String)>) -> Div {
    let names = div().flex().flex_col().gap(px(7.)).children(
        rows.iter()
            .map(|(name, _)| div().text_color(p.faint).font_weight(FontWeight::SEMIBOLD).child(name.to_string())),
    );
    let values = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(7.))
        .children(rows.into_iter().map(|(_, value)| div().font_weight(FontWeight::MEDIUM).child(value)));
    div().flex().gap(px(18.)).text_size(px(14.)).child(names).child(values)
}

/// A small ghost button with an icon, as the web app's `.btn--ghost.btn--xs`.
pub fn tool(p: &Palette, id: impl Into<ElementId>, glyph: &str, text: &str) -> Stateful<Div> {
    ghost(p, id, "").py(px(4.)).px(px(9.)).text_size(px(12.5)).child(icon(glyph, 15., p.ink)).child(text.to_owned())
}

/// A table as the web app's `.data`: `widths` are each column's share.
pub fn table(p: &Palette, heads: &[&str], widths: &[f32], rows: Vec<Vec<AnyElement>>) -> Div {
    let cell = |w: f32| div().flex_basis(relative(w)).flex_grow(w).min_w_0().px(px(10.));
    let head = div()
        .flex()
        .py(px(8.))
        .border_b_1()
        .border_color(p.line_strong)
        .children(heads.iter().zip(widths).map(|(h, w)| cell(*w).child(label(p, h.to_string()))));
    let body = rows.into_iter().map(|row| {
        div()
            .flex()
            .items_center()
            .py(px(10.))
            .border_b_1()
            .border_color(p.line)
            .text_color(p.muted)
            .children(row.into_iter().zip(widths).map(|(c, w)| cell(*w).child(c)))
    });
    div().flex().flex_col().text_size(px(13.5)).child(head).children(body)
}

pub fn strong(p: &Palette, text: impl Into<SharedString>) -> AnyElement {
    div().truncate().text_color(p.ink).font_weight(FontWeight::SEMIBOLD).child(text.into()).into_any_element()
}

pub fn plain(text: impl Into<SharedString>) -> AnyElement {
    div().truncate().child(text.into()).into_any_element()
}

fn when(iso: &str, format: &str) -> String {
    local(iso).map(|t| t.format(format).to_string()).unwrap_or_default()
}

/// What kind of meeting, as the web app's page says over its topic.
fn kind_words(m: &Meeting) -> String {
    let base = match m.kind.as_str() {
        "scheduled" => "Scheduled",
        "instant" => "Instant",
        "anytime" => "Always available",
        _ => "Personal room",
    };
    match (m.kind.as_str(), m.theater) {
        ("scheduled" | "instant", true) => format!("{base} theater"),
        ("scheduled" | "instant", false) => format!("{base} meeting"),
        (_, true) => format!("{base} · Theater"),
        _ => base.to_owned(),
    }
}

impl Portal {
    fn kicker(&self, p: &Palette, text: String, live: bool) -> Div {
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(label(p, text))
            .when(live, |d| d.child(crate::ui::chip(p, "Live")))
    }

    /// One of the account's meetings: what it is, when, its facts and its
    /// tools, then its past sessions with their reports.
    pub fn meeting_detail(&self, p: &Palette, id: i64, cx: &mut Context<Self>) -> Div {
        let page = div().max_w(px(860.)).flex().flex_col().gap(px(16.));
        let Some(data) = self.meeting.as_ref().filter(|m| m.meeting.id == id) else {
            return page.child(div().text_color(p.faint).child(self.error.clone().unwrap_or("Loading…".into())));
        };
        let m = &data.meeting;
        let start = (m.kind == "scheduled").then(|| m.starts()).flatten();
        let go = m.clone();
        let button = primary(p, "mp-start", if m.live { "Join" } else { "Start" }, false)
            .w(px(90.))
            .on_click(cx.listener(move |this, _, _, cx| this.start(&go, cx)));
        let mut rows = Vec::new();
        if let Some(t) = start {
            let repeats = if m.recurrence != "none" { format!(" · repeats {}", m.recurrence) } else { String::new() };
            rows.push((
                "When",
                format!("{} · {}{repeats}", t.format("%a, %b %-d · %-I:%M %p"), minutes(m.duration * 60)),
            ));
        }
        rows.push(("Meeting ID", m.pretty.clone()));
        rows.push(("Passcode", if m.passcode.is_empty() { "None".into() } else { m.passcode.clone() }));
        if !m.alt_hosts.is_empty() {
            rows.push(("Alternative hosts", m.alt_hosts.replace(',', ", ")));
        }
        rows.push(("Link", m.url.clone()));
        let card = panel(p)
            .child(panel_head(self.kicker(p, kind_words(m), m.live), &m.topic, Some(button.into_any_element())))
            .when(!m.agenda.is_empty(), |d| d.child(div().text_color(p.muted).child(m.agenda.clone())))
            .child(facts(p, rows))
            .child(self.meeting_tools(p, m, start.is_some(), cx));
        page.child(card)
            .child(self.meeting_polls(p, m.id, cx))
            .when(!data.past.is_empty(), |d| d.child(self.past_sessions(p, &data.past, cx)))
    }

    /// The polls written ahead for the meeting, as the web page's
    /// polls-editor: each with Edit and Delete, and New poll.
    fn meeting_polls(&self, p: &Palette, meeting: i64, cx: &mut Context<Self>) -> Div {
        let new = tool(p, "mp-poll-new", "plus", "New poll").on_click(cx.listener(move |this, _, _, cx| {
            cx.emit(PortalEvent::Poll(this.account.clone(), meeting, None));
        }));
        let kicker = label(p, "Polls");
        let polls = self.polls.clone().unwrap_or_default();
        let rows = polls.iter().enumerate().map(|(i, poll)| {
            let n = poll["questions"].as_array().map_or(0, Vec::len);
            let mut sub = if n == 1 { "1 question".to_owned() } else { format!("{n} questions") };
            if poll["anonymous"].as_bool() == Some(true) {
                sub.push_str(" · anonymous");
            }
            let title = poll["title"].as_str().unwrap_or("Poll").to_owned();
            let (editing, poll_id) = (poll.clone(), poll["id"].as_i64().unwrap_or(0));
            let ask = Ask {
                title: format!("Delete the poll \"{title}\"?"),
                text: String::new(),
                yes: "Delete",
                then: PortalDo::DeletePoll(meeting, poll_id),
            };
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .py(px(8.))
                .border_t_1()
                .border_color(p.line)
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                        .child(div().text_size(px(12.5)).text_color(p.faint).child(sub)),
                )
                .child(ghost(p, ElementId::Name(SharedString::from(format!("mp-poll-edit-{i}"))), "Edit").on_click(
                    cx.listener(move |this, _, _, cx| {
                        cx.emit(PortalEvent::Poll(this.account.clone(), meeting, Some(editing.clone())));
                    }),
                ))
                .child(
                    ghost(p, ElementId::Name(SharedString::from(format!("mp-poll-delete-{i}"))), "Delete")
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(PortalEvent::Confirm(ask.clone())))),
                )
        });
        let empty = polls.is_empty().then(|| {
            div()
                .text_size(px(13.))
                .text_color(p.faint)
                .child("No polls yet. A poll written here can be launched each time the meeting runs.")
        });
        panel(p)
            .child(panel_head(kicker, "Ready to launch in the meeting", Some(new.into_any_element())))
            .child(div().flex().flex_col().children(rows))
            .children(empty)
    }

    fn meeting_tools(&self, p: &Palette, m: &Meeting, timed: bool, cx: &mut Context<Self>) -> Div {
        let (link, gone, id) = (m.clone(), m.clone(), m.id);
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(
                tool(p, "mp-copy-link", "link", "Copy link")
                    .on_click(cx.listener(move |this, _, _, cx| this.copy_link(&link, cx))),
            )
            .when(timed, |d| {
                d.child(
                    tool(p, "mp-calendar", "calendar", "Add to calendar")
                        .on_click(cx.listener(move |this, _, _, cx| this.add_to_calendar(id, cx))),
                )
            })
            .child(
                crate::ui::tip(crate::ui::icon_button(p, "mp-invite", "copy", 16.), "Copy invitation")
                    .on_click(cx.listener(move |this, _, _, cx| this.copy_invitation(id, cx))),
            )
            .child(
                crate::ui::tip(crate::ui::icon_button(p, "mp-edit", "edit", 16.), "Edit")
                    .on_click(cx.listener(move |this, _, _, cx| this.edit(id, cx))),
            )
            .when(m.kind != "personal", |d| {
                d.child(crate::ui::tip(crate::ui::icon_button(p, "mp-delete", "delete", 16.), "Delete").on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.delete(&gone, cx);
                        this.go(Page::Meetings(crate::portal::Tab::Upcoming), cx);
                    }),
                ))
            })
    }

    fn past_sessions(&self, p: &Palette, past: &[PastSession], cx: &mut Context<Self>) -> Div {
        let rows = past.iter().map(|s| {
            let sub = if s.running {
                "Running now".to_owned()
            } else {
                format!("{} · {} people", minutes(s.seconds), s.people)
            };
            let id = s.id;
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .py(px(8.))
                .border_t_1()
                .border_color(p.line)
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .child(
                            div().font_weight(FontWeight::SEMIBOLD).child(when(&s.started, "%a, %b %-d · %-I:%M %p")),
                        )
                        .child(div().text_size(px(12.5)).text_color(p.faint).child(sub)),
                )
                .when(!s.running, |d| {
                    d.child(
                        ghost(p, ElementId::Name(SharedString::from(format!("mp-report-{id}"))), "Report")
                            .on_click(cx.listener(move |this, _, _, cx| this.go(Page::Report(id), cx))),
                    )
                })
        });
        panel(p).child(label(p, "Past sessions")).child(div().flex().flex_col().children(rows))
    }

    /// The meeting's calendar file (invite.calendar), saved and opened.
    fn add_to_calendar(&mut self, id: i64, cx: &mut Context<Self>) {
        let path = format!("/meetings/{id}/calendar.ics");
        self.save_and_open(path, "meeting.ics".into(), cx);
    }

    /// A session's report: its facts, who attended, its polls' results,
    /// and recordings kept from before encryption.
    pub fn report_page(&self, p: &Palette, id: i64, cx: &mut Context<Self>) -> Div {
        let page = div().max_w(px(860.)).flex().flex_col().gap(px(16.));
        let Some(r) = self.report.as_ref().filter(|r| r.session.id == id) else {
            return page.child(div().text_color(p.faint).child(self.error.clone().unwrap_or("Loading…".into())));
        };
        let s = &r.session;
        let csv = r.csv.clone();
        let name = format!("{} attendance.csv", s.topic);
        let download = tool(p, "rp-csv", "download", "Attendance CSV")
            .on_click(cx.listener(move |this, _, _, cx| this.save_and_open(csv.clone(), name.clone(), cx)));
        let length = if s.running { "Running".into() } else { minutes(s.seconds) };
        let head = panel(p)
            .child(panel_head(
                label(p, when(&s.started, "%a, %b %-d · %-I:%M %p")),
                &s.topic,
                Some(download.into_any_element()),
            ))
            .child(facts(
                p,
                vec![
                    ("Meeting ID", s.pretty.clone()),
                    ("Length", length),
                    ("Most at once", s.people.to_string()),
                    ("Attended", r.people.len().to_string()),
                ],
            ));
        let people = r.people.iter().map(|a| attendee_row(p, a)).collect();
        let attendance = panel(p).child(label(p, "Attendance")).child(table(
            p,
            &["Name", "Account", "Role", "Joined", "Left", "Time"],
            &[0.24, 0.26, 0.14, 0.12, 0.12, 0.12],
            people,
        ));
        let chat = panel(p).child(label(p, "Chat and transcript")).child(
            div().text_size(px(13.)).text_color(p.faint).child(
                "Meetings are end-to-end encrypted, so what was said and written stays with the people who were there. Each of them can save the chat and the transcript from the meeting.",
            ),
        );
        page.child(head)
            .child(attendance)
            .when(!r.polls.is_empty(), |d| d.child(self.poll_results(p, &r.polls)))
            .when(!r.recordings.is_empty(), |d| d.child(self.report_recordings(p, &r.recordings, cx)))
            .child(chat)
    }

    fn report_recordings(&self, p: &Palette, urls: &[String], cx: &mut Context<Self>) -> Div {
        let rows = urls.iter().enumerate().map(|(i, url)| {
            let (url, name) = (url.clone(), url.rsplit('/').next().unwrap_or("recording.webm").to_owned());
            tool(p, ElementId::Name(SharedString::from(format!("rp-rec-{i}"))), "download", &name)
                .on_click(cx.listener(move |this, _, _, cx| this.save_and_open(url.clone(), name.clone(), cx)))
        });
        panel(p).child(label(p, "Recordings")).child(div().flex().flex_wrap().gap(px(6.)).children(rows))
    }

    /// Each poll run in the session: its questions and how many chose each
    /// answer, as bars.
    fn poll_results(&self, p: &Palette, polls: &[serde_json::Value]) -> Div {
        let mut card = panel(p).child(label(p, "Polls"));
        for poll in polls {
            let voters = poll["voters"].as_i64().unwrap_or(0);
            card = card.child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::BOLD)
                            .child(poll["title"].as_str().unwrap_or("Poll").to_owned()),
                    )
                    .child(div().text_size(px(13.)).text_color(p.faint).child(format!("{voters} answered"))),
            );
            let questions = poll["questions"].as_array().cloned().unwrap_or_default();
            for (qi, q) in questions.iter().enumerate() {
                card = card
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(q["text"].as_str().unwrap_or("").to_owned()));
                let counts = poll["results"][qi].as_array().cloned().unwrap_or_default();
                for (oi, option) in q["options"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                    let n = counts.get(oi).and_then(|c| c.as_i64()).unwrap_or(0);
                    card = card.child(bar(p, option.as_str().unwrap_or(""), n, voters));
                }
            }
        }
        card
    }
}

fn bar(p: &Palette, option: &str, n: i64, voters: i64) -> Div {
    let share = if voters > 0 { n as f32 / voters as f32 } else { 0. };
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .text_size(px(13.5))
        .child(div().w(px(180.)).truncate().child(option.to_owned()))
        .child(
            div()
                .flex_1()
                .h(px(8.))
                .rounded_full()
                .bg(p.field)
                .child(div().h_full().w(relative(share)).rounded_full().bg(p.accent)),
        )
        .child(div().w(px(28.)).text_color(p.muted).child(n.to_string()))
}

fn attendee_row(p: &Palette, a: &Attendee) -> Vec<AnyElement> {
    let time = |t: &Option<String>| t.as_deref().map(|t| when(t, "%-I:%M %p")).unwrap_or_default();
    vec![
        strong(p, a.name.clone()),
        plain(if a.account.is_empty() { "Guest".to_owned() } else { a.account.clone() }),
        plain(a.role.clone()),
        plain(time(&a.joined)),
        plain(time(&a.left)),
        plain(minutes(a.seconds)),
    ]
}
