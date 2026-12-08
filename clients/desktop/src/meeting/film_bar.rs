//! In a theater, the row under the screen (the web app's m-player.js and
//! m-watch.js): for the host's own film, play and pause for everyone, a
//! jump back or ahead, their own volume, another file and stop; for anyone
//! else's film or screen, where it is, how it arrives, and its quality.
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

pub const BAR_H: f32 = 44.;

pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.) as u64;
    let (h, m) = (s / 3600, s / 60 % 60);
    if h > 0 { format!("{h}:{m:02}:{:02}", s % 60) } else { format!("{m}:{:02}", s % 60) }
}

fn button(p: &Palette, id: impl Into<ElementId>, glyph: &str) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(34.))
        .flex_none()
        .rounded(px(9.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(gpui_kit::white().opacity(0.12)))
        .child(icon(glyph, 19., p.ink))
}

fn text(p: &Palette, words: impl Into<String>) -> Div {
    div().flex_none().text_size(px(12.)).text_color(p.muted).child(words.into())
}

/// Where the film is, drawn; `at` and `length` in seconds.
fn timeline(p: &Palette, at: f64, length: f64) -> Div {
    let done = if length > 0. { (at / length).clamp(0., 1.) as f32 } else { 0. };
    div()
        .flex_1()
        .min_w(px(40.))
        .h(px(4.))
        .rounded_full()
        .bg(gpui_kit::white().opacity(0.22))
        .child(div().h_full().rounded_full().bg(p.accent).w(gpui_kit::relative(done)))
}

impl MeetingView {
    pub fn film_bar(&self, p: &Palette, sharer: &Person, cx: &mut Context<Self>) -> Div {
        let row = div().h(px(BAR_H)).px(px(6.)).flex().items_center().gap(px(6.));
        let mine = self.call.as_ref().and_then(|c| c.film()).filter(|_| sharer.local);
        let row = match mine {
            Some(film) => self.player(p, row, &film, cx),
            None => self.watching(p, row, sharer, cx),
        };
        row.child(
            button(p, "film-react", "smile")
                .relative()
                .child(crate::popover::anchor("film-react"))
                .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::React, "film-react", window, cx))),
        )
    }

    fn player(&self, p: &Palette, row: Div, film: &Arc<Film>, cx: &mut Context<Self>) -> Div {
        let (at, length) = (film.position(), film.info.length);
        let playing = film.playing();
        row.child(
            button(p, "film-play", if playing { "pause" } else { "play" })
                .on_click(cx.listener(|this, _, _, cx| this.film_toggle(cx))),
        )
        .child(button(p, "film-back", "undo").on_click(cx.listener(|this, _, _, cx| this.film_jump(-10., cx))))
        .child(text(p, clock(at)))
        .child(timeline(p, at, length))
        .child(text(p, if length > 0. { clock(length) } else { "--:--".into() }))
        .child(self.volume(p, cx))
        .child(text(p, format!("{}p · {} fps", film.size.1, self.theater.fps)))
        .child(button(p, "film-other", "film").on_click(cx.listener(|this, _, _, cx| this.pick_film(cx))))
        .child(button(p, "film-stop", "stop").on_click(cx.listener(|this, _, _, cx| this.stop_film(cx))))
    }

    fn watching(&self, p: &Palette, row: Div, sharer: &Person, cx: &mut Context<Self>) -> Div {
        let news = self.theater.news.get(&sharer.identity).filter(|_| sharer.film.is_some());
        let title = match &sharer.film {
            Some(title) => format!("Now showing: {title}"),
            None => format!("{}'s screen", sharer.name),
        };
        let quality = match self.call.as_ref().map(|c| c.screen_quality()) {
            Some(room_core::call::Quality::Medium) => "720p",
            Some(room_core::call::Quality::Low) => "360p",
            _ => "Auto",
        };
        let row = row.child(
            div()
                .flex_none()
                .max_w(px(260.))
                .truncate()
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        );
        let row = match news {
            Some(n) => row
                .child(text(p, clock(n.now())))
                .child(timeline(p, n.now(), n.length))
                .child(text(p, if n.length > 0. { clock(n.length) } else { "--:--".into() }))
                .when(!n.playing, |d| d.child(text(p, if n.ended { "The end" } else { "Paused" }))),
            None => row.child(div().flex_1()),
        };
        let height = sharer.screen_size.1;
        let size = if height > 0 {
            format!("{height}p max · {} fps", self.theater.fps)
        } else {
            format!("{} fps", self.theater.fps)
        };
        row.child(self.volume(p, cx)).child(text(p, size)).child(
            div()
                .id("film-quality")
                .flex_none()
                .px(px(10.))
                .py(px(6.))
                .rounded(px(9.))
                .cursor_pointer()
                .hover(|s| s.bg(gpui_kit::white().opacity(0.12)))
                .text_size(px(12.5))
                .font_weight(FontWeight::BOLD)
                .relative()
                .child(crate::popover::anchor("film-quality"))
                .on_click(cx.listener(|this, _, window, cx| this.open_pop(Pop::Quality, "film-quality", window, cx)))
                .child(quality),
        )
    }

    /// The films' volume: a mute button and a slider, apart from voices.
    fn volume(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let level = self.film_volume.read(cx).value().start();
        let glyph = if level > 0. { "volume" } else { "volume-off" };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(button(p, "film-mute", glyph).on_click(cx.listener(move |this, _, window, cx| {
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
            })))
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
