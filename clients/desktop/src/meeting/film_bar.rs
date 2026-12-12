//! In a theater, the controls over the film (the web app's m-player.js and
//! m-watch.js): for the host's own film, where it is (a click seeks), play
//! and pause for everyone, back 10 seconds, their own volume, how it
//! streams and at what quality, another file and stop; for anyone else's
//! film or screen, where it is, its volume, how it arrives, its quality and
//! full screen.
//! Here too the host's film starts (room-core's film.rs, FFmpeg) and tells
//! everyone each second where it is.

use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, PathPromptOptions, Stateful, div, px};
use room_core::call::Person;
use room_core::film::{self, Film};
use room_core::rt::io;
use serde_json::{Value, json};

use super::{MeetingView, Pop};
use crate::palette::Palette;
use crate::ui::icon;
use gpui_kit::component::slider::Slider;

/// The controls' height: the timeline over a row of buttons.
pub const BAR_H: f32 = 60.;

pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.) as u64;
    let (h, m) = (s / 3600, s / 60 % 60);
    if h > 0 { format!("{h}:{m:02}:{:02}", s % 60) } else { format!("{m}:{:02}", s % 60) }
}

pub fn button(p: &Palette, id: impl Into<ElementId>, glyph: &str) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(34.))
        .flex_none()
        .rounded(px(9.))
        .flex()
        .items_center()
        .justify_center()
        .hover(|s| s.bg(gpui_kit::white().opacity(0.12)))
        .child(icon(glyph, 19., p.ink))
}

/// The bits of the timeline: a click on one seeks there (the host's).
const SEGMENTS: usize = 120;

fn text(words: impl Into<String>) -> Div {
    div().flex_none().text_size(px(12.)).text_color(gpui_kit::white().opacity(0.7)).child(words.into())
}

/// A time beside the timeline, as the web's .th-time.
fn time(seconds: f64) -> Div {
    div()
        .flex_none()
        .min_w(px(40.))
        .text_center()
        .text_size(px(12.))
        .text_color(gpui_kit::white().opacity(0.85))
        .child(clock(seconds))
}

/// "Paused" or "The end", as the web's chip.
fn chip(words: &str) -> Div {
    div()
        .flex_none()
        .px(px(10.))
        .py(px(3.))
        .rounded_full()
        .bg(gpui_kit::white().opacity(0.16))
        .text_size(px(12.))
        .font_weight(FontWeight::BOLD)
        .child(words.to_owned())
}

/// A button with words, as the web's .th-btn--text.
fn word_button(id: &'static str, words: String) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(36.))
        .px(px(10.))
        .rounded(px(10.))
        .flex()
        .items_center()
        .text_size(px(12.5))
        .font_weight(FontWeight::BOLD)
        .hover(|s| s.bg(gpui_kit::white().opacity(0.14)))
        .relative()
        .child(crate::popover::anchor(id))
        .child(words)
}

/// A picture's height as the web app names it (m-theater.js sizeName).
pub fn size_name(height: u32) -> String {
    match height {
        0 => String::new(),
        h if h >= 2000 => "4K".into(),
        h => format!("{h}p"),
    }
}

impl MeetingView {
    /// The copies the screen or film on the stage comes in, largest first.
    pub fn watched_layers(&self) -> Vec<(room_core::call::Quality, u32, u32, u32)> {
        let shown = self.chosen_share.as_deref().and_then(|c| self.people.iter().find(|p| p.identity == c && !p.local));
        let who = shown.or_else(|| self.people.iter().find(|p| p.screen.is_some() && !p.local));
        match (who, &self.call) {
            (Some(who), Some(call)) => call.screen_layers(&who.identity),
            _ => Vec::new(),
        }
    }

    /// The quality button's words: the copy chosen, or Auto.
    fn quality_words(&self) -> String {
        let chosen = self.call.as_ref().and_then(|c| c.screen_quality());
        chosen
            .and_then(|q| self.watched_layers().into_iter().find(|l| l.0 == q))
            .map(|l| size_name(l.2))
            .unwrap_or_else(|| "Auto".into())
    }

    /// The film's controls as the web app's .th-bar: where it is over a
    /// row of buttons, on a shade that darkens toward the foot. In a window
    /// they lie over the film's foot while the pointer is on it; in full
    /// screen in a pill (cinema.rs).
    pub fn film_bar(&self, p: &Palette, sharer: &Person, cx: &mut Context<Self>) -> Div {
        let mine = self.call.as_ref().and_then(|c| c.film()).filter(|_| sharer.local);
        let (timeline, row) = match mine {
            Some(ref film) => self.player(p, film, cx),
            None => self.watching(p, sharer, cx),
        };
        let row = row.child(
            button(p, "film-react", "smile")
                .relative()
                .child(crate::popover::anchor("film-react"))
                .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::React, "film-react", window, cx))),
        );
        let row = match mine {
            Some(_) => row
                .child(crate::ui::tip(
                    button(p, "film-other", "film").on_click(cx.listener(|this, _, _, cx| this.pick_film(cx))),
                    "Play another file",
                ))
                .child(crate::ui::tip(
                    button(p, "film-stop", "stop").on_click(cx.listener(|this, _, _, cx| this.stop_film(cx))),
                    "Stop the film",
                )),
            None => row.child(crate::ui::tip(
                button(p, "film-full", "fullscreen").on_click(|_, window, _| window.toggle_fullscreen()),
                "Full screen",
            )),
        };
        div().flex().flex_col().gap(px(4.)).text_color(gpui_kit::white()).children(timeline).child(row)
    }

    /// Where the film is: its time, the line, its length; a click on the
    /// host's own seeks there for everyone.
    fn timeline(&self, p: &Palette, at: f64, length: f64, seeks: bool, cx: &mut Context<Self>) -> Div {
        let done = if length > 0. { (at / length).clamp(0., 1.) } else { 0. };
        let bits = (0..SEGMENTS).map(|i| {
            let lit = (i as f64 + 0.5) / SEGMENTS as f64 <= done;
            let bit = div().id(("seek", i)).flex_1().h(px(4.)).bg(if lit {
                p.accent
            } else {
                gpui_kit::white().opacity(0.28)
            });
            if seeks {
                let to = (i as f64 + 0.5) / SEGMENTS as f64 * length;
                bit.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| this.film_seek(to, cx)))
            } else {
                bit
            }
        });
        let line = div()
            .flex_1()
            .min_w(px(60.))
            .h(px(12.))
            .flex()
            .items_center()
            .child(div().w_full().rounded_full().overflow_hidden().flex().children(bits));
        div().h(px(20.)).flex().items_center().gap(px(6.)).child(time(at)).child(line).child(time(length))
    }

    fn player(&self, p: &Palette, film: &Arc<Film>, cx: &mut Context<Self>) -> (Option<Div>, Div) {
        let (at, length) = (film.position(), film.info.length);
        let playing = film.playing();
        let quality = self.call.as_ref().map(|c| c.film_quality()).unwrap_or(room_core::call::FilmQuality::High);
        let rate = room_core::call::film_bitrate_at(film.size.0, film.size.1, quality) as f64 / 1e6;
        let stats = format!("{}p · {} fps · {rate:.1} Mbps", film.size.1, self.theater.fps);
        let row = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(crate::ui::tip(
                button(p, "film-play", if playing { "pause" } else { "play" })
                    .on_click(cx.listener(|this, _, _, cx| this.film_toggle(cx))),
                if playing { "Pause for everyone" } else { "Play for everyone" },
            ))
            .child(crate::ui::tip(
                button(p, "film-back", "undo").on_click(cx.listener(|this, _, _, cx| this.film_jump(-10., cx))),
                "Back 10 seconds",
            ))
            .child(self.volume(p, "Mute it for me", cx))
            .child(div().flex_1())
            .child(text(stats))
            .child(word_button("film-stream", quality.name().into()).on_click(
                cx.listener(|this, _, window, cx| this.open_pop(Pop::FilmQuality, "film-stream", window, cx)),
            ));
        let timeline = (length > 0.).then(|| self.timeline(p, at, length, true, cx));
        (timeline, row)
    }

    fn watching(&self, p: &Palette, sharer: &Person, cx: &mut Context<Self>) -> (Option<Div>, Div) {
        let news = self.theater.news.get(&sharer.identity).filter(|_| sharer.film.is_some());
        let quality = self.quality_words();
        let height = self.image(&format!("{}:screen", sharer.identity)).map(|i| i.size(0).height.0).unwrap_or(0);
        let stats = if height > 0 {
            format!("{height}p · {} fps", self.theater.fps)
        } else {
            format!("{} fps", self.theater.fps)
        };
        let said = news.filter(|n| !n.playing).map(|n| chip(if n.ended { "The end" } else { "Paused" }));
        let row =
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(self.volume(p, "Mute the film", cx))
                .children(said)
                .child(div().flex_1())
                .child(text(stats))
                .child(word_button("film-quality", quality).on_click(
                    cx.listener(|this, _, window, cx| this.open_pop(Pop::Quality, "film-quality", window, cx)),
                ));
        let timeline = news.filter(|n| n.length > 0.).map(|n| self.timeline(p, n.now(), n.length, false, cx));
        (timeline, row)
    }

    /// The films' volume: a mute button and a slider, apart from voices.
    fn volume(&self, p: &Palette, mute_words: &'static str, cx: &mut Context<Self>) -> Div {
        let level = self.film_volume.read(cx).value().start();
        let glyph = if level > 0. { "volume" } else { "volume-off" };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(crate::ui::tip(button(p, "film-mute", glyph), mute_words).on_click(cx.listener(
                move |this, _, window, cx| {
                    let back = if this.theater.unmuted > 0. { this.theater.unmuted } else { 1. };
                    let next = if level > 0. { 0. } else { back };
                    if level > 0. {
                        this.theater.unmuted = level;
                    }
                    this.film_volume.update(cx, |s, cx| s.set_value(next, window, cx));
                    if let Some(call) = &this.call {
                        call.set_film_volume(next);
                    }
                    cx.notify();
                },
            )))
            .child(div().w(px(84.)).px(px(6.)).child(Slider::new(&self.film_volume)))
    }

    // ———— the host's film ————

    pub fn pick_film(&mut self, cx: &mut Context<Self>) {
        if !film::available() {
            return self.say(film::NO_FFMPEG, cx);
        }
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Play this video".into()),
        });
        let Some(call) = self.call.clone() else { return };
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let played = io(async move {
                let film = Film::open(&path)?;
                call.play_film(film).await
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                if let Err(err) = played {
                    this.say(err, cx);
                }
                this.tell_film();
                cx.notify();
            });
        })
        .detach();
    }

    fn film_toggle(&mut self, cx: &mut Context<Self>) {
        let Some(film) = self.call.as_ref().and_then(|c| c.film()) else { return };
        let result = if film.playing() {
            film.pause();
            Ok(())
        } else {
            film.play()
        };
        if let Err(err) = result {
            self.say(err, cx);
        }
        self.tell_film();
        cx.notify();
    }

    /// The host's film's stream quality, as the web's menu offers it.
    pub fn film_quality_menu(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        use room_core::call::{FilmQuality, film_bitrate_at};
        let Some(film) = self.call.as_ref().and_then(|c| c.film()) else { return crate::ui::menu_panel(p, 300.) };
        let now = self.call.as_ref().map(|c| c.film_quality()).unwrap_or(FilmQuality::High);
        let (w, h) = film.size;
        let head = format!("Stream quality, {h}p at the film's frame rate");
        crate::ui::menu_panel(p, 300.).child(crate::ui::menu_heading(p, head)).children(FilmQuality::ALL.map(|q| {
            let mbps = film_bitrate_at(w, h, q) as f64 / 1e6;
            crate::ui::menu_choice(
                p,
                ElementId::Name(q.name().into()),
                format!("{} · up to {mbps:.1} Mbps", q.name()),
                q == now,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.close_pop(cx);
                this.set_film_quality(q, cx);
            }))
        }))
    }

    fn set_film_quality(&mut self, quality: room_core::call::FilmQuality, cx: &mut Context<Self>) {
        let Some(call) = self.call.clone() else { return };
        cx.spawn(async move |this, cx| {
            let set = io(async move { call.set_film_quality(quality).await }).await;
            let _ = this.update(cx, |this, cx| match set {
                Ok(rate) => this.say(format!("Streaming at {:.1} Mbps", rate as f64 / 1e6), cx),
                Err(err) => this.say(err, cx),
            });
        })
        .detach();
    }

    /// The host's film to `to` seconds, for everyone.
    fn film_seek(&mut self, to: f64, cx: &mut Context<Self>) {
        let Some(film) = self.call.as_ref().and_then(|c| c.film()) else { return };
        if let Err(err) = film.seek(to.max(0.)) {
            self.say(err, cx);
        }
        self.tell_film();
        cx.notify();
    }

    fn film_jump(&mut self, by: f64, cx: &mut Context<Self>) {
        let Some(film) = self.call.as_ref().and_then(|c| c.film()) else { return };
        if let Err(err) = film.seek(film.position() + by) {
            self.say(err, cx);
        }
        self.tell_film();
        cx.notify();
    }

    fn stop_film(&mut self, cx: &mut Context<Self>) {
        let Some(call) = self.call.clone() else { return };
        self.run(
            async move {
                call.stop_film().await;
                Ok(())
            },
            cx,
        );
    }

    /// Where my film is, to everyone, as the web app's player says it.
    pub fn tell_film(&self) {
        let Some(call) = self.call.clone() else { return };
        let Some(film) = call.film() else { return };
        let news: Value = json!({
            "title": film.title,
            "playing": film.playing(),
            "ended": film.ended(),
            "at": film.position(),
            "length": film.info.length,
        });
        room_core::rt::spawn(async move { call.send_peer("film", &news, false).await });
    }
}

#[cfg(test)]
mod tests {
    use super::clock;

    #[test]
    fn times_read_as_a_player_shows_them() {
        assert_eq!(clock(5.), "0:05");
        assert_eq!(clock(605.4), "10:05");
        assert_eq!(clock(3725.), "1:02:05");
    }
}
