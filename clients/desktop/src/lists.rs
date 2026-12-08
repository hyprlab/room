//! The Meetings page (Upcoming, Always available, Previous, Personal room)
//! and Recordings, as the web app lists them (meetings.html, recordings.html).

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, SharedString, div, px};
use room_core::models::{PastSession, Recording, local};
use room_core::rt::io;

use crate::palette::Palette;
use crate::portal::{Page, Portal, Tab};
use crate::ui::{card, ghost};

const TABS: [(Tab, &str); 4] = [
    (Tab::Upcoming, "Upcoming"),
    (Tab::Anytime, "Always available"),
    (Tab::Previous, "Previous"),
    (Tab::Personal, "Personal room"),
];

fn minutes(seconds: i64) -> String {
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

    fn session_row(&self, p: &Palette, s: &PastSession) -> Div {
        let when = local(&s.started).map(|t| t.format("%a, %b %-d · %-I:%M %p").to_string()).unwrap_or_default();
        let people = if s.people == 1 { "1 person".to_owned() } else { format!("{} people", s.people) };
        card(p)
            .px(px(16.))
            .py(px(12.))
            .flex()
            .flex_col()
            .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(s.topic.clone()))
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(p.faint)
                    .child(format!("{when} · {} · {people}", minutes(s.seconds))),
            )
    }

    pub fn meetings_page(&self, p: &Palette, tab: Tab, cx: &mut Context<Self>) -> Div {
        let mut page = div().max_w(px(860.)).flex().flex_col().gap(px(10.)).child(self.tabs(p, tab, cx));
        let Some((shown, list)) = self.list.as_ref().filter(|(t, _)| *t == tab) else {
            return page.child(div().text_color(p.faint).child(self.error.clone().unwrap_or("Loading…".into())));
        };
        let _ = shown;
        if tab == Tab::Previous {
            if list.sessions.is_empty() {
                return page.child(self.empty(p, "No meetings yet", "Meetings that have ended are listed here."));
            }
            for s in &list.sessions {
                page = page.child(self.session_row(p, s));
            }
            return page;
        }
        if list.meetings.is_empty() {
            let (title, text) = match tab {
                Tab::Anytime => ("Nothing always available", "Schedule one with no set time: it keeps one link."),
                _ => ("No meetings scheduled", "Schedule one, or start a meeting now and share its link."),
            };
            return page.child(self.empty(p, title, text));
        }
        for m in list.meetings.clone() {
            page = page.child(self.meeting_row(p, "list", &m, tab != Tab::Personal, cx));
        }
        page
    }

    fn recording_row(&self, p: &Palette, r: &Recording, cx: &mut Context<Self>) -> Div {
        let when = local(&r.created).map(|t| t.format("%a, %b %-d · %-I:%M %p").to_string()).unwrap_or_default();
        let size = format!("{:.1} MB", r.size as f64 / 1_000_000.);
        let rec = r.clone();
        card(p)
            .px(px(16.))
            .py(px(12.))
            .flex()
            .items_center()
            .gap(px(16.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().truncate().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(r.topic.clone()))
                    .child(div().text_size(px(12.5)).text_color(p.faint).child(format!(
                        "{when} · {} · {size} · by {}",
                        minutes(r.seconds),
                        r.by
                    ))),
            )
            .when(r.status == "done", |d| {
                d.child(
                    ghost(p, ElementId::Name(SharedString::from(format!("rec-{}", r.token))), "Download")
                        .on_click(cx.listener(move |this, _, _, cx| this.download(&rec, cx))),
                )
            })
    }

    /// Saves a recording to Downloads (it needs the account's sign-in, which
    /// a browser opened on its link wouldn't have), then shows it.
    fn download(&mut self, rec: &Recording, cx: &mut Context<Self>) {
        let (server, url) = (self.account.server.clone(), rec.url.clone());
        let name = format!(
            "{} {}.{}",
            rec.topic,
            rec.created.get(..10).unwrap_or(""),
            rec.url.rsplit('.').next().unwrap_or("webm")
        );
        let name: String = name.chars().map(|c| if c == '/' || c == '\\' { '-' } else { c }).collect();
        self.say("Downloading…", cx);
        cx.spawn(async move |this, cx| {
            let saved = io(async move {
                let bytes = server.download(&url).await?;
                let dir = directories::UserDirs::new()
                    .and_then(|d| d.download_dir().map(|p| p.to_path_buf()))
                    .unwrap_or_else(std::env::temp_dir);
                let path = dir.join(name);
                std::fs::write(&path, bytes).map_err(|e| room_core::api::ApiError::Refused(e.to_string(), 0))?;
                Ok::<_, room_core::api::ApiError>(path)
            })
            .await;
            let _ = this.update(cx, |this, cx| match saved {
                Ok(path) => {
                    this.say(format!("Saved to {}", path.display()), cx);
                    cx.open_url(&format!("file://{}", path.display()));
                }
                Err(err) => this.say(err.to_string(), cx),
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
                for r in list.clone() {
                    page = page.child(self.recording_row(p, &r, cx));
                }
                page
            }
        }
    }
}
