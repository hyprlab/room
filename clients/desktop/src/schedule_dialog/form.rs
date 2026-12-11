//! The schedule dialog's form, in the web form's order (schedule_form.html).

use gpui_kit::component::input::Textarea;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, SharedString, Window, div, px};
use serde_json::json;

use super::{ScheduleDialog, ScheduleEvent};
use crate::palette::{Palette, palette};
use crate::popover::{Chosen, bounds_of, choice_list};
use crate::ui::{check, error_line, field, hint, label, primary, select_box, setting_label};

const DURATIONS: [(i64, &str); 9] = [
    (15, "15 minutes"),
    (30, "30 minutes"),
    (45, "45 minutes"),
    (60, "1 hour"),
    (90, "1.5 hours"),
    (120, "2 hours"),
    (180, "3 hours"),
    (240, "4 hours"),
    (480, "8 hours"),
];
const REPEATS: [(&str, &str); 4] =
    [("none", "Does not repeat"), ("daily", "Every day"), ("weekly", "Every week"), ("monthly", "Every month")];
const SHARE: [(&str, &str); 2] = [("all", "Everyone"), ("host", "Hosts only")];
const CHAT: [(&str, &str); 4] = [
    ("all", "Everyone, publicly and privately"),
    ("public", "Everyone, publicly"),
    ("host", "Hosts only"),
    ("none", "No one"),
];

type Pick = fn(&mut ScheduleDialog, String);

fn two(a: impl IntoElement, b: impl IntoElement) -> Div {
    div().flex().gap(px(14.)).child(div().flex_1().min_w_0().child(a)).child(div().flex_1().min_w_0().child(b))
}

impl ScheduleDialog {
    /// A labeled drop-down: `options` as (value, words), `pick` given the
    /// value chosen.
    fn dropdown(
        &self,
        p: &Palette,
        (name, title): (&'static str, &str),
        options: Vec<(String, String)>,
        current: &str,
        pick: Pick,
        cx: &mut Context<Self>,
    ) -> Div {
        let key = format!("sf-{name}");
        let words = options.iter().find(|(v, _)| v == current).map_or(current.replace('_', " "), |(_, w)| w.clone());
        let open = self.open == Some(name);
        let boxed = select_box(p, &key, words, open).on_click(cx.listener(move |this, _, window, cx| {
            this.open = if this.open == Some(name) { None } else { Some(name) };
            this.open_at = Some(bounds_of(&key, window, cx));
            cx.notify();
        }));
        div().flex().flex_col().gap(px(7.)).child(label(p, title.to_owned())).child(boxed).when(open, |d| {
            let rows = options
                .into_iter()
                .map(|(value, words)| {
                    let chosen = value == current;
                    let then: Chosen = Box::new(cx.listener(move |this, _, _, cx| {
                        this.open = None;
                        pick(this, value.clone());
                        cx.notify();
                    }));
                    (words, chosen, then)
                })
                .collect();
            d.children(self.open_at.map(|at| {
                let weak = cx.entity().downgrade();
                let close = move |_: &mut Window, cx: &mut gpui_kit::App| {
                    let _ = weak.update(cx, |this, cx| {
                        this.open = None;
                        cx.notify();
                    });
                };
                choice_list(p, &format!("sf-{name}"), at, self.viewport, rows, close)
            }))
        })
    }

    fn option_check(&self, p: &Palette, key: &'static str, cx: &mut Context<Self>) -> gpui_kit::Stateful<Div> {
        let words = self.labels.get(key).cloned().unwrap_or_else(|| key.replace('_', " "));
        check(p, ElementId::Name(SharedString::from(format!("sf-opt-{key}"))), words, self.flag(key)).on_click(
            cx.listener(move |this, _, _, cx| {
                this.toggle(key);
                cx.notify();
            }),
        )
    }

    fn when_rows(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let inputs = self.inputs.as_ref().expect("made");
        let when = div().flex().flex_col().gap(px(7.)).child(label(p, "When")).child(
            div()
                .flex()
                .gap(px(8.))
                .child(div().flex_1().child(crate::ui::text_box(p, &inputs.date)))
                .child(div().w(px(110.)).child(crate::ui::text_box(p, &inputs.time))),
        );
        let durations = DURATIONS.iter().map(|(m, w)| (m.to_string(), (*w).to_owned())).collect();
        let duration = self.dropdown(
            p,
            ("duration", "Duration"),
            durations,
            &self.duration.to_string(),
            |this, v| {
                this.duration = v.parse().unwrap_or(60);
            },
            cx,
        );
        let zones = self.timezones.iter().map(|z| (z.clone(), z.replace('_', " "))).collect();
        let zone = self.dropdown(p, ("timezone", "Timezone"), zones, &self.timezone, |this, v| this.timezone = v, cx);
        let repeats = REPEATS.iter().map(|(v, w)| ((*v).to_owned(), (*w).to_owned())).collect();
        let recurrence =
            self.dropdown(p, ("repeats", "Repeats"), repeats, &self.recurrence, |this, v| this.recurrence = v, cx);
        div().flex().flex_col().gap(px(14.)).child(two(when, duration)).child(two(zone, recurrence))
    }

    fn security(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let inputs = self.inputs.as_ref().expect("made");
        let timed = self.timed();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(setting_label(p, "Security"))
            .child(two(field(p, "Passcode", &inputs.passcode), field(p, "Alternative hosts", &inputs.alt)))
            .child(hint(p, "The passcode travels inside the invitation link, so people who click it join without typing it. Clear it to need none."))
            .child(self.option_check(p, "waiting_room", cx))
            .child(self.option_check(p, "auth_only", cx))
            .when(timed, |d| {
                d.child(self.option_check(p, "on_sign_in", cx)).child(hint(
                    p,
                    "On the sign-in page, anyone can see the topic and time and open the join page; the passcode and the waiting room still apply.",
                ))
            })
    }

    fn meeting_options(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let text = |key: &str| self.options.get(key).and_then(|v| v.as_str()).unwrap_or("all").to_owned();
        let share = SHARE.iter().map(|(v, w)| ((*v).to_owned(), (*w).to_owned())).collect();
        let chat = CHAT.iter().map(|(v, w)| ((*v).to_owned(), (*w).to_owned())).collect();
        let share = self.dropdown(
            p,
            ("share", "Who can share their screen"),
            share,
            &text("share"),
            |this, v| {
                this.options.insert("share".into(), json!(v));
            },
            cx,
        );
        let chat = self.dropdown(
            p,
            ("chat", "Chat"),
            chat,
            &text("chat"),
            |this, v| {
                this.options.insert("chat".into(), json!(v));
            },
            cx,
        );
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(setting_label(p, "Meeting"))
            .child(self.option_check(p, "join_before_host", cx))
            .child(self.option_check(p, "mute_on_entry", cx))
            .child(self.option_check(p, "host_video", cx))
            .child(self.option_check(p, "participant_video", cx))
            .child(two(share, chat))
    }

    fn top(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let inputs = self.inputs.as_ref().expect("made");
        let agenda =
            Textarea::new(&inputs.agenda).bg(p.field).rounded(px(10.)).px(px(14.)).py(px(10.)).text_size(px(15.));
        let no_time = !matches!(self.kind.as_str(), "instant" | "personal");
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(field(p, "Topic", &inputs.topic))
            .child(div().flex().flex_col().gap(px(7.)).child(label(p, "Description")).child(agenda))
            .child(
                check(p, "sf-theater", "Theater: for watching a video together, the picture large and smooth, with chat and reactions beside it", self.theater)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle("theater");
                        cx.notify();
                    })),
            )
            .when(no_time, |d| {
                d.child(check(p, "sf-anytime", "No set time: always available, with one link, whenever someone joins", self.anytime).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.anytime = !this.anytime;
                        cx.notify();
                    }),
                ))
            })
    }
}

impl Render for ScheduleDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.inputs(window, cx);
        self.viewport = crate::chrome::content_bounds(window);
        let p = palette(cx);
        let weak = cx.entity().downgrade();
        let close = move |_: &mut Window, cx: &mut gpui_kit::App| {
            let _ = weak.update(cx, |_, cx| cx.emit(ScheduleEvent::Close));
        };
        let tall = (f32::from(window.viewport_size().height) - 200.).max(240.);
        let mut body =
            div().id("schedule-body").max_h(px(tall)).overflow_y_scroll().pr(px(6.)).flex().flex_col().gap(px(14.));
        if self.ready {
            body = body
                .child(self.top(&p, cx))
                .when(self.timed(), |d| d.child(self.when_rows(&p, cx)))
                .child(self.security(&p, cx))
                .child(self.meeting_options(&p, cx));
        } else {
            body = body.child(div().text_color(p.faint).child("Loading…"));
        }
        let body = body.children(self.error.clone().map(|e| error_line(&p, e))).child(
            primary(&p, "schedule-save", if self.busy { "Saving…" } else { "Save" }, self.busy || !self.ready)
                .w_full()
                .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
        );
        crate::modal::dialog(&p, self.title(), 620., close, body)
    }
}
