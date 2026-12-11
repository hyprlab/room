//! Schedule a meeting, or edit one, as the web app's dialog does
//! (schedule_form.html, schedule.js): the topic and description, a theater,
//! no set time, when (in the meeting's time zone), how long and how it
//! repeats, the passcode and alternative hosts, and the meeting's options.
//! A new meeting starts from the account's defaults (Settings, Meetings).
//! The form is in form.rs.

mod form;

use std::collections::HashMap;

use chrono::{Duration, Local, NaiveDate, NaiveTime, Timelike};
use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::{AppContext, Bounds, Context, Entity, EventEmitter, Pixels, Window};
use room_core::models::{Meeting, Settings, wall_time};
use room_core::rt::io;
use serde_json::{Map, Value, json};

use crate::store::Account;

pub enum ScheduleEvent {
    /// Saved, with what to say: "Meeting scheduled" and so on.
    Saved(String),
    Close,
}

struct Inputs {
    topic: Entity<InputState>,
    agenda: Entity<TextareaState>,
    date: Entity<InputState>,
    time: Entity<InputState>,
    passcode: Entity<InputState>,
    alt: Entity<InputState>,
}

/// What the server keeps for the form: the account's defaults, the options'
/// words, the time zones; and, editing, the meeting.
struct Loaded {
    settings: Settings,
    meeting: Option<Meeting>,
}

pub struct ScheduleDialog {
    account: Account,
    /// The meeting being edited, or None for a new one.
    editing: Option<i64>,
    /// The edited meeting's kind: an instant meeting or the personal room
    /// has no time, and stays that way.
    kind: String,
    inputs: Option<Inputs>,
    /// What came from the server, waiting for the boxes to take it.
    loaded: Option<Loaded>,
    ready: bool,
    pub anytime: bool,
    pub theater: bool,
    duration: i64,
    timezone: String,
    recurrence: String,
    options: Map<String, Value>,
    labels: HashMap<String, String>,
    timezones: Vec<String>,
    theater_options: Map<String, Value>,
    /// The open drop-down, and where its box is.
    open: Option<&'static str>,
    open_at: Option<Bounds<Pixels>>,
    /// The window's area, which a drop-down's list stays inside.
    viewport: Bounds<Pixels>,
    busy: bool,
    error: Option<String>,
}

impl EventEmitter<ScheduleEvent> for ScheduleDialog {}

/// "9:30", "09:30", "9:30 PM" or "21:30" as a time of day.
fn time_of(text: &str) -> Option<NaiveTime> {
    let t = text.trim().to_uppercase();
    ["%H:%M", "%I:%M %p", "%I:%M%p", "%I %p"].iter().find_map(|f| NaiveTime::parse_from_str(&t, f).ok())
}

/// A passcode as the web form makes them: eight letters and digits.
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

impl ScheduleDialog {
    pub fn new(account: Account, cx: &mut Context<Self>) -> Self {
        Self::open(account, None, cx)
    }

    /// Editing meeting `id`, filled from what the server keeps.
    pub fn edit(account: Account, id: i64, cx: &mut Context<Self>) -> Self {
        Self::open(account, Some(id), cx)
    }

    fn open(account: Account, editing: Option<i64>, cx: &mut Context<Self>) -> Self {
        let server = account.server.clone();
        cx.spawn(async move |this, cx| {
            let got = io(async move {
                let settings = server.settings().await?;
                let meeting = match editing {
                    Some(id) => Some(server.meeting(id).await?),
                    None => None,
                };
                Ok::<_, room_core::api::ApiError>(Loaded { settings, meeting })
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                match got {
                    Ok(loaded) => this.loaded = Some(loaded),
                    Err(err) => this.error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        Self {
            account,
            editing,
            kind: "scheduled".into(),
            inputs: None,
            loaded: None,
            ready: false,
            anytime: false,
            theater: false,
            duration: 60,
            timezone: String::new(),
            recurrence: "none".into(),
            options: Map::new(),
            labels: HashMap::new(),
            timezones: Vec::new(),
            theater_options: Map::new(),
            open: None,
            open_at: None,
            viewport: Bounds::default(),
            busy: false,
            error: None,
        }
    }

    fn inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.inputs.is_none() {
            let make = |placeholder: &str, window: &mut Window, cx: &mut Context<Self>| {
                let placeholder = placeholder.to_owned();
                cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
            };
            self.inputs = Some(Inputs {
                topic: make(
                    &format!("{}'s {}", self.account.me.name, if self.theater { "Theater" } else { "Meeting" }),
                    window,
                    cx,
                ),
                agenda: cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 8)),
                date: make("2026-12-31", window, cx),
                time: make("9:30 AM", window, cx),
                passcode: make("", window, cx),
                alt: make("emails, separated by commas", window, cx),
            });
        }
        if let Some(loaded) = self.loaded.take() {
            self.fill(loaded, window, cx);
        }
    }

    /// The form as the server's answer fills it: a meeting being edited,
    /// or a new one from the account's defaults, at the next half hour in
    /// this computer's time zone.
    fn fill(&mut self, loaded: Loaded, window: &mut Window, cx: &mut Context<Self>) {
        let Loaded { settings, meeting } = loaded;
        self.labels = settings.option_labels;
        self.timezones = settings.timezones;
        self.theater_options = settings.theater_options;
        let here = iana_time_zone::get_timezone().ok().filter(|z| self.timezones.contains(z));
        let next = Local::now() + Duration::minutes(30 - (Local::now().minute() % 30) as i64);
        let (mut date, mut time) = (next.format("%Y-%m-%d").to_string(), next.format("%-I:%M %p").to_string());
        let (topic, agenda, passcode, alt);
        match meeting {
            Some(m) => {
                if let Some(at) = m.start.as_deref().and_then(|s| wall_time(s, &m.timezone)) {
                    (date, time) = at;
                }
                (topic, agenda, passcode, alt) = (m.topic, m.agenda, m.passcode, m.alt_hosts);
                self.kind = m.kind;
                self.anytime = self.kind == "anytime";
                self.timezone = m.timezone;
                self.duration = m.duration;
                self.recurrence = if m.recurrence.is_empty() { "none".into() } else { m.recurrence };
                self.options = m.options;
                self.theater = self.options.get("theater").and_then(Value::as_bool).unwrap_or(false);
            }
            None => {
                (topic, agenda, passcode, alt) = (String::new(), String::new(), room_passcode(), String::new());
                self.timezone = here.unwrap_or(settings.account.timezone);
                self.options = settings.defaults;
                if self.theater {
                    self.options.extend(self.theater_options.clone());
                }
            }
        }
        let Some(inputs) = &self.inputs else { return };
        for (input, value) in [
            (&inputs.topic, topic),
            (&inputs.date, date),
            (&inputs.time, time),
            (&inputs.passcode, passcode),
            (&inputs.alt, alt),
        ] {
            input.update(cx, |i, cx| i.set_value(value, window, cx));
        }
        inputs.agenda.update(cx, |i, cx| i.set_value(agenda, window, cx));
        inputs.topic.update(cx, |i, cx| i.focus(window, cx));
        self.ready = true;
    }

    fn flag(&self, key: &str) -> bool {
        self.options.get(key).and_then(Value::as_bool).unwrap_or(false)
    }

    fn toggle(&mut self, key: &str) {
        let on = !self.flag(key);
        self.options.insert(key.to_owned(), json!(on));
        if key == "theater" {
            self.theater = on;
            if on {
                self.options.extend(self.theater_options.clone());
            }
        }
    }

    /// Whether the meeting has a time: not one with no set time, an instant
    /// one or the personal room.
    fn timed(&self) -> bool {
        !self.anytime && !matches!(self.kind.as_str(), "instant" | "personal")
    }

    fn fields(&self, cx: &Context<Self>) -> Result<Value, String> {
        let inputs = self.inputs.as_ref().ok_or("")?;
        let read = |i: &Entity<InputState>| i.read(cx).value().trim().to_owned();
        let mut fields = json!({
            "topic": read(&inputs.topic),
            "agenda": inputs.agenda.read(cx).value().to_string(),
            "passcode": read(&inputs.passcode),
            "altHosts": read(&inputs.alt),
            "timezone": self.timezone,
            "duration": self.duration,
            "recurrence": self.recurrence,
            "anytime": self.anytime,
            "options": self.options,
        });
        if self.timed() {
            let date = NaiveDate::parse_from_str(&read(&inputs.date), "%Y-%m-%d")
                .map_err(|_| "Enter the date as 2026-12-31.")?;
            let time = time_of(&read(&inputs.time)).ok_or("Enter the time as 9:30 AM or 21:30.")?;
            fields["start"] = json!(format!("{}T{}", date.format("%Y-%m-%d"), time.format("%H:%M")));
        }
        Ok(fields)
    }

    /// What the web app says once saved: "Theater saved", "Meeting
    /// created", "Meeting scheduled".
    fn saved_words(&self) -> String {
        let what = if self.theater { "Theater" } else { "Meeting" };
        let done = if self.editing.is_some() {
            "saved"
        } else if self.anytime {
            "created"
        } else {
            "scheduled"
        };
        format!("{what} {done}")
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let fields = match self.fields(cx) {
            Ok(f) => f,
            Err(e) => {
                self.error = Some(e);
                return cx.notify();
            }
        };
        let (server, editing, words) = (self.account.server.clone(), self.editing, self.saved_words());
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let made = io(async move {
                match editing {
                    Some(id) => server.update_meeting(id, &fields).await,
                    None => server.create_meeting(&fields).await,
                }
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                match made {
                    Ok(_) => cx.emit(ScheduleEvent::Saved(words)),
                    Err(err) => this.error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The dialog's title, as the web app's: Edit, Create or Schedule, a
    /// meeting or a theater.
    fn title(&self) -> String {
        let what = if self.theater { "theater" } else { "meeting" };
        if self.editing.is_some() {
            format!("Edit {what}")
        } else if self.anytime {
            format!("Create a {what}")
        } else {
            format!("Schedule a {what}")
        }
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
