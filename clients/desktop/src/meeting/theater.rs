//! Theater, as the web app has it (m-theater.js, m-rain.js): a meeting for
//! watching something together. The stage is a screen, always: before the
//! show a marquee, with the host's buttons to play a video file or share a
//! screen; during it the film or the screen with its controls beneath
//! (film_bar.rs); under those the people who are on: a camera, an open
//! microphone, or a host. Reactions rain down the screen, with a pill at
//! the top naming who sent each, one name at a time.

use std::collections::{HashMap, VecDeque};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, FontWeight, SharedString, div, px};
use room_core::call::Person;
use serde_json::Value;

use super::MeetingView;
use crate::palette::Palette;
use crate::ui::{avatar, ghost, icon, primary};

const BURST: usize = 9;
const MOST: usize = 150;
const QUEUE: usize = 12;
const PILL_SECONDS: f32 = 2.4;
pub const STRIP_H: f32 = 84.;
const GAP: f32 = 8.;

/// An emoji falling down the screen.
struct Fall {
    emoji: String,
    x: f32,
    size: f32,
    drift: f32,
    life: f32,
    delay: f32,
    born: Instant,
}

/// Who reacted, as the pill at the top shows it: "You" for me, with my face.
struct Pill {
    label: String,
    name: String,
    emoji: String,
}

/// Where a host's film is, as their player last said (topic "film").
pub struct News {
    pub at: f64,
    pub length: f64,
    pub playing: bool,
    pub ended: bool,
    pub heard: Instant,
}

impl News {
    pub fn now(&self) -> f64 {
        let at = self.at + if self.playing { self.heard.elapsed().as_secs_f64() } else { 0. };
        if self.length > 0. { at.min(self.length) } else { at }
    }
}

#[derive(Default)]
pub struct Theater {
    falls: Vec<Fall>,
    queue: VecDeque<Pill>,
    pill: Option<(Pill, Instant)>,
    pub news: HashMap<String, News>,
    /// The film volume before it was muted, to come back to.
    pub unmuted: f32,
    seed: u64,
    /// Frames a second of the screen on the stage, counted each second.
    pub fps: u64,
    counted: u64,
}

impl Theater {
    fn random(&mut self) -> f32 {
        if self.seed == 0 {
            self.seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64) | 1;
        }
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % 10_000) as f32 / 10_000.
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + self.random() * (high - low)
    }

    pub fn rain(&mut self, label: String, name: String, emoji: &str) {
        for _ in 0..BURST {
            if self.falls.len() >= MOST {
                break;
            }
            let fall = Fall {
                emoji: emoji.to_owned(),
                x: self.between(0.02, 0.95),
                size: self.between(20., 42.),
                drift: self.between(-70., 70.),
                life: self.between(2.6, 4.4),
                delay: self.between(0., 0.7),
                born: Instant::now(),
            };
            self.falls.push(fall);
        }
        if self.queue.len() < QUEUE {
            self.queue.push_back(Pill { label, name, emoji: emoji.to_owned() });
        }
    }

    /// What has fallen goes; the next pill comes. True while anything moves.
    pub fn step(&mut self) -> bool {
        self.falls.retain(|f| f.born.elapsed().as_secs_f32() < f.delay + f.life);
        if self.pill.as_ref().is_some_and(|(_, at)| at.elapsed().as_secs_f32() > PILL_SECONDS + 0.5) {
            self.pill = None;
        }
        if self.pill.is_none() {
            self.pill = self.queue.pop_front().map(|pill| (pill, Instant::now()));
        }
        !self.falls.is_empty() || self.pill.is_some()
    }

    /// The frames that arrived in the last second, from the feed's count.
    pub fn count_frames(&mut self, count: u64) {
        self.fps = count.saturating_sub(self.counted);
        self.counted = count;
    }

    pub fn falling(&self, w: f32, h: f32) -> Vec<AnyElement> {
        self.falls
            .iter()
            .filter_map(|f| {
                let t = (f.born.elapsed().as_secs_f32() - f.delay) / f.life;
                if !(0. ..=1.).contains(&t) {
                    return None;
                }
                let fade = if t < 0.08 {
                    t / 0.08
                } else if t > 0.85 {
                    (1. - t) / 0.15
                } else {
                    1.
                };
                let y = -64. + t.powf(1.35) * (h + 64.);
                let element = crate::assets::emoji_fallback(div())
                    .absolute()
                    .left(px(f.x * w + f.drift * t))
                    .top(px(y))
                    .text_size(px(f.size))
                    .opacity(fade)
                    .child(SharedString::from(f.emoji.clone()));
                Some(element.into_any_element())
            })
            .collect()
    }

    pub fn pill_view(&self) -> Option<Div> {
        let (pill, at) = self.pill.as_ref()?;
        let t = at.elapsed().as_secs_f32();
        let shown = if t < 0.3 {
            t / 0.3
        } else if t > PILL_SECONDS {
            1. - ((t - PILL_SECONDS) / 0.3).min(1.)
        } else {
            1.
        };
        Some(
            div().absolute().top(px(-60. + 72. * shown)).left_0().right_0().flex().justify_center().child(
                crate::assets::emoji_fallback(div())
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .pl(px(5.))
                    .pr(px(12.))
                    .py(px(5.))
                    .rounded_full()
                    .bg(gpui_kit::black().opacity(0.72))
                    .text_color(gpui_kit::white())
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(avatar(&pill.name, 26.))
                    .child(pill.label.clone())
                    .child(div().text_size(px(18.)).child(pill.emoji.clone())),
            ),
        )
    }
}

impl MeetingView {
    pub fn is_theater(&self) -> bool {
        self.meta.on("theater")
    }

    /// Someone's reaction, raining down; mine too.
    pub fn rain(&mut self, from: &str, emoji: &str) {
        let name = self.people.iter().find(|p| p.identity == from).map(|p| p.name.clone()).unwrap_or_default();
        let label = if from == self.me { "You".to_owned() } else { name.clone() };
        self.theater.rain(label, name, emoji);
    }

    pub fn film_news(&mut self, from: String, data: &Value) {
        let Some(at) = data.get("at").and_then(Value::as_f64) else { return };
        let flag = |k: &str| data.get(k).and_then(Value::as_bool).unwrap_or(false);
        let length = data.get("length").and_then(Value::as_f64).unwrap_or(0.);
        let news = News { at, length, playing: flag("playing"), ended: flag("ended"), heard: Instant::now() };
        self.theater.news.insert(from, news);
    }

    /// Who shows under the screen: a camera, an open microphone, a host.
    fn on_stage_people(&self) -> Vec<&Person> {
        let hosts = |id: &str| matches!(self.meta.role(id), "host" | "cohost");
        self.tiles().into_iter().filter(|t| t.camera.is_some() || t.mic_on || hosts(&t.identity)).take(10).collect()
    }

    pub fn theater_strip(&self) -> Vec<String> {
        self.on_stage_people().into_iter().map(|p| p.identity.clone()).collect()
    }

    pub fn theater_stage(&self, p: &Palette, w: f32, h: f32, cx: &mut Context<Self>) -> Div {
        let people = self.on_stage_people();
        let strip_h = if people.is_empty() { 0. } else { STRIP_H + GAP };
        let sharer = self.sharer();
        let screen_h = h - strip_h;
        // The whiteboard takes the screen's place, as on the web.
        let screen = if self.board_shown() {
            self.board_view(p, w, screen_h, cx).into_any_element()
        } else {
            self.screen(p, w, screen_h, cx)
        };
        let strip = div()
            .h(px(STRIP_H))
            .flex()
            .justify_center()
            .gap(px(GAP))
            .children(people.into_iter().map(|t| self.tile(p, t, STRIP_H * 16. / 9., STRIP_H, cx)));
        // The film's controls over its foot, while the pointer is on it, as
        // the web app's .th-bar.
        let controls = sharer.map(|s| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .pt(px(36.))
                .px(px(12.))
                .pb(px(8.))
                .bg(gpui_kit::linear_gradient(
                    180.,
                    gpui_kit::linear_color_stop(gpui_kit::transparent_black(), 0.),
                    gpui_kit::linear_color_stop(gpui_kit::black().opacity(0.8), 1.),
                ))
                .opacity(0.)
                .group_hover("theater-screen", |st| st.opacity(1.))
                .child(self.film_bar(p, s, cx))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .group("theater-screen")
                    .h(px(screen_h))
                    .w_full()
                    .relative()
                    .rounded(px(10.))
                    .overflow_hidden()
                    .bg(gpui_kit::black())
                    .child(screen)
                    .children(self.theater.falling(w, screen_h))
                    .children(self.theater.pill_view())
                    .children(controls),
            )
            .when(strip_h > 0., |d| d.child(div().mt(px(GAP)).child(strip)))
    }

    /// What the screen shows, `w` by `h`: the film or the screen shared,
    /// or before the show the marquee.
    pub fn screen(&self, p: &Palette, w: f32, h: f32, cx: &mut Context<Self>) -> AnyElement {
        let sharer = self.sharer();
        match sharer.and_then(|s| self.image(&format!("{}:screen", s.identity))) {
            Some(image) => super::stage::fitted(image, w, h),
            None if sharer.is_some() => self.waiting_for_picture(p),
            None => self.marquee(p, h, cx),
        }
    }

    pub fn waiting_for_picture(&self, p: &Palette) -> AnyElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_color(p.faint)
            .child("Loading the picture…")
            .into_any_element()
    }

    /// What shows before the show: in a short window, only the title and
    /// the buttons, so nothing is cut off.
    fn marquee(&self, p: &Palette, h: f32, cx: &mut Context<Self>) -> AnyElement {
        let (roomy, tall) = (h >= 240., h >= 350.);
        let host = self.is_host();
        let text = if !host {
            "The show starts when the host plays something. Chat and react in the meantime."
        } else {
            "Play a video file from this computer: it streams at its own quality and frame rate, up to 60 frames a second. Or share a screen."
        };
        let actions = host.then(|| {
            div()
                .mt(px(10.))
                .flex()
                .gap(px(10.))
                .child(
                    primary(p, "marquee-film", "Play a video file", false)
                        .on_click(cx.listener(|this, _, _, cx| this.pick_film(cx))),
                )
                .child(
                    ghost(p, "marquee-share", "Share a screen")
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_share(cx))),
                )
        });
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.))
            .bg(gpui_kit::rgb(0x131315))
            .child(
                div()
                    .max_w(px(540.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.))
                    .when(tall, |d| {
                        d.child(
                            div()
                                .size(px(64.))
                                .rounded(px(18.))
                                .bg(p.accent)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon("film", 32., p.accent_ink)),
                        )
                    })
                    .when(tall, |d| {
                        d.child(
                            div()
                                .mt(px(6.))
                                .text_size(px(11.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.faint)
                                .child("THEATER"),
                        )
                    })
                    .child(
                        div()
                            .text_size(px(30.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.ink)
                            .child(self.meta.topic.clone()),
                    )
                    .when(roomy, |d| d.child(div().text_size(px(14.5)).text_color(p.muted).text_center().child(text)))
                    .children(actions),
            )
            .into_any_element()
    }
}
