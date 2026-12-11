//! Polls in the meeting, as the web app's (m-polls.js, m-poll-view.js,
//! m-poll-edit.js). Hosts write, launch, end and share them from the Polls
//! panel and watch the answers come in; everyone else gets a launched poll
//! as a dialog to answer, and the results when the host shares them.

use std::collections::{HashMap, HashSet};

use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{AppContext, Context, Div, ElementId, Entity, FontWeight, SharedString, Stateful, Window, div, px};
use serde::Deserialize;
use serde_json::{Value, json};

use super::dialogs::Dialog;
use super::{MeetingView, Panel, Pop};
use crate::palette::Palette;
use crate::ui::{error_line, ghost, icon, icon_button, menu_choice, menu_panel, primary, select_box, text_box};

const MAX_OPTIONS: usize = 10;
const MAX_QUESTIONS: usize = 25;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Poll {
    pub id: i64,
    pub title: String,
    pub anonymous: bool,
    pub questions: Vec<Question>,
    pub status: String,
    pub voters: i64,
    pub results: Option<Vec<Vec<i64>>>,
    pub mine: Option<Vec<Vec<usize>>>,
    pub votes: Option<Vec<Vote>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Question {
    pub text: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub options: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Vote {
    pub name: String,
    pub answers: Vec<Vec<usize>>,
}

/// What the poll dialog shows.
#[derive(Clone, Copy, PartialEq)]
pub enum PollShows {
    Answer,
    Thanks,
    Results,
}

/// A question being written: its text, one answer or several, its answers.
pub struct QuestionEdit {
    text: Entity<InputState>,
    multi: bool,
    options: Vec<Entity<InputState>>,
}

/// A poll being written, in place of the list.
pub struct PollEdit {
    id: Option<i64>,
    title: Entity<InputState>,
    anonymous: bool,
    questions: Vec<QuestionEdit>,
    error: Option<String>,
}

#[derive(Default)]
pub struct PollsUi {
    pub list: Vec<Poll>,
    answered: HashSet<i64>,
    /// The poll in the dialog, what it shows, and the answers ticked.
    shown: Option<i64>,
    shows: Option<PollShows>,
    picks: HashMap<usize, Vec<usize>>,
    error: Option<String>,
    edit: Option<PollEdit>,
    /// The polls whose answers by person are open.
    voters_open: HashSet<i64>,
}

fn status_words(status: &str) -> &'static str {
    match status {
        "draft" => "Not launched",
        "open" => "In progress",
        "closed" => "Ended",
        _ => "Results shared",
    }
}

fn percent(count: i64, voters: i64) -> i64 {
    if voters > 0 { (count as f64 * 100. / voters as f64).round() as i64 } else { 0 }
}

impl MeetingView {
    fn polls_off(&self) -> bool {
        self.meta.state.get("polls").and_then(Value::as_bool) == Some(false) && !self.is_host()
    }

    fn poll(&self, id: i64) -> Option<&Poll> {
        self.polls.list.iter().find(|p| p.id == id)
    }

    fn put_poll(&mut self, poll: Poll) {
        match self.polls.list.iter_mut().find(|p| p.id == poll.id) {
            Some(old) => *old = poll,
            None => {
                self.polls.list.push(poll);
                self.polls.list.sort_by_key(|p| p.id);
            }
        }
    }

    fn poll_path(&self, rest: &str) -> String {
        format!("/api/m/{}/polls{rest}", self.target.code)
    }

    /// The meeting's polls, as I may see them; an open one I haven't
    /// answered opens to answer.
    pub fn load_polls(&mut self, cx: &mut Context<Self>) {
        if self.polls_off() {
            self.polls.list.clear();
            return;
        }
        let (server, path) = (self.target.server.clone(), self.poll_path(""));
        cx.spawn(async move |this, cx| {
            let found = room_core::rt::io(async move { server.get_value(&path).await }).await;
            let _ = this.update(cx, |this, cx| {
                let Ok(answer) = found else { return };
                let list: Vec<Poll> = serde_json::from_value(answer["polls"].clone()).unwrap_or_default();
                if !this.is_host() {
                    for p in &list {
                        if p.mine.is_some() {
                            this.polls.answered.insert(p.id);
                        }
                    }
                    if let Some(open) = list.iter().find(|p| p.status == "open" && p.mine.is_none()) {
                        this.answer_poll(open.id, cx);
                    }
                }
                this.polls.list = list;
                cx.notify();
            });
        })
        .detach();
    }

    /// A host's step: launch, end, share, unshare or delete.
    fn poll_step(&mut self, id: i64, step: &'static str, cx: &mut Context<Self>) {
        let (server, path) = (self.target.server.clone(), self.poll_path(&format!("/{id}/{step}")));
        cx.spawn(async move |this, cx| {
            let done = room_core::rt::io(async move { server.post_value(&path, &json!({})).await }).await;
            let _ = this.update(cx, |this, cx| match done {
                Ok(answer) => {
                    if step == "delete" {
                        this.polls.list.retain(|p| p.id != id);
                    } else if let Ok(poll) = serde_json::from_value::<Poll>(answer["poll"].clone()) {
                        this.put_poll(poll);
                    }
                    cx.notify();
                }
                Err(err) => this.say(err.to_string(), cx),
            });
        })
        .detach();
    }

    /// A poll changed, as the server tells it: hosts take the copy with
    /// the answers; anyone else answers one launched, and sees results
    /// shared.
    pub fn poll_news(&mut self, data: Value, host_copy: bool, cx: &mut Context<Self>) {
        if self.is_host() != host_copy {
            return;
        }
        let Ok(mut poll) = serde_json::from_value::<Poll>(data) else { return };
        if host_copy {
            self.put_poll(poll);
            return cx.notify();
        }
        let before = self.poll(poll.id).map(|p| (p.status.clone(), p.mine.clone()));
        poll.mine = before.as_ref().and_then(|b| b.1.clone());
        let launched = poll.status == "open" && before.as_ref().is_none_or(|b| b.0 != "open");
        let (id, status) = (poll.id, poll.status.clone());
        if launched {
            poll.mine = None;
            self.polls.answered.remove(&id);
        }
        self.put_poll(poll);
        if self.polls_off() {
            return;
        }
        match status.as_str() {
            _ if launched => self.answer_poll(id, cx),
            "shared" => self.show_poll(id, PollShows::Results, cx),
            "closed" => self.poll_ended(id, cx),
            _ => cx.notify(),
        }
    }

    fn poll_ended(&mut self, id: i64, cx: &mut Context<Self>) {
        if self.dialog != Some(Dialog::Poll) || self.polls.shown != Some(id) {
            return;
        }
        self.close_dialog(cx);
        if !self.polls.answered.contains(&id) {
            self.say("The poll has ended.", cx);
        }
    }

    fn show_poll(&mut self, id: i64, shows: PollShows, cx: &mut Context<Self>) {
        self.polls.shown = Some(id);
        self.polls.shows = Some(shows);
        self.polls.error = None;
        if self.dialog != Some(Dialog::Poll) {
            self.open_dialog(Dialog::Poll, cx);
        }
        cx.notify();
    }

    fn answer_poll(&mut self, id: i64, cx: &mut Context<Self>) {
        let mine = self.poll(id).and_then(|p| p.mine.clone()).unwrap_or_default();
        self.polls.picks = mine.into_iter().enumerate().collect();
        self.show_poll(id, PollShows::Answer, cx);
    }

    fn pick_answer(&mut self, q: usize, option: usize, multi: bool, cx: &mut Context<Self>) {
        let chosen = self.polls.picks.entry(q).or_default();
        if !multi {
            *chosen = vec![option];
        } else if let Some(at) = chosen.iter().position(|o| *o == option) {
            chosen.remove(at);
        } else {
            chosen.push(option);
        }
        cx.notify();
    }

    fn submit_poll(&mut self, cx: &mut Context<Self>) {
        let Some(poll) = self.polls.shown.and_then(|id| self.poll(id)).cloned() else { return };
        let answers: Vec<Vec<usize>> =
            (0..poll.questions.len()).map(|q| self.polls.picks.get(&q).cloned().unwrap_or_default()).collect();
        if answers.iter().any(|a| a.is_empty()) {
            self.polls.error = Some("Answer every question.".into());
            return cx.notify();
        }
        let (server, path) = (self.target.server.clone(), self.poll_path(&format!("/{}/vote", poll.id)));
        let sent = answers.clone();
        cx.spawn(async move |this, cx| {
            let done =
                room_core::rt::io(async move { server.post_value(&path, &json!({"answers": sent})).await }).await;
            let _ = this.update(cx, |this, cx| match done {
                Ok(_) => {
                    this.polls.answered.insert(poll.id);
                    if let Some(p) = this.polls.list.iter_mut().find(|p| p.id == poll.id) {
                        p.mine = Some(answers);
                    }
                    this.show_poll(poll.id, PollShows::Thanks, cx);
                }
                Err(err) => this.say(err.to_string(), cx),
            });
        })
        .detach();
    }

    // ———— drawing a poll ————

    /// For each question, each answer with its count and share.
    fn poll_results(&self, p: &Palette, poll: &Poll) -> Div {
        let counts = poll.results.clone().unwrap_or_default();
        let who = if poll.voters == 1 { "person has" } else { "people have" };
        let mut box_ = div().flex().flex_col().gap(px(4.)).child(hint(p, format!("{} {who} answered", poll.voters)));
        for (qi, q) in poll.questions.iter().enumerate() {
            box_ = box_.child(div().pt(px(6.)).text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(format!(
                "{}. {}",
                qi + 1,
                q.text
            )));
            for (oi, option) in q.options.iter().enumerate() {
                let n = counts.get(qi).and_then(|c| c.get(oi)).copied().unwrap_or(0);
                let share = percent(n, poll.voters);
                box_ = box_.child(
                    div()
                        .my(px(6.))
                        .text_size(px(13.))
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .child(option.clone())
                                .child(div().text_color(p.muted).child(format!("{share}% ({n})"))),
                        )
                        .child(div().mt(px(3.)).h(px(8.)).rounded(px(4.)).bg(p.field).child(
                            div().h_full().rounded(px(4.)).bg(p.accent).w(gpui_kit::relative(share as f32 / 100.)),
                        )),
                );
            }
        }
        box_
    }

    /// Who answered what, for a poll that isn't anonymous.
    fn poll_voters(&self, p: &Palette, poll: &Poll, cx: &mut Context<Self>) -> Div {
        let id = poll.id;
        let open = self.polls.voters_open.contains(&id);
        let head = div()
            .id(("voters", id as usize))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(13.))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.polls.voters_open.remove(&id) {
                    this.polls.voters_open.insert(id);
                }
                cx.notify();
            }))
            .child(icon(if open { "chevron-down" } else { "chevron-right" }, 14., p.muted))
            .child("Answers by person");
        let votes = poll.votes.clone().unwrap_or_default();
        let rows = votes.iter().map(|v| {
            let picked: Vec<String> = v
                .answers
                .iter()
                .enumerate()
                .map(|(qi, chosen)| {
                    let q = poll.questions.get(qi);
                    chosen
                        .iter()
                        .map(|i| q.and_then(|q| q.options.get(*i)).cloned().unwrap_or("?".into()))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .collect();
            div().text_size(px(12.5)).text_color(p.muted).child(format!("{}: {}", v.name, picked.join(" / ")))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(head)
            .when(open, |d| d.children(rows).when(votes.is_empty(), |d| d.child(hint(p, "No answers yet.".into()))))
    }

    fn poll_buttons(&self, p: &Palette, poll: &Poll, cx: &mut Context<Self>) -> Div {
        let id = poll.id;
        let mut row = div().flex().flex_wrap().gap(px(6.)).pt(px(4.));
        let step = |text: &'static str, which: &'static str, kind: u8| {
            small_button(p, ElementId::Name(SharedString::from(format!("poll-{which}-{id}"))), text, kind)
                .on_click(cx.listener(move |this, _, _, cx| this.poll_step(id, which, cx)))
        };
        match poll.status.as_str() {
            "open" => row = row.child(step("End poll", "end", 2)),
            "draft" => row = row.child(step("Launch", "launch", 1)),
            _ => row = row.child(step("Relaunch", "launch", 1)),
        }
        if poll.status == "closed" {
            row = row.child(step("Share results", "share", 0));
        }
        if poll.status == "shared" {
            row = row.child(step("Stop sharing", "unshare", 0));
        }
        if poll.status != "open" {
            row = row
                .child(
                    small_button(p, ("poll-edit", id as usize), "Edit", 0)
                        .on_click(cx.listener(move |this, _, window, cx| this.edit_poll(Some(id), window, cx))),
                )
                .child(step("Delete", "delete", 0));
        }
        row
    }

    fn poll_card(&self, p: &Palette, poll: &Poll, cx: &mut Context<Self>) -> Div {
        let n = poll.questions.len();
        let about = format!(
            "{n} {}{}",
            if n == 1 { "question" } else { "questions" },
            if poll.anonymous { ", anonymous" } else { "" }
        );
        let open = poll.status == "open";
        let chip = div()
            .px(px(7.))
            .py(px(1.))
            .rounded_full()
            .text_size(px(10.5))
            .font_weight(FontWeight::BOLD)
            .when(open, |d| d.bg(p.accent).text_color(p.accent_ink))
            .when(!open, |d| d.bg(p.field).text_color(p.muted).border_1().border_color(p.line))
            .child(status_words(&poll.status).to_uppercase());
        let mut card = div()
            .p(px(12.))
            .mb(px(8.))
            .rounded(px(10.))
            .bg(p.surface)
            .border_1()
            .border_color(p.line)
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(div().text_size(px(14.)).font_weight(FontWeight::BOLD).child(poll.title.clone()))
                    .child(chip),
            )
            .child(hint(p, about));
        if self.is_host() {
            if poll.status != "draft" {
                card = card.child(self.poll_results(p, poll));
                if !poll.anonymous {
                    card = card.child(self.poll_voters(p, poll, cx));
                }
            }
            return card.child(self.poll_buttons(p, poll, cx));
        }
        if poll.status == "shared" && poll.results.is_some() {
            return card.child(self.poll_results(p, poll));
        }
        let id = poll.id;
        let words = if self.polls.answered.contains(&id) { "Change my answers" } else { "Answer" };
        card.when(open, |d| {
            d.child(
                div().pt(px(4.)).flex().child(
                    small_button(p, ("poll-answer", id as usize), words, 1)
                        .on_click(cx.listener(move |this, _, _, cx| this.answer_poll(id, cx))),
                ),
            )
        })
    }

    pub fn polls_body(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let _ = window;
        if self.polls.edit.is_some() {
            return self.poll_editor(p, cx);
        }
        let body = if self.polls_off() {
            empty(p, "The host has turned polls off.")
        } else {
            let host = self.is_host();
            let list: Vec<Poll> = self
                .polls
                .list
                .iter()
                .filter(|x| host || x.status == "open" || x.status == "shared")
                .cloned()
                .collect();
            if list.is_empty() {
                empty(
                    p,
                    if host {
                        "No polls yet. Write one, then launch it when you're ready."
                    } else {
                        "No polls right now."
                    },
                )
            } else {
                div().children(list.iter().map(|x| self.poll_card(p, x, cx)).collect::<Vec<_>>())
            }
        };
        let foot = self.is_host().then(|| {
            div().p(px(10.)).flex().child(
                small_button(p, "poll-new", "New poll", 1)
                    .flex_1()
                    .on_click(cx.listener(|this, _, window, cx| this.edit_poll(None, window, cx))),
            )
        });
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(div().id("polls-list").flex_1().min_h_0().overflow_y_scroll().p(px(8.)).child(body))
            .children(foot)
    }

    // ———— the dialog ————

    pub fn poll_title(&self) -> String {
        let poll = self.polls.shown.and_then(|id| self.poll(id));
        let title = poll.map(|p| p.title.clone()).unwrap_or_else(|| "Poll".into());
        if self.polls.shows == Some(PollShows::Results) { format!("{title}: results") } else { title }
    }

    pub fn poll_dialog(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(poll) = self.polls.shown.and_then(|id| self.poll(id)).cloned() else { return div() };
        let close =
            || primary(p, "poll-close", "Close", false).on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx)));
        match self.polls.shows {
            Some(PollShows::Thanks) => div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    div().text_size(px(19.)).font_weight(FontWeight::EXTRA_BOLD).child("Thanks, your answers are in."),
                )
                .child(hint(p, "If the host shares the results, they will show here.".into()))
                .child(div().flex().child(close())),
            Some(PollShows::Results) => div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(self.poll_results(p, &poll))
                .child(div().flex().child(close())),
            _ => self.poll_form(p, &poll, cx),
        }
    }

    fn poll_form(&self, p: &Palette, poll: &Poll, cx: &mut Context<Self>) -> Div {
        let mut form = div().flex().flex_col().gap(px(12.));
        if poll.anonymous {
            form = form.child(hint(p, "Your answers are anonymous.".into()));
        }
        for (qi, q) in poll.questions.iter().enumerate() {
            let multi = q.kind == "multi";
            let chosen = self.polls.picks.get(&qi).cloned().unwrap_or_default();
            let mut block = div().flex().flex_col().gap(px(6.)).child(
                div().text_size(px(14.5)).font_weight(FontWeight::SEMIBOLD).child(format!("{}. {}", qi + 1, q.text)),
            );
            if multi {
                block = block.child(hint(p, "Choose all that apply.".into()));
            }
            for (oi, option) in q.options.iter().enumerate() {
                let on = chosen.contains(&oi);
                let mark = if multi {
                    div()
                        .size(px(15.))
                        .rounded(px(3.))
                        .border_1()
                        .border_color(if on { p.accent } else { p.muted })
                        .when(on, |d| d.bg(p.accent))
                } else {
                    div()
                        .size(px(15.))
                        .rounded_full()
                        .border_1()
                        .border_color(if on { p.accent } else { p.muted })
                        .when(on, |d| d.border_4())
                };
                block = block.child(
                    div()
                        .id(ElementId::Name(SharedString::from(format!("opt-{qi}-{oi}"))))
                        .flex()
                        .items_center()
                        .gap(px(9.))
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(10.))
                        .bg(p.field)
                        .border_1()
                        .border_color(p.line)
                        .text_size(px(14.))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| this.pick_answer(qi, oi, multi, cx)))
                        .child(mark)
                        .child(option.clone()),
                );
            }
            form = form.child(block);
        }
        form.children(self.polls.error.clone().map(|e| error_line(p, e))).child(
            primary(p, "poll-submit", "Submit", false)
                .w_full()
                .on_click(cx.listener(|this, _, _, cx| this.submit_poll(cx))),
        )
    }

    // ———— writing a poll ————

    fn new_box(window: &mut Window, cx: &mut Context<Self>, value: &str, placeholder: &str) -> Entity<InputState> {
        let placeholder = placeholder.to_owned();
        cx.new(|cx| InputState::new(window, cx).default_value(value.to_owned()).placeholder(placeholder))
    }

    fn question_edit(window: &mut Window, cx: &mut Context<Self>, q: Option<&Question>) -> QuestionEdit {
        let options: Vec<String> = q.map(|q| q.options.clone()).unwrap_or_else(|| vec![String::new(), String::new()]);
        QuestionEdit {
            text: Self::new_box(window, cx, q.map(|q| q.text.as_str()).unwrap_or(""), "Question"),
            multi: q.is_some_and(|q| q.kind == "multi"),
            options: options.iter().map(|o| Self::new_box(window, cx, o, "Answer")).collect(),
        }
    }

    pub fn edit_poll(&mut self, id: Option<i64>, window: &mut Window, cx: &mut Context<Self>) {
        let poll = id.and_then(|id| self.poll(id)).cloned();
        let questions = match &poll {
            Some(p) => p.questions.iter().map(|q| Self::question_edit(window, cx, Some(q))).collect(),
            None => vec![Self::question_edit(window, cx, None)],
        };
        let title = Self::new_box(window, cx, poll.as_ref().map(|p| p.title.as_str()).unwrap_or(""), "Poll title");
        title.update(cx, |i, cx| i.focus(window, cx));
        self.polls.edit =
            Some(PollEdit { id, title, anonymous: poll.is_some_and(|p| p.anonymous), questions, error: None });
        cx.notify();
    }

    fn save_poll(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = &self.polls.edit else { return };
        let read = |i: &Entity<InputState>| i.read(cx).value().trim().to_owned();
        let questions: Vec<Value> = edit
            .questions
            .iter()
            .map(|q| {
                let options: Vec<String> = q.options.iter().map(read).filter(|o| !o.is_empty()).collect();
                json!({"text": read(&q.text), "type": if q.multi { "multi" } else { "single" }, "options": options})
            })
            .collect();
        let mut body = json!({"title": read(&edit.title), "anonymous": edit.anonymous, "questions": questions});
        if let Some(id) = edit.id {
            body["id"] = json!(id);
        }
        let (server, path) = (self.target.server.clone(), self.poll_path(""));
        cx.spawn(async move |this, cx| {
            let saved = room_core::rt::io(async move { server.post_value(&path, &body).await }).await;
            let _ = this.update(cx, |this, cx| {
                match saved {
                    Ok(answer) => {
                        if let Ok(poll) = serde_json::from_value::<Poll>(answer["poll"].clone()) {
                            this.put_poll(poll);
                        }
                        this.polls.edit = None;
                    }
                    Err(err) => {
                        if let Some(edit) = &mut this.polls.edit {
                            edit.error = Some(err.to_string());
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Which kind a question is: the menu under its box.
    pub fn poll_kind_menu(&self, p: &Palette, qi: usize, cx: &mut Context<Self>) -> Div {
        let multi = self.polls.edit.as_ref().and_then(|e| e.questions.get(qi)).is_some_and(|q| q.multi);
        let choice = |id: &'static str, words: &'static str, value: bool| {
            menu_choice(p, id, words, multi == value).on_click(cx.listener(move |this, _, _, cx| {
                if let Some(q) = this.polls.edit.as_mut().and_then(|e| e.questions.get_mut(qi)) {
                    q.multi = value;
                }
                this.close_pop(cx);
            }))
        };
        menu_panel(p, 220.).child(choice("kind-single", "One answer", false)).child(choice(
            "kind-multi",
            "Several answers",
            true,
        ))
    }

    fn question_block(&self, p: &Palette, qi: usize, q: &QuestionEdit, cx: &mut Context<Self>) -> Div {
        let key = format!("poll-kind-{qi}");
        let words = if q.multi { "Several answers" } else { "One answer" };
        let options = q.options.iter().enumerate().map(|(oi, o)| {
            div().flex().items_center().gap(px(6.)).child(div().flex_1().child(text_box(p, o))).child(
                icon_button(p, ElementId::Name(SharedString::from(format!("drop-opt-{qi}-{oi}"))), "close", 15.)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(q) = this.polls.edit.as_mut().and_then(|e| e.questions.get_mut(qi))
                            && q.options.len() > 2
                        {
                            q.options.remove(oi);
                        }
                        cx.notify();
                    })),
            )
        });
        div()
            .p(px(10.))
            .mb(px(8.))
            .rounded(px(10.))
            .border_1()
            .border_color(p.line)
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(div().flex().items_center().gap(px(6.)).child(div().flex_1().child(text_box(p, &q.text))).child(
                icon_button(p, ElementId::Name(SharedString::from(format!("drop-q-{qi}"))), "delete", 15.).on_click(
                    cx.listener(move |this, _, _, cx| {
                        if let Some(e) = this.polls.edit.as_mut()
                            && e.questions.len() > 1
                        {
                            e.questions.remove(qi);
                        }
                        cx.notify();
                    }),
                ),
            ))
            .child(select_box(p, &key, words, false).h(px(34.)).text_size(px(13.)).on_click(cx.listener(
                move |this, _, window, cx| this.open_pop(Pop::PollKind(qi), &format!("poll-kind-{qi}"), window, cx),
            )))
            .children(options)
            .child(
                div().flex().child(
                    small_button(p, ElementId::Name(SharedString::from(format!("add-opt-{qi}"))), "Add answer", 0)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let fresh = Self::new_box(window, cx, "", "Answer");
                            if let Some(q) = this.polls.edit.as_mut().and_then(|e| e.questions.get_mut(qi))
                                && q.options.len() < MAX_OPTIONS
                            {
                                q.options.push(fresh);
                            }
                            cx.notify();
                        })),
                ),
            )
    }

    fn poll_editor(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(edit) = &self.polls.edit else { return div() };
        let anon = edit.anonymous;
        let blocks: Vec<Div> =
            edit.questions.iter().enumerate().map(|(qi, q)| self.question_block(p, qi, q, cx)).collect();
        let form = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(text_box(p, &edit.title))
            .child(crate::ui::checkbox(p, "poll-anon", "Anonymous answers", anon).on_click(cx.listener(
                move |this, _, _, cx| {
                    if let Some(e) = this.polls.edit.as_mut() {
                        e.anonymous = !anon;
                    }
                    cx.notify();
                },
            )))
            .children(blocks)
            .child(div().flex().child(small_button(p, "add-q", "Add question", 0).on_click(cx.listener(
                |this, _, window, cx| {
                    let fresh = Self::question_edit(window, cx, None);
                    if let Some(e) = this.polls.edit.as_mut()
                        && e.questions.len() < MAX_QUESTIONS
                    {
                        e.questions.push(fresh);
                    }
                    cx.notify();
                },
            ))))
            .children(edit.error.clone().map(|e| error_line(p, e)))
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .child(
                        small_button(p, "poll-save", "Save", 1)
                            .on_click(cx.listener(|this, _, _, cx| this.save_poll(cx))),
                    )
                    .child(small_button(p, "poll-cancel", "Cancel", 0).on_click(cx.listener(|this, _, _, cx| {
                        this.polls.edit = None;
                        cx.notify();
                    }))),
            );
        div().flex_1().min_h_0().child(div().id("poll-edit").size_full().overflow_y_scroll().p(px(8.)).child(form))
    }

    /// Polls, in More, unless the host turned them off.
    pub fn polls_allowed(&self) -> bool {
        self.meta.state.get("polls").and_then(Value::as_bool) != Some(false)
    }

    pub fn open_polls(&mut self, cx: &mut Context<Self>) {
        self.toggle_panel(Panel::Polls, cx);
    }
}

fn hint(p: &Palette, text: String) -> Div {
    div().text_size(px(13.)).text_color(p.faint).child(text)
}

fn empty(p: &Palette, text: &str) -> Div {
    div().py(px(18.)).px(px(8.)).text_center().text_color(p.faint).text_size(px(13.)).child(text.to_owned())
}

/// A small button as the web's .btn--xs: 1 yellow, 2 red, else outlined.
pub fn small_button(p: &Palette, id: impl Into<ElementId>, text: impl Into<SharedString>, kind: u8) -> Stateful<Div> {
    let b = match kind {
        1 => primary(p, id, text, false),
        2 => crate::ui::danger(p, id, text),
        _ => ghost(p, id, text),
    };
    b.h(px(28.)).px(px(10.)).text_size(px(12.5)).rounded(px(8.))
}

#[cfg(test)]
mod tests {
    use super::{Poll, percent};

    #[test]
    fn a_poll_reads_as_the_server_writes_it() {
        let poll: Poll = serde_json::from_value(serde_json::json!({
            "id": 3, "title": "Lunch", "anonymous": false, "status": "open", "voters": 2,
            "questions": [{"text": "Where?", "type": "single", "options": ["A", "B"]}],
            "results": [[1, 1]], "mine": [[0]], "votes": [{"name": "Ann", "answers": [[0]]}]
        }))
        .unwrap();
        assert_eq!(poll.questions[0].options, ["A", "B"]);
        assert_eq!(poll.mine, Some(vec![vec![0]]));
        assert_eq!(percent(1, 3), 33);
        assert_eq!(percent(0, 0), 0);
    }
}
