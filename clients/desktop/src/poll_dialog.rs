//! Write or change one of a meeting's polls before the meeting, on its
//! page, as the web app's dialog (poll_form.html, polls-editor.js): a
//! title, anonymous or not, and questions, each with one answer or several
//! and its answers one per line. Launching happens in the meeting.

use gpui_kit::component::input::{InputState, Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::{
    AppContext, Bounds, Context, Div, ElementId, Entity, EventEmitter, Pixels, SharedString, Window, div, px,
};
use room_core::rt::io;
use serde_json::{Value, json};

use crate::palette::{Palette, palette};
use crate::popover::{Chosen, bounds_of, choice_list};
use crate::store::Account;
use crate::ui::{check, error_line, field, icon_button, primary, select_box, text_box, tip};

pub enum PollEvent {
    Saved,
    Close,
}

struct QuestionBox {
    text: Entity<InputState>,
    multi: bool,
    options: Entity<TextareaState>,
}

pub struct PollDialog {
    account: Account,
    meeting: i64,
    id: Option<i64>,
    title: Option<Entity<InputState>>,
    anonymous: bool,
    questions: Vec<QuestionBox>,
    /// The poll as it came, until the boxes take it.
    pending: Option<Value>,
    /// The question whose answer type is being chosen.
    open: Option<usize>,
    open_at: Option<Bounds<Pixels>>,
    viewport: Bounds<Pixels>,
    error: Option<String>,
}

impl EventEmitter<PollEvent> for PollDialog {}

impl PollDialog {
    pub fn new(account: Account, meeting: i64, poll: Option<Value>, _: &mut Context<Self>) -> Self {
        let id = poll.as_ref().and_then(|p| p["id"].as_i64());
        let anonymous = poll.as_ref().and_then(|p| p["anonymous"].as_bool()).unwrap_or(false);
        Self {
            account,
            meeting,
            id,
            title: None,
            anonymous,
            questions: Vec::new(),
            pending: Some(poll.unwrap_or(json!({"title": "", "questions": [{}]}))),
            open: None,
            open_at: None,
            viewport: Bounds::default(),
            error: None,
        }
    }

    fn add_question(&mut self, q: &Value, window: &mut Window, cx: &mut Context<Self>) {
        let text = q["text"].as_str().unwrap_or("").to_owned();
        let answers: Vec<&str> =
            q["options"].as_array().map(|o| o.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        let answers = answers.join("\n");
        self.questions.push(QuestionBox {
            text: cx.new(|cx| InputState::new(window, cx).placeholder("Question").default_value(text)),
            multi: q["type"].as_str() == Some("multi"),
            options: cx.new(|cx| {
                let mut state =
                    TextareaState::new(window, cx).auto_grow(3, 10).placeholder("One answer per line, 2 to 10");
                state.set_value(answers, window, cx);
                state
            }),
        });
    }

    fn boxes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(poll) = self.pending.take() else { return };
        let title = poll["title"].as_str().unwrap_or("").to_owned();
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("Poll").default_value(title));
        // The first box takes the typing, as the browser's dialog gives it.
        title.update(cx, |i, cx| i.focus(window, cx));
        self.title = Some(title);
        for q in poll["questions"].as_array().cloned().unwrap_or_default() {
            self.add_question(&q, window, cx);
        }
    }

    fn collect(&self, cx: &Context<Self>) -> Value {
        let questions: Vec<Value> = self
            .questions
            .iter()
            .map(|q| {
                let options: Vec<String> = q.options.read(cx).value().lines().map(str::to_owned).collect();
                json!({
                    "text": q.text.read(cx).value().to_string(),
                    "type": if q.multi { "multi" } else { "single" },
                    "options": options,
                })
            })
            .collect();
        let title = self.title.as_ref().map(|t| t.read(cx).value().to_string()).unwrap_or_default();
        json!({"id": self.id, "title": title, "anonymous": self.anonymous, "questions": questions})
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let (server, path, body) =
            (self.account.server.clone(), format!("/meetings/{}/polls", self.meeting), self.collect(cx));
        cx.spawn(async move |this, cx| {
            let saved = io(async move { server.post_value(&path, &body).await }).await;
            let _ = this.update(cx, |this, cx| {
                match saved {
                    Ok(_) => cx.emit(PollEvent::Saved),
                    Err(err) => this.error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn kind_box(&self, p: &Palette, i: usize, cx: &mut Context<Self>) -> Div {
        let key = format!("pf-type-{i}");
        let words = if self.questions[i].multi { "Several answers" } else { "One answer" };
        let boxed = select_box(p, &key, words, self.open == Some(i)).h(px(40.)).on_click(cx.listener(
            move |this, _, window, cx| {
                this.open = if this.open == Some(i) { None } else { Some(i) };
                this.open_at = Some(bounds_of(&key, window, cx));
                cx.notify();
            },
        ));
        let list = (self.open == Some(i)).then_some(self.open_at).flatten().map(|at| {
            let rows = [(false, "One answer"), (true, "Several answers")]
                .into_iter()
                .map(|(multi, words)| {
                    let then: Chosen = Box::new(cx.listener(move |this, _, _, cx| {
                        this.open = None;
                        if let Some(q) = this.questions.get_mut(i) {
                            q.multi = multi;
                        }
                        cx.notify();
                    }));
                    (words.to_owned(), self.questions[i].multi == multi, then)
                })
                .collect();
            let weak = cx.entity().downgrade();
            let close = move |_: &mut Window, cx: &mut gpui_kit::App| {
                let _ = weak.update(cx, |this, cx| {
                    this.open = None;
                    cx.notify();
                });
            };
            choice_list(p, &format!("pf-type-{i}"), at, self.viewport, rows, close)
        });
        div().w(px(170.)).flex_none().child(boxed).children(list)
    }

    fn question(&self, p: &Palette, i: usize, cx: &mut Context<Self>) -> Div {
        let q = &self.questions[i];
        let remove = tip(
            icon_button(p, ElementId::Name(SharedString::from(format!("pf-remove-{i}"))), "delete", 16.),
            "Remove question",
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            if i < this.questions.len() {
                this.questions.remove(i);
            }
            cx.notify();
        }));
        let answers = Textarea::new(&q.options).bg(p.field).rounded(px(10.)).px(px(14.)).py(px(8.)).text_size(px(14.5));
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(p.line)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().child(text_box(p, &q.text).h(px(40.))))
                    .child(self.kind_box(p, i, cx))
                    .child(remove),
            )
            .child(answers)
    }
}

impl Render for PollDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.boxes(window, cx);
        self.viewport = crate::chrome::content_bounds(window);
        let p = palette(cx);
        let weak = cx.entity().downgrade();
        let close = move |_: &mut Window, cx: &mut gpui_kit::App| {
            let _ = weak.update(cx, |_, cx| cx.emit(PollEvent::Close));
        };
        let tall = (f32::from(window.viewport_size().height) - 200.).max(240.);
        let questions: Vec<Div> = (0..self.questions.len()).map(|i| self.question(&p, i, cx)).collect();
        let add =
            crate::pages::tool(&p, "pf-add", "plus", "Add a question").on_click(cx.listener(|this, _, window, cx| {
                this.add_question(&json!({}), window, cx);
                cx.notify();
            }));
        let body = div()
            .id("poll-body")
            .max_h(px(tall))
            .overflow_y_scroll()
            .pr(px(6.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .children(self.title.as_ref().map(|t| field(&p, "Title", t)))
            .child(
                check(&p, "pf-anonymous", "Anonymous: hosts see totals, not who chose what", self.anonymous).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.anonymous = !this.anonymous;
                        cx.notify();
                    }),
                ),
            )
            .children(questions)
            .child(div().flex().child(add))
            .children(self.error.clone().map(|e| error_line(&p, e)))
            .child(
                primary(&p, "pf-save", "Save poll", false)
                    .w_full()
                    .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
            );
        crate::modal::dialog(&p, if self.id.is_some() { "Edit poll" } else { "New poll" }, 620., close, body)
    }
}
