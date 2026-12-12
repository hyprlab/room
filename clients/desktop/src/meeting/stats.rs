//! Connection statistics, in a dialog as the web app's (m-stats.js): what
//! this computer sends, what it receives, and each person's connection and
//! camera, looked at again every two seconds while it is open.

use std::time::Instant;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, FontWeight, div, px};
use room_core::stats::{Snapshot, kbps};

use super::MeetingView;
use super::dialogs::Dialog;
use crate::palette::Palette;
use crate::ui::label;

/// The two last looks, to tell rates from counts.
#[derive(Default)]
pub struct StatsUi {
    before: Option<Snapshot>,
    now: Option<Snapshot>,
    asked: Option<Instant>,
}

fn ms(seconds: Option<f64>) -> String {
    seconds.map_or("–".into(), |s| format!("{} ms", (s * 1000.).round()))
}

fn quality_word(q: u8) -> &'static str {
    match q {
        3 => "Excellent",
        2 => "Good",
        1 => "Poor",
        _ => "Lost",
    }
}

impl MeetingView {
    pub fn open_stats(&mut self, cx: &mut Context<Self>) {
        self.stats = StatsUi::default();
        self.open_dialog(Dialog::Stats, cx);
        self.look_again(cx);
    }

    /// Every second: another look every two while the dialog is open.
    pub fn stats_second(&mut self, cx: &mut Context<Self>) {
        let due = self.stats.asked.is_none_or(|at| at.elapsed().as_secs_f32() >= 1.9);
        if self.dialog == Some(Dialog::Stats) && due {
            self.look_again(cx);
        }
    }

    fn look_again(&mut self, cx: &mut Context<Self>) {
        let Some(call) = self.call.clone() else { return };
        self.stats.asked = Some(Instant::now());
        cx.spawn(async move |this, cx| {
            let snap = room_core::rt::io(async move { call.snapshot().await }).await;
            let _ = this.update(cx, |this, cx| {
                this.stats.before = this.stats.now.take();
                this.stats.now = Some(snap);
                cx.notify();
            });
        })
        .detach();
    }

    fn sending_rows(&self, now: &Snapshot, before: &Snapshot, secs: f64) -> Vec<(String, String)> {
        let rate = |b: Option<u64>, n: Option<u64>| kbps(b.unwrap_or(0), n.unwrap_or(0), secs);
        let mut rows = Vec::new();
        if now.camera_on {
            let top = now.layers.first();
            rows.push((
                "Video".into(),
                top.map_or("Starting".into(), |l| format!("{}×{}, {} fps", l.0, l.1, l.2.round())),
            ));
            let sum = |s: &Snapshot| s.layers.iter().map(|l| l.3).sum::<u64>();
            rows.push(("Video bitrate".into(), kbps(sum(before), sum(now), secs)));
            rows.push(("Codec".into(), if now.codec.is_empty() { "–".into() } else { now.codec.clone() }));
            let sizes: Vec<String> = now.layers.iter().map(|l| format!("{}×{}", l.0, l.1)).collect();
            rows.push(("Layers sent".into(), if sizes.is_empty() { "–".into() } else { sizes.join(", ") }));
        } else {
            rows.push(("Video".into(), "Off".into()));
        }
        rows.push((
            "Audio".into(),
            if now.mic_bytes.is_some() { rate(before.mic_bytes, now.mic_bytes) } else { "Muted".into() },
        ));
        if now.screen_bytes.is_some() {
            rows.push(("Screen".into(), rate(before.screen_bytes, now.screen_bytes)));
        }
        let total = now.packets_sent as i64 + now.packets_lost;
        let loss = if now.packets_sent > 0 {
            format!("{:.1}%", 100. * now.packets_lost as f64 / total as f64)
        } else {
            "–".into()
        };
        rows.push(("Round trip".into(), ms(now.round_trip)));
        rows.push(("Packet loss".into(), loss));
        rows.push(("Jitter".into(), ms(now.jitter)));
        rows
    }

    fn stats_section(p: &Palette, title: &str, rows: Vec<Vec<String>>) -> Div {
        div().flex().flex_col().gap(px(2.)).child(label(p, title.to_owned()).pt(px(8.)).pb(px(4.))).children(
            rows.into_iter().map(|cells| {
                div().flex().gap(px(12.)).py(px(3.)).text_size(px(13.5)).children(cells.into_iter().enumerate().map(
                    |(i, c)| {
                        let cell = div().flex_1().min_w_0();
                        if i == 0 {
                            cell.text_color(p.muted).child(c)
                        } else {
                            cell.font_weight(FontWeight::MEDIUM).child(c)
                        }
                    },
                ))
            }),
        )
    }

    pub fn stats_dialog(&self, p: &Palette) -> Div {
        let Some(now) = &self.stats.now else {
            return Self::stats_section(p, "Sending", vec![vec![String::new(), "Measuring…".into()]]);
        };
        let before = self.stats.before.clone().unwrap_or_default();
        let secs = match (before.at, now.at) {
            (Some(b), Some(n)) => n.duration_since(b).as_secs_f64(),
            _ => 0.,
        };
        let sending = self.sending_rows(now, &before, secs).into_iter().map(|(k, v)| vec![k, v]).collect();
        let receiving = vec![
            vec!["Video streams".into(), now.streams.to_string()],
            vec!["Total received".into(), kbps(before.received, now.received, secs)],
        ];
        let people: Vec<Vec<String>> = self
            .people
            .iter()
            .filter(|x| !x.local)
            .map(|x| {
                let size = now.cameras.get(&x.identity).map_or("–".into(), |s| format!("{}×{}", s.0, s.1));
                vec![x.name.clone(), quality_word(x.quality).into(), size]
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .child(Self::stats_section(p, "Sending", sending))
            .child(Self::stats_section(p, "Receiving", receiving))
            .when(!people.is_empty(), |d| d.child(Self::stats_section(p, "People: connection and camera", people)))
    }
}
