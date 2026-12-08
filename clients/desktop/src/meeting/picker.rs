//! The emoji picker: every emoji (emoji.rs) in Unicode's groups, a tab for
//! each group and a search by name, for a reaction on a chat message or
//! for the message being written. Only the rows in view are drawn.

use std::ops::Range;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, ElementId, FontWeight, ScrollStrategy, SharedString, Window, div, px, uniform_list,
};

use super::{EmojiFor, MeetingView, Pop};
use crate::emoji::{Emoji, GROUPS, matching};
use crate::palette::{Palette, palette};
use crate::ui::{label, menu_panel, text_box};

pub const PICKER_W: f32 = 360.;
const PER_ROW: usize = 8;
const ROW_H: f32 = 40.;
/// An emoji's cell: the row's width, inside the panel's padding, shared.
const CELL: f32 = (PICKER_W - 20.) / PER_ROW as f32;

/// A line of the picker: a group's heading, or up to eight emoji.
enum Row {
    Head(&'static str),
    Line(Vec<&'static Emoji>),
}

/// The picker's lines for `query`: by group with headings, or the matches
/// alone.
fn rows(query: &str) -> Vec<Row> {
    let found = matching(query);
    let mut rows = Vec::new();
    if !query.trim().is_empty() {
        rows.extend(found.chunks(PER_ROW).map(|c| Row::Line(c.to_vec())));
        return rows;
    }
    for (group, _) in GROUPS {
        let members: Vec<&Emoji> = found.iter().copied().filter(|e| e.group == group).collect();
        rows.push(Row::Head(group));
        rows.extend(members.chunks(PER_ROW).map(|c| Row::Line(c.to_vec())));
    }
    rows
}

fn key(what: &str, n: impl std::fmt::Display) -> ElementId {
    ElementId::Name(SharedString::from(format!("picker-{what}-{n}")))
}

impl MeetingView {
    /// Opens the picker for `target`: under `anchor` when a button opened
    /// it, else where the menu that opened it was.
    pub fn open_picker(&mut self, target: EmojiFor, anchor: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search emoji"));
        self.pop_sub = Some(cx.subscribe_in(&search, window, |_, _, ev: &InputEvent, _, cx| {
            if let InputEvent::Change = ev {
                cx.notify();
            }
        }));
        search.update(cx, |i, cx| i.focus(window, cx));
        self.emoji_search = Some(search);
        self.emoji_scroll = Default::default();
        match anchor {
            Some(key) => self.open_pop(Pop::Emoji(target), key, window, cx),
            None => self.swap_pop(Pop::Emoji(target), cx),
        }
    }

    fn emoji_query(&self, cx: &gpui_kit::App) -> String {
        self.emoji_search.as_ref().map(|s| s.read(cx).value().to_string()).unwrap_or_default()
    }

    /// Puts `emoji` where the picker was opened for.
    fn pick(&mut self, emoji: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((Pop::Emoji(target), _)) = self.pop.clone() else { return };
        self.close_pop(cx);
        match target {
            EmojiFor::Message(id) => self.react_to_message(id, emoji, cx),
            EmojiFor::Composer => self.type_emoji(emoji, window, cx),
        }
    }

    fn row(&self, p: &Palette, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        match row {
            Row::Head(group) => {
                div().h(px(ROW_H)).flex().items_end().pb(px(6.)).px(px(6.)).child(label(p, *group)).into_any_element()
            }
            Row::Line(line) => crate::assets::emoji_fallback(div())
                .h(px(ROW_H))
                .flex()
                .children(line.iter().map(|e| {
                    let emoji = e.emoji;
                    div()
                        .id(key("e", emoji))
                        .w(px(CELL))
                        .h(px(ROW_H))
                        .flex_none()
                        .rounded(px(8.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(24.))
                        .hover(|s| s.bg(p.hover))
                        .on_click(cx.listener(move |this, _, window, cx| this.pick(emoji, window, cx)))
                        .child(emoji)
                }))
                .into_any_element(),
        }
    }

    /// A tab per group, which scrolls to its heading.
    fn tabs(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let starts: Vec<usize> =
            rows("").iter().enumerate().filter(|(_, r)| matches!(r, Row::Head(_))).map(|(i, _)| i).collect();
        crate::assets::emoji_fallback(div()).flex().justify_between().children(GROUPS.iter().zip(starts).map(
            |((group, face), start)| {
                div()
                    .id(key("tab", group))
                    .size(px(34.))
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(19.))
                    .hover(|s| s.bg(p.hover))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(search) = &this.emoji_search {
                            search.update(cx, |i, cx| i.set_value("", window, cx));
                        }
                        this.emoji_scroll.scroll_to_item(start, ScrollStrategy::Top);
                        cx.notify();
                    }))
                    .child(*face)
            },
        ))
    }

    pub fn picker(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(search) = &self.emoji_search else { return menu_panel(p, PICKER_W) };
        let query = self.emoji_query(cx);
        let count = rows(&query).len();
        let list = uniform_list(
            "picker-rows",
            count,
            cx.processor(move |this, range: Range<usize>, _window, cx| {
                let (p, all) = (palette(cx), rows(&this.emoji_query(cx)));
                range.filter_map(|i| all.get(i)).map(|row| this.row(&p, row, cx)).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.emoji_scroll)
        .h(px(ROW_H * 7.5));
        let body = if count == 0 {
            div()
                .h(px(ROW_H * 7.5))
                .flex()
                .items_center()
                .justify_center()
                .text_color(p.faint)
                .text_size(px(13.5))
                .child("No emoji found")
        } else {
            div().child(list)
        };
        menu_panel(p, PICKER_W)
            .p(px(10.))
            .gap(px(8.))
            .child(text_box(p, search))
            .when(query.trim().is_empty(), |d| d.child(self.tabs(p, cx)))
            .child(body.font_weight(FontWeight::NORMAL))
    }
}
