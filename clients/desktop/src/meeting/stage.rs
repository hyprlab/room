//! The stage, as Zoom and the web app (m-stage.js, m-tiles.js) lay it out:
//! a shared screen large with the cameras beside it; or Gallery, everyone
//! in tiles as large as fit, 25 a page; or Speaker, whoever speaks large
//! and the rest in a strip above.

use gpui_kit::prelude::*;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, ClickEvent, Context, Div, ElementId, FontWeight, ImageSource, ObjectFit, RenderImage, SharedString,
    Stateful, div, img, px,
};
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
    /// Whether `person` may be seen: Hide self view (unless I'm alone),
    /// Hide non-video participants, and focus mode, where only the hosts
    /// and the spotlight show to anyone but a host (the web's m-order.js).
    fn visible(&self, person: &Person) -> bool {
        if person.local {
            return !(self.hide_self && self.people.len() > 1);
        }
        if self.hide_no_video && person.camera.is_none() {
            return false;
        }
        if self.meta.on("focus_mode")
            && !self.is_host()
            && !matches!(self.meta.role(&person.identity), "host" | "cohost")
        {
            return self.meta.spotlight().contains(&person.identity);
        }
        true
    }

    /// Who gets a tile, in the web app's gallery order: the spotlight,
    /// my pins, me, cameras on, cameras off, each as they came; and the
    /// people who spoke lately kept on the first page.
    pub fn tiles(&self) -> Vec<&Person> {
        let spotlight = self.meta.spotlight();
        let rank = |p: &&Person| {
            let spot = spotlight.iter().position(|s| *s == p.identity);
            let pin = self.pins.iter().position(|s| *s == p.identity).map(|i| 100 + i);
            let rest = if p.local {
                200
            } else if p.camera.is_some() {
                300
            } else {
                400
            };
            (spot.or(pin).unwrap_or(rest), p.joined_at)
        };
        let mut tiles: Vec<&Person> = self.people.iter().filter(|p| self.visible(p)).collect();
        tiles.sort_by_key(rank);
        let per = self.choices.per_page.max(2);
        for (k, id) in self.recent.iter().take(per - 1).enumerate() {
            let slot = per - 1 - k;
            if let Some(at) = tiles.iter().position(|t| t.identity == *id).filter(|at| *at >= per && slot > 0) {
                let moved = tiles.remove(at);
                tiles.insert(slot.min(tiles.len()), moved);
            }
        }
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
    /// Someone's face: their profile picture when they have one, else
    /// their initials, `size` across.
    pub fn face(&self, person: &Person, size: f32) -> gpui_kit::AnyElement {
        if person.attrs.avatar.is_empty() {
            return avatar(&person.name, size).into_any_element();
        }
        let url = self.target.server.absolute(&person.attrs.avatar);
        img(url).size(px(size)).flex_none().rounded_full().object_fit(ObjectFit::Cover).into_any_element()
    }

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

    /// The badges at a tile's top left, as the web app's: a raised hand,
    /// feedback, and the spotlight or my pin.
    fn badges(&self, p: &Palette, person: &Person) -> Div {
        let chip = || {
            div()
                .min_w(px(28.))
                .h(px(28.))
                .px(px(6.))
                .rounded(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui_kit::black().opacity(0.62))
        };
        let feedback = room_core::protocol::FEEDBACK.iter().find(|(v, ..)| *v == person.attrs.feedback);
        let lit = self.meta.spotlight().contains(&person.identity);
        let mark = if lit {
            Some("spotlight")
        } else if self.pins.contains(&person.identity) {
            Some("pin")
        } else {
            None
        };
        crate::assets::emoji_fallback(div())
            .absolute()
            .top(px(6.))
            .left(px(6.))
            .flex()
            .gap(px(4.))
            .when(!person.attrs.hand.is_empty(), |d| {
                d.child(chip().bg(p.accent).child(icon("hand", 16., p.accent_ink)))
            })
            .children(feedback.map(|(_, e, _)| chip().text_size(px(16.)).child(*e)))
            .children(mark.map(|m| chip().child(icon(m, 16., gpui_kit::white()))))
    }

    /// The name at a tile's foot: a muted microphone, a crown for a host,
    /// and the name ("(you)" for me) unless names are hidden.
    fn name_plate(&self, p: &Palette, person: &Person, w: f32, small: bool) -> Div {
        let host = matches!(self.meta.role(&person.identity), "host" | "cohost");
        let me = if person.local { " (you)" } else { "" };
        div()
            .absolute()
            .left(px(6.))
            .bottom(px(6.))
            .max_w(px(w - 12.))
            .flex()
            .items_center()
            .gap(px(5.))
            .pl(px(6.))
            .pr(px(8.))
            .py(px(3.))
            .rounded(px(6.))
            .bg(gpui_kit::black().opacity(0.62))
            .text_color(gpui_kit::white())
            .text_size(px(if small { 11. } else { 12.5 }))
            .font_weight(FontWeight::SEMIBOLD)
            .when(!person.mic_on, |d| d.child(icon("mic-off", 14., p.live)))
            .when(host, |d| d.child(icon("crown", 14., p.accent)))
            .when(self.choices.show_names, |d| d.child(div().truncate().child(format!("{}{me}", person.name))))
    }

    pub fn tile(&self, p: &Palette, person: &Person, w: f32, h: f32, cx: &Context<Self>) -> Stateful<Div> {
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
                .child(self.face(person, (h * 0.6).min(96.)))
                .into_any_element(),
        };
        let reaction = self.reactions.get(&person.identity).map(|(emoji, _)| {
            crate::assets::emoji_fallback(div())
                .absolute()
                .top(px(8.))
                .right(px(44.))
                .text_size(px(30.))
                .child(SharedString::from(emoji.clone()))
        });
        // How the connection is: shown when it isn't excellent.
        let quality = match person.quality {
            2 => Some(p.accent),
            1 => Some(p.live),
            _ => None,
        };
        let group = SharedString::from(format!("tile-{}", person.identity));
        let key = format!("tm-{}", person.identity);
        let who = person.identity.clone();
        let menu = div()
            .id(ElementId::Name(SharedString::from(key.clone())))
            .absolute()
            .top(px(6.))
            .right(px(6.))
            .size(px(30.))
            .rounded(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui_kit::black().opacity(0.62))
            .opacity(0.)
            .group_hover(group.clone(), |s| s.opacity(1.))
            .child(crate::popover::anchor(key.clone()))
            .on_click(cx.listener(move |this, _, window, cx| this.open_pop(Pop::Person(who.clone()), &key, window, cx)))
            .child(icon("more", 16., gpui_kit::white()));
        let pin = person.identity.clone();
        let id = ElementId::Name(SharedString::from(format!("tile-{}", person.identity)));
        self.with_menu(div().id(id), Pop::Person(person.identity.clone()), cx)
            .group(group)
            .w(px(w))
            .h(px(h))
            .flex_none()
            .relative()
            .rounded(px(10.))
            .overflow_hidden()
            .bg(p.tile)
            .border_2()
            .border_color(if person.speaking { p.accent } else { p.tile_line })
            .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                if ev.click_count() == 2 {
                    this.toggle_pin(&pin, cx);
                }
            }))
            .child(face)
            .child(self.badges(p, person))
            .child(self.name_plate(p, person, w, small))
            .children(quality.map(|c| div().absolute().right(px(8.)).bottom(px(8.)).child(icon("signal", 15., c))))
            .child(menu)
            .children(reaction)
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

    /// Who shares a screen now: the others whose screens come in, and me
    /// when I share mine, by identity and name, in the order they began.
    pub fn shares(&self) -> Vec<(String, String)> {
        let mut list: Vec<(String, String)> = self
            .people
            .iter()
            .filter(|p| p.screen.is_some() && !p.local)
            .map(|p| (p.identity.clone(), p.name.clone()))
            .collect();
        if self.call.as_ref().is_some_and(|c| c.sharing()) {
            list.push((self.me.clone(), "You".into()));
        }
        list
    }

    /// My own screen while I share it, as the web app's note: a screen
    /// showing itself would recede forever.
    fn my_share_card(&self, p: &Palette, cx: &Context<Self>) -> AnyElement {
        let card = div()
            .w(px(420.))
            .max_w_full()
            .px(px(28.))
            .py(px(36.))
            .rounded(px(20.))
            .bg(p.surface)
            .border_1()
            .border_color(p.line)
            .flex()
            .flex_col()
            .items_center()
            .gap(px(14.))
            .child(div().text_size(px(22.)).font_weight(FontWeight::EXTRA_BOLD).child("You are sharing your screen"))
            .child(div().text_size(px(13.)).text_color(p.faint).child("Everyone in the meeting can see it."))
            .child(
                crate::ui::primary(p, "stop-my-share", "Stop sharing", false)
                    .bg(p.leave)
                    .text_color(gpui_kit::white())
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_share(cx))),
            );
        div().size_full().flex().items_center().justify_center().child(card).into_any_element()
    }

    fn share_view(&self, p: &Palette, w: f32, h: f32, cx: &mut Context<Self>) -> Div {
        let shares = self.shares();
        let chosen = self.chosen_share.clone().filter(|c| shares.iter().any(|s| &s.0 == c));
        let (id, _) = chosen
            .and_then(|c| shares.iter().find(|s| s.0 == c).cloned())
            .or_else(|| shares.last().cloned())
            .unwrap_or_default();
        let sharer = self.people.iter().find(|x| x.identity == id && !x.local);
        let side_w = if w > 900. { 220. } else { 0. };
        let screen_w = if side_w > 0. { w - side_w - GAP } else { w };
        let tabs_h = if shares.len() > 1 { 38. } else { 0. };
        let frame_h = h - tabs_h;
        // Marks over someone's screen lie exactly on its picture.
        let mut marks = None;
        let screen: AnyElement = match sharer {
            _ if self.board_shown() => self.board_view(p, screen_w, h, cx).into_any_element(),
            None => self.my_share_card(p, cx),
            Some(s) => match self.image(&format!("{}:screen", s.identity)) {
                Some(image) => {
                    let size = image.size(0);
                    let (iw, ih) = (size.width.0.max(1) as f32, size.height.0.max(1) as f32);
                    let scale = (screen_w / iw).min(frame_h / ih);
                    let (dw, dh) = (iw * scale, ih * scale);
                    if s.film.is_none() {
                        marks =
                            self.marks_layer(p, &s.identity, ((screen_w - dw) / 2., (frame_h - dh) / 2., dw, dh), cx);
                    }
                    fitted(image, screen_w, frame_h)
                }
                None => self.waiting_for_picture(p),
            },
        };
        let sharer = sharer.filter(|_| !self.board_shown());
        let label = sharer.map(|s| {
            let words = match &s.film {
                Some(title) => format!("Now showing: {title}"),
                None => format!("{}'s screen", s.name),
            };
            div().absolute().top(px(10.)).left_0().right_0().flex().justify_center().child(
                div()
                    .px(px(12.))
                    .py(px(5.))
                    .rounded_full()
                    .bg(gpui_kit::black().opacity(0.7))
                    .text_color(gpui_kit::white())
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(words),
            )
        });
        // Several shares at once: a tab for each, as on the web.
        let tabs = (shares.len() > 1).then(|| {
            div().h(px(tabs_h)).flex().items_center().gap(px(6.)).px(px(6.)).children(shares.iter().map(
                |(who, name)| {
                    let on = *who == id;
                    let pick = who.clone();
                    div()
                        .id(ElementId::Name(SharedString::from(format!("share-tab-{who}"))))
                        .px(px(12.))
                        .py(px(5.))
                        .rounded_full()
                        .bg(if on { p.accent } else { gpui_kit::white().opacity(0.08) })
                        .text_color(if on { p.accent_ink } else { p.muted })
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.chosen_share = Some(pick.clone());
                            cx.notify();
                        }))
                        .child(name.clone())
                },
            ))
        });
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
                div().flex_1().min_w_0().h_full().flex().flex_col().children(tabs).child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .relative()
                        .rounded(px(10.))
                        .overflow_hidden()
                        .bg(gpui_kit::black())
                        .child(screen)
                        .children(label)
                        .children(marks),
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
        let sharing = (self.board_shown() && !theater) || (!self.is_theater() && !self.shares().is_empty());
        let body = match (sharing, self.view) {
            _ if theater => self.theater_stage(p, iw, ih, cx),
            (true, _) => self.share_view(p, iw, ih, cx),
            (false, View::Speaker) => self.speaker_view(p, iw, ih, cx),
            (false, View::Gallery) => self.gallery(p, iw, ih, cx),
        };
        let pages = self.pages();
        let arrow = |id: &'static str, glyph: &'static str, left: bool| {
            div()
                .id(id)
                .absolute()
                .top(px(h / 2. - 32.))
                .when(left, |d| d.left(px(8.)))
                .when(!left, |d| d.right(px(8.)))
                .w(px(40.))
                .h(px(64.))
                .rounded(px(10.))
                .bg(gpui_kit::rgba(0x1E1E1ED9))
                .flex()
                .items_center()
                .justify_center()
                .child(icon(glyph, 22., gpui_kit::white()))
        };
        let gallery_pages = !theater && !sharing && self.view == View::Gallery && pages > 1;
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
            .when(gallery_pages, |d| {
                d.child(
                    div().absolute().bottom(px(8.)).left_0().right_0().flex().justify_center().child(
                        div()
                            .px(px(10.))
                            .py(px(2.))
                            .rounded_full()
                            .bg(gpui_kit::black().opacity(0.6))
                            .text_size(px(12.))
                            .text_color(p.muted)
                            .child(format!("{} / {pages}", self.page.min(pages - 1) + 1)),
                    ),
                )
            })
            .children(self.captions_view(w))
            .children(self.banner_view(p, cx))
            .children(self.toasts(p, cx))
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
