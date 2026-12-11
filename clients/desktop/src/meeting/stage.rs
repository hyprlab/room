//! The stage, as Zoom and the web app (m-stage.js, m-tiles.js) lay it out:
//! a shared screen large with the cameras beside it; or Gallery, everyone
//! in tiles as large as fit, 25 a page; or Speaker, whoever speaks large
//! and the rest in a strip above.

use gpui_kit::prelude::*;
use std::sync::Arc;

use gpui_kit::{AnyElement, Context, Div, FontWeight, ImageSource, ObjectFit, RenderImage, SharedString, div, img, px};
use room_core::call::Person;

use super::{MeetingView, Pop, View};
use crate::palette::Palette;
use crate::ui::{avatar, icon};

const GAP: f32 = 8.;

/// A picture as large as fits in `w` by `h` at its own shape, centered, the
/// rest black (letterboxed). Sized here, not left to the layout: GPUI gives
/// an image its own aspect ratio, so one stretched to its box's width grew
/// taller than the box and lost its foot.
pub fn fitted(image: Arc<RenderImage>, w: f32, h: f32) -> AnyElement {
    let size = image.size(0);
    let (iw, ih) = (size.width.0.max(1) as f32, size.height.0.max(1) as f32);
    let scale = (w / iw).min(h / ih).max(0.);
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(img(ImageSource::Render(image)).flex_none().w(px(iw * scale)).h(px(ih * scale)))
        .into_any_element()
}

/// The tile size for `n` tiles in `w` by `h`: the columns that make them
/// largest at 16:9.
pub fn fit(n: usize, w: f32, h: f32) -> (usize, f32, f32) {
    let n = n.max(1);
    let mut best = (1, 0., 0.);
    for cols in 1..=n {
        let rows = n.div_ceil(cols);
        let tw =
            ((w - GAP * (cols - 1) as f32) / cols as f32).min((h - GAP * (rows - 1) as f32) / rows as f32 * 16. / 9.);
        if tw > best.1 {
            best = (cols, tw, tw * 9. / 16.);
        }
    }
    best
}

impl MeetingView {
    /// Who gets a tile, after Hide self view and Hide non-video participants:
    /// the spotlight first, then whoever I pinned, then the rest as they came.
    pub fn tiles(&self) -> Vec<&Person> {
        let spotlight = self.meta.spotlight();
        let rank = |p: &&Person| {
            let spot = spotlight.iter().position(|s| *s == p.identity);
            spot.or_else(|| self.pins.iter().position(|s| *s == p.identity).map(|i| 100 + i)).unwrap_or(1000)
        };
        let mut tiles: Vec<&Person> = self
            .people
            .iter()
            .filter(|p| !(p.local && self.hide_self && self.people.len() > 1))
            .filter(|p| !self.hide_no_video || p.camera.is_some() || p.local)
            .collect();
        tiles.sort_by_key(rank);
        tiles
    }

    /// Pins `identity` on this screen only, first, or unpins it, as the web
    /// app does (m-layout.js): up to nine, and the first pin in Gallery
    /// turns it to Speaker, where the pinned show large.
    pub fn toggle_pin(&mut self, identity: &str, cx: &mut Context<Self>) {
        match self.pins.iter().position(|s| s == identity) {
            Some(at) => {
                self.pins.remove(at);
            }
            None => {
                self.pins.insert(0, identity.to_owned());
                self.pins.truncate(9);
                if self.pins.len() == 1 && self.view == View::Gallery {
                    self.view = View::Speaker;
                }
            }
        }
        self.want_cameras();
        cx.notify();
    }

    pub fn page_of<'a>(&self, tiles: &[&'a Person]) -> Vec<&'a Person> {
        let pages = tiles.len().div_ceil(self.choices.per_page).max(1);
        let page = self.page.min(pages - 1);
        let per = self.choices.per_page;
        tiles.iter().skip(page * per).take(per).copied().collect()
    }

    pub fn pages(&self) -> usize {
        self.tiles().len().div_ceil(self.choices.per_page).max(1)
    }

    /// Someone sharing their screen, spotlighted first.
    pub fn sharer(&self) -> Option<&Person> {
        self.people.iter().find(|p| p.screen.is_some())
    }

    /// Who Speaker view shows large: the spotlight, else my pin, else who spoke last,
    /// else the first other person, else me.
    pub fn speaker(&self) -> Option<&Person> {
        let find = |id: &str| self.people.iter().find(|p| p.identity == id);
        self.meta
            .spotlight()
            .first()
            .and_then(|id| find(id))
            .or_else(|| self.pins.first().and_then(|id| find(id)))
            .or_else(|| self.last_speaker.as_deref().and_then(find))
            .or_else(|| self.people.iter().find(|p| !p.local))
            .or_else(|| self.people.first())
    }

    pub fn tile(&self, p: &Palette, person: &Person, w: f32, h: f32, cx: &Context<Self>) -> Div {
        let small = h < 140.;
        let picture = person.camera.as_ref().and_then(|_| self.image(&format!("{}:cam", person.identity)));
        let face: AnyElement = match picture {
            Some(image) => img(ImageSource::Render(image))
                .w(px(w - 4.))
                .h(px(h - 4.))
                .rounded(px(8.))
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(avatar(&person.name, (h * 0.36).clamp(28., 110.)))
                .into_any_element(),
        };
        let host = match self.meta.role(&person.identity) {
            "host" => " (Host)",
            "cohost" => " (Co-host)",
            _ => "",
        };
        let me = if person.local { " (me)" } else { "" };
        let plate = div()
            .absolute()
            .left(px(6.))
            .bottom(px(6.))
            .max_w(px(w - 12.))
            .flex()
            .items_center()
            .gap(px(5.))
            .px(px(7.))
            .py(px(3.))
            .rounded(px(6.))
            .bg(gpui_kit::black().opacity(0.6))
            .text_color(gpui_kit::white())
            .text_size(px(if small { 11. } else { 12.5 }))
            .when(self.pins.contains(&person.identity), |d| d.child(icon("pin", 12., gpui_kit::white())))
            .when(!person.mic_on, |d| d.child(icon("mic-off", 13., p.live)))
            .child(div().truncate().child(format!("{}{host}{me}", person.name)));
        let hand = (!person.attrs.hand.is_empty()).then(|| {
            div().absolute().top(px(6.)).left(px(6.)).px(px(6.)).py(px(4.)).rounded(px(6.)).bg(p.accent).child(icon(
                "hand",
                16.,
                p.accent_ink,
            ))
        });
        let reaction = self.reactions.get(&person.identity).map(|(emoji, _)| {
            crate::assets::emoji_fallback(div())
                .absolute()
                .top(px(6.))
                .right(px(8.))
                .text_size(px(if small { 22. } else { 34. }))
                .child(SharedString::from(emoji.clone()))
        });
        let feedback =
            room_core::protocol::FEEDBACK.iter().find(|(v, ..)| *v == person.attrs.feedback).map(|(_, e, _)| {
                crate::assets::emoji_fallback(div()).absolute().top(px(6.)).right(px(8.)).text_size(px(20.)).child(*e)
            });
        self.with_menu(div(), Pop::Person(person.identity.clone()), cx)
            .w(px(w))
            .h(px(h))
            .flex_none()
            .relative()
            .rounded(px(10.))
            .overflow_hidden()
            .bg(p.tile)
            .border_2()
            .border_color(if person.speaking { p.accent } else { p.tile_line })
            .child(face)
            .when(self.choices.show_names || !person.mic_on, |d| d.child(plate))
            .children(hand)
            .children(reaction.or(feedback))
    }

    fn gallery(&self, p: &Palette, w: f32, h: f32, cx: &Context<Self>) -> Div {
        let tiles = self.tiles();
        let page = self.page_of(&tiles);
        let (cols, tw, th) = fit(page.len(), w, h);
        let rows: Vec<Div> = page
            .chunks(cols)
            .map(|row| {
                div()
                    .flex()
                    .justify_center()
                    .gap(px(GAP))
                    .children(row.iter().map(|person| self.tile(p, person, tw, th, cx)))
            })
            .collect();
        div().size_full().flex().flex_col().justify_center().gap(px(GAP)).children(rows)
    }

    fn speaker_view(&self, p: &Palette, w: f32, h: f32, cx: &Context<Self>) -> Div {
        let main = self.speaker();
        let others: Vec<&Person> = self
            .tiles()
            .into_iter()
            .filter(|t| Some(t.identity.as_str()) != main.map(|m| m.identity.as_str()))
            .collect();
        let strip_h = if others.is_empty() { 0. } else { 96. };
        let fits = ((w + GAP) / (strip_h * 16. / 9. + GAP)).floor().max(1.) as usize;
        let strip = div()
            .flex()
            .justify_center()
            .gap(px(GAP))
            .children(others.iter().take(fits).map(|t| self.tile(p, t, strip_h * 16. / 9., strip_h, cx)));
        let (mw, mh) = {
            let room_h = h - strip_h - if strip_h > 0. { GAP } else { 0. };
            let mw = w.min(room_h * 16. / 9.);
            (mw, mw * 9. / 16.)
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(GAP))
            .when(strip_h > 0., |d| d.child(strip))
            .child(div().flex_1().flex().items_center().children(main.map(|m| self.tile(p, m, mw, mh, cx))))
    }

    fn share_view(&self, p: &Palette, sharer: &Person, w: f32, h: f32, cx: &Context<Self>) -> Div {
        let picture = self.image(&format!("{}:screen", sharer.identity));
        let side_w = if w > 900. { 220. } else { 0. };
        let screen_w = if side_w > 0. { w - side_w - GAP } else { w };
        let screen: AnyElement = match picture {
            Some(image) => fitted(image, screen_w, h),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(p.faint)
                .child("Loading the shared screen…")
                .into_any_element(),
        };
        let side = div().w(px(side_w)).flex_none().flex().flex_col().gap(px(GAP)).children(
            self.tiles()
                .into_iter()
                .take(((h + GAP) / (side_w * 9. / 16. + GAP)).max(1.) as usize)
                .map(|t| self.tile(p, t, side_w, side_w * 9. / 16., cx)),
        );
        div()
            .size_full()
            .flex()
            .gap(px(GAP))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .relative()
                    .rounded(px(10.))
                    .overflow_hidden()
                    .bg(gpui_kit::black())
                    .child(screen)
                    .child(
                        div()
                            .absolute()
                            .top(px(8.))
                            .left(px(8.))
                            .px(px(8.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .bg(gpui_kit::black().opacity(0.6))
                            .text_color(gpui_kit::white())
                            .text_size(px(12.5))
                            .child(format!("{} is sharing", sharer.name)),
                    ),
            )
            .when(side_w > 0., |d| d.child(side))
    }

    /// The stage, `w` by `h`, with page arrows when Gallery has pages.
    pub fn stage(&self, p: &Palette, w: f32, h: f32, cx: &mut Context<Self>) -> Div {
        let pad = 12.;
        let (iw, ih) = (w - 2. * pad, h - 2. * pad);
        // A theater's full screen shows everyone here in place of the film.
        let theater = self.is_theater() && self.cinema_shows().is_none();
        let sharer = self.sharer().filter(|_| !self.is_theater());
        let body = match (sharer, self.view) {
            _ if theater => self.theater_stage(p, iw, ih, cx),
            (Some(sharer), _) => self.share_view(p, sharer, iw, ih, cx),
            (None, View::Speaker) => self.speaker_view(p, iw, ih, cx),
            (None, View::Gallery) => self.gallery(p, iw, ih, cx),
        };
        let pages = self.pages();
        let arrow = |id: &'static str, glyph: &'static str, left: bool| {
            div()
                .id(id)
                .absolute()
                .top(px(h / 2. - 22.))
                .when(left, |d| d.left(px(6.)))
                .when(!left, |d| d.right(px(6.)))
                .size(px(44.))
                .rounded_full()
                .bg(gpui_kit::black().opacity(0.55))
                .flex()
                .items_center()
                .justify_center()
                .child(icon(glyph, 22., gpui_kit::white()))
        };
        let gallery_pages = !theater && sharer.is_none() && self.view == View::Gallery && pages > 1;
        self.with_menu(div(), Pop::Stage, cx)
            .relative()
            .w(px(w))
            .h(px(h))
            .p(px(pad))
            .child(body)
            .when(gallery_pages && self.page > 0, |d| {
                d.child(arrow("page-prev", "back", true).on_click(cx.listener(|this, _, _, cx| {
                    this.page = this.page.saturating_sub(1);
                    this.want_cameras();
                    cx.notify();
                })))
            })
            .when(gallery_pages && self.page + 1 < pages, |d| {
                d.child(arrow("page-next", "next", false).on_click(cx.listener(|this, _, _, cx| {
                    this.page += 1;
                    this.want_cameras();
                    cx.notify();
                })))
            })
            .children(self.toasts(p))
            .children(self.ask_card(p, cx))
    }

    /// The host asked me to unmute or start my video.
    fn ask_card(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        let what = self.asked.clone()?;
        let video = what == "video";
        let (title, yes) = if video {
            ("The host asks you to start your video", "Start video")
        } else {
            ("The host asks you to unmute", "Unmute")
        };
        let card = div()
            .w(px(380.))
            .p(px(20.))
            .rounded(px(14.))
            .bg(p.surface)
            .border_1()
            .border_color(p.line_strong)
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(div().text_size(px(16.)).font_weight(FontWeight::BOLD).child(title))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(crate::ui::ghost(p, "ask-no", "Later").on_click(cx.listener(|this, _, _, cx| {
                        this.asked = None;
                        cx.notify();
                    })))
                    .child(crate::ui::primary(p, "ask-yes", yes, false).h(px(34.)).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.asked = None;
                            if video { this.toggle_camera(cx) } else { this.toggle_mic(cx) }
                        },
                    ))),
            );
        Some(div().absolute().inset_0().flex().items_center().justify_center().child(card))
    }
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn tiles_fill_the_stage() {
        assert_eq!(fit(1, 1600., 900.).0, 1);
        assert_eq!(fit(4, 1600., 900.).0, 2);
        let (cols, w, _) = fit(25, 1600., 900.);
        assert_eq!(cols, 5);
        assert!(w > 300.);
    }
}
