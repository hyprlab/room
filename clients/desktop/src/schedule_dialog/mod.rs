//! Schedule a meeting, as the web app's form does (schedule_form.html): a
//! topic, when and for how long, or no set time; a passcode; the waiting
//! room. Times are this computer's, and its time zone goes with them.

use chrono::{Duration, Local, NaiveDate, NaiveTime, Timelike};
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, EventEmitter, Window, div, px};
use room_core::rt::io;
use serde_json::json;

use crate::palette::palette;
use crate::store::Account;
use crate::ui::{error_line, field, primary, switch};

pub enum ScheduleEvent {
    Saved,
    Close,
}

struct Inputs {
    topic: Entity<InputState>,
    date: Entity<InputState>,
    time: Entity<InputState>,
    duration: Entity<InputState>,
    passcode: Entity<InputState>,
}

pub struct ScheduleDialog {
    account: Account,
    inputs: Option<Inputs>,
    pub anytime: bool,
    waiting_room: bool,
    /// A theater (options.py's THEATER): for watching something together.
    pub theater: bool,
    busy: bool,
    error: Option<String>,
}

impl EventEmitter<ScheduleEvent> for ScheduleDialog {}

/// "9:30", "09:30", "9:30 PM" or "21:30" as a time of day.
fn time_of(text: &str) -> Option<NaiveTime> {
    let t = text.trim().to_uppercase();
    ["%H:%M", "%I:%M %p", "%I:%M%p", "%I %p"].iter().find_map(|f| NaiveTime::parse_from_str(&t, f).ok())
}

impl ScheduleDialog {
    pub fn new(account: Account, _: &mut Context<Self>) -> Self {
        Self { account, inputs: None, anytime: false, waiting_room: false, theater: false, busy: false, error: None }
    }

    fn inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.inputs.is_some() {
            return;
        }
        // The next half hour, as the web form starts.
        let next = Local::now() + Duration::minutes(30 - (Local::now().minute() % 30) as i64);
        let make = |value: String, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).default_value(value))
        };
        let kind = if self.theater { "Theater" } else { "Meeting" };
        let topic = make(format!("{}'s {kind}", self.account.me.name), window, cx);
        self.inputs = Some(Inputs {
            date: make(next.format("%Y-%m-%d").to_string(), window, cx),
            time: make(next.format("%-I:%M %p").to_string(), window, cx),
            duration: make("60".into(), window, cx),
            passcode: make(room_passcode(), window, cx),
            topic,
        });
    }

    /// A theater, or a meeting again; a topic left as it came follows.
    fn toggle_theater(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.theater = !self.theater;
        let name = &self.account.me.name;
        let (was, now) = if self.theater { ("Meeting", "Theater") } else { ("Theater", "Meeting") };
        if let Some(inputs) = &self.inputs
            && inputs.topic.read(cx).value().trim() == format!("{name}'s {was}")
        {
            let topic = format!("{name}'s {now}");
            inputs.topic.update(cx, |i, cx| i.set_value(topic, window, cx));
        }
        cx.notify();
    }

    fn fields(&self, cx: &Context<Self>) -> Result<serde_json::Value, String> {
        let inputs = self.inputs.as_ref().ok_or("")?;
        let read = |i: &Entity<InputState>| i.read(cx).value().trim().to_owned();
        let mut fields = json!({
            "topic": read(&inputs.topic),
            "passcode": read(&inputs.passcode),
            "anytime": self.anytime,
            "theater": self.theater,
            "options": {"waiting_room": self.waiting_room},
        });
        if !self.anytime {
            let date = NaiveDate::parse_from_str(&read(&inputs.date), "%Y-%m-%d")
                .map_err(|_| "Enter the date as 2026-12-31.")?;
            let time = time_of(&read(&inputs.time)).ok_or("Enter the time as 9:30 AM or 21:30.")?;
            let minutes: i64 = read(&inputs.duration).parse().map_err(|_| "The duration is a number of minutes.")?;
            fields["start"] = json!(format!("{}T{}", date.format("%Y-%m-%d"), time.format("%H:%M")));
            fields["duration"] = json!(minutes);
            fields["timezone"] = json!(iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".into()));
        }
        Ok(fields)
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let fields = match self.fields(cx) {
            Ok(f) => f,
            Err(e) => {
                self.error = Some(e);
                return cx.notify();
            }
        };
        let server = self.account.server.clone();
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let made = io(async move { server.create_meeting(&fields).await }).await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                match made {
                    Ok(_) => cx.emit(ScheduleEvent::Saved),
                    Err(err) => this.error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

/// A passcode as the server makes them: eight letters and digits.
fn room_passcode() -> String {
    const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(7);
    let mut n = seed as u64 ^ 0x9E37_79B9_7F4A_7C15;
    (0..8)
        .map(|_| {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            CHARS[(n % CHARS.len() as u64) as usize] as char
        })
        .collect()
}

impl Render for ScheduleDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.inputs(window, cx);
        let p = palette(cx);
        let inputs = self.inputs.as_ref().expect("made");
        let weak = cx.entity().downgrade();
        let close = move |_: &mut Window, cx: &mut gpui_kit::App| {
            let _ = weak.update(cx, |_, cx| cx.emit(ScheduleEvent::Close));
        };
        let (anytime, waiting, theater) = (self.anytime, self.waiting_room, self.theater);
        let when = div()
            .flex()
            .gap(px(12.))
            .child(div().flex_1().child(field(&p, "Date", &inputs.date)))
            .child(div().flex_1().child(field(&p, "Time", &inputs.time)))
            .child(div().w(px(110.)).child(field(&p, "Minutes", &inputs.duration)));
        let body = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(field(&p, "Topic", &inputs.topic))
            .child(switch(
                &p,
                "theater",
                "Theater: for watching a video together, with chat and reactions",
                theater,
                cx.listener(|this, _, window, cx| this.toggle_theater(window, cx)),
            ))
            .child(switch(
                &p,
                "anytime",
                "No set time: always available, with one link",
                anytime,
                cx.listener(|this, _, _, cx| {
                    this.anytime = !this.anytime;
                    cx.notify();
                }),
            ))
            .when(!anytime, |d| d.child(when))
            .child(field(&p, "Passcode", &inputs.passcode))
            .child(switch(
                &p,
                "waiting-room",
                "Waiting room: the host lets people in",
                waiting,
                cx.listener(|this, _, _, cx| {
                    this.waiting_room = !this.waiting_room;
                    cx.notify();
                }),
            ))
            .children(self.error.clone().map(|e| error_line(&p, e)))
            .child(
                div().flex().justify_end().child(
                    primary(&p, "schedule-save", if self.busy { "Saving…" } else { "Save" }, self.busy)
                        .w(px(120.))
                        .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                ),
            );
        let title = if theater { "Schedule a theater" } else { "Schedule a meeting" };
        crate::modal::dialog(&p, title, 520., close, body)
    }
}

#[cfg(test)]
mod tests {
    use super::time_of;

    #[test]
    fn reads_times_as_people_type_them() {
        assert_eq!(time_of("9:30 am").map(|t| t.to_string()).as_deref(), Some("09:30:00"));
        assert_eq!(time_of("21:30").map(|t| t.to_string()).as_deref(), Some("21:30:00"));
        assert!(time_of("noonish").is_none());
    }
}
