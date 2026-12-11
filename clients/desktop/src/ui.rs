//! Small pieces every view draws the same way, after the web app's
//! components (docs/DESIGN.md): icons, the logo, avatars, buttons, fields,
//! menus and switches.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::{
    ClickEvent, Div, ElementId, Entity, FontWeight, Hsla, SharedString, Stateful, Svg, Window, div, hsla, px, relative,
    svg,
};

use crate::palette::Palette;

/// One of Room's icons (assets/icons), in `color`.
pub fn icon(name: &str, size: f32, color: Hsla) -> Svg {
    svg().path(SharedString::from(format!("icons/{name}.svg"))).size(px(size)).flex_none().text_color(color)
}

/// The "room" wordmark, in the accent (--logo).
pub fn logo(height: f32, p: &Palette) -> Svg {
    svg().path("img/logo.svg").w(px(height * 114. / 24.)).h(px(height)).flex_none().text_color(p.accent)
}

/// A row of a sidebar (the portal's, Settings'): its icon and name, filled
/// when `on`. The caller adds the click, then `marked`.
pub fn nav_row(
    p: &Palette,
    id: impl Into<ElementId>,
    name: &str,
    text: impl Into<SharedString>,
    on: bool,
) -> Stateful<Div> {
    clickable(div().id(id), p.hover)
        .flex()
        .items_center()
        .gap(px(12.))
        .h(px(38.))
        .px(px(12.))
        .rounded(px(10.))
        .text_size(px(14.5))
        .font_weight(if on { FontWeight::BOLD } else { FontWeight::MEDIUM })
        .text_color(if on { p.ink } else { p.muted })
        .when(on, |d| d.bg(p.selected))
        .child(icon(name, 18., if on { p.ink } else { p.muted }))
        .child(text.into())
}

/// The accent bar that marks the row on screen, as on the web.
pub fn marked(p: &Palette, row: Stateful<Div>, on: bool) -> Div {
    div().relative().child(row).when(on, |d| {
        d.child(div().absolute().left(px(-8.)).top(px(10.)).w(px(3.)).h(px(18.)).rounded(px(2.)).bg(p.accent))
    })
}

/// The app's icon, as the desktop shows it.
pub fn mark(size: f32) -> gpui_kit::Img {
    gpui_kit::img("img/icon-512.png").size(px(size)).flex_none()
}

pub fn initials(name: &str) -> String {
    let parts: Vec<&str> = name.split_whitespace().collect();
    let first = parts.first().and_then(|p| p.chars().next()).unwrap_or('?');
    let last = if parts.len() > 1 { parts.last().and_then(|p| p.chars().next()) } else { None };
    first.to_uppercase().chain(last.into_iter().flat_map(char::to_uppercase)).collect()
}

/// A color of the avatar palette, the same for the same name.
pub fn hue(seed: &str) -> Hsla {
    const HUES: [f32; 10] = [262., 200., 160., 24., 330., 290., 120., 45., 185., 0.];
    let sum = seed.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    hsla(HUES[sum as usize % HUES.len()] / 360., 0.45, 0.48, 1.)
}

/// A round avatar with someone's initials.
pub fn avatar(name: &str, size: f32) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .rounded_full()
        .bg(hue(name))
        .flex()
        .items_center()
        .justify_center()
        .text_color(gpui_kit::white())
        .text_size(px(size * 0.4))
        .font_weight(FontWeight::BOLD)
        .child(initials(name))
}

/// The small capitals above a list or a field.
pub fn label(p: &Palette, text: impl Into<SharedString>) -> Div {
    div().text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(p.faint).child(text.into().to_uppercase())
}

/// A control that works: the hover background. The pointer stays the arrow, as
/// in any desktop app; only a bare text link shows the hand.
pub fn clickable(el: Stateful<Div>, hover: Hsla) -> Stateful<Div> {
    el.hover(move |s| s.bg(hover))
}

/// Says what a control does, under the pointer.
pub fn tip(el: Stateful<Div>, text: impl Into<SharedString>) -> Stateful<Div> {
    let text = text.into();
    el.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
}

/// A control the desktop app doesn't have yet, with a tooltip saying so.
pub fn unbuilt(el: Stateful<Div>) -> Stateful<Div> {
    el.opacity(0.55).tooltip(|window, cx| Tooltip::new("Not in the desktop app yet").build(window, cx))
}

pub fn text_box(p: &Palette, input: &Entity<InputState>) -> Input {
    Styled::h(Input::new(input), px(44.)).px(px(14.)).bg(p.field).rounded(px(10.)).text_size(px(15.))
}

/// A text box with its label above it.
pub fn field(p: &Palette, name: impl Into<SharedString>, input: &Entity<InputState>) -> Div {
    div().flex().flex_col().gap(px(7.)).child(label(p, name)).child(text_box(p, input))
}

/// The accent button, dimmed while it works.
pub fn primary(p: &Palette, id: impl Into<ElementId>, text: impl Into<SharedString>, busy: bool) -> Stateful<Div> {
    let text: SharedString = text.into();
    div()
        .id(id)
        .h(px(42.))
        .px(px(18.))
        .rounded(px(10.))
        .bg(p.accent)
        .when(busy, |d| d.opacity(0.65))
        .text_color(p.accent_ink)
        .font_weight(FontWeight::BOLD)
        .text_size(px(14.5))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        // Left out when empty, for a caller that adds an icon and its own
        // label: an empty first child would push them over by the gap.
        .when(!text.is_empty(), |d| d.child(text))
}

/// A button for what can't be taken back lightly, as the web app's
/// .btn--danger: red text in a faint red outline.
pub fn danger(p: &Palette, id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    let red = p.danger;
    div()
        .id(id)
        .h(px(42.))
        .px(px(18.))
        .rounded(px(10.))
        .border_1()
        .border_color(red.opacity(0.35))
        .text_color(red)
        .font_weight(FontWeight::BOLD)
        .text_size(px(14.5))
        .flex()
        .items_center()
        .justify_center()
        .hover(move |s| s.bg(red.opacity(0.1)).border_color(red))
        .child(text.into())
}

/// A checkbox with its words, as the web app's .check: a small box,
/// yellow and ticked when on.
pub fn checkbox(p: &Palette, id: impl Into<ElementId>, text: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    let mark = div()
        .size(px(15.))
        .flex_none()
        .rounded(px(3.))
        .border_1()
        .border_color(if on { p.accent } else { p.muted })
        .when(on, |d| d.bg(p.accent))
        .flex()
        .items_center()
        .justify_center()
        .when(on, |d| d.child(icon("tick", 12., p.accent_ink)));
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(9.))
        .py(px(4.))
        .text_size(px(14.))
        .text_color(p.muted)
        .cursor_pointer()
        .child(mark)
        .child(text.into())
}

/// A small outlined button, as list rows have.
pub fn ghost(p: &Palette, id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    clickable(div().id(id), p.hover)
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(11.))
        .py(px(6.))
        .rounded(px(8.))
        .border_1()
        .border_color(p.line_strong)
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.ink)
        .child(text.into())
}

/// A square button with only an icon.
pub fn icon_button(p: &Palette, id: impl Into<ElementId>, name: &str, size: f32) -> Stateful<Div> {
    clickable(div().id(id), p.hover)
        .size(px(size + 14.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .child(icon(name, size, p.muted))
}

/// A line in a menu: an icon and what it does; red where it destroys.
pub fn menu_item(
    p: &Palette,
    id: impl Into<ElementId>,
    icon_name: Option<&str>,
    text: impl Into<SharedString>,
    danger: bool,
) -> Stateful<Div> {
    let ink = if danger { p.danger } else { p.ink };
    clickable(div().id(id), p.hover)
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(10.))
        .py(px(7.))
        .rounded(px(8.))
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .children(icon_name.map(|n| icon(n, 17., if danger { p.danger } else { p.muted })))
        .child(div().flex_1().min_w_0().truncate().child(text.into()))
}

/// A menu line that is chosen or not, with a tick when it is.
pub fn menu_choice(p: &Palette, id: impl Into<ElementId>, text: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    menu_item(p, id, None, text, false).child(div().w(px(17.)).children(on.then(|| icon("tick", 17., p.accent))))
}

pub fn menu_separator(p: &Palette) -> Div {
    div().my(px(5.)).h(px(1.)).bg(p.line)
}

/// The heading of a group in a menu.
pub fn menu_heading(p: &Palette, text: impl Into<SharedString>) -> Div {
    label(p, text).px(px(10.)).pt(px(6.)).pb(px(4.))
}

/// The card a menu or popover is drawn on: no outline, as GNOME's, so its
/// arrow joins it seamlessly; the shadow sets it apart.
pub fn menu_panel(p: &Palette, width: f32) -> Div {
    div().w(px(width)).p(px(6.)).rounded(px(14.)).bg(p.surface).shadow_lg().text_color(p.ink).flex().flex_col()
}

/// A row with a switch, which `toggle` turns over.
pub fn switch(
    p: &Palette,
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    on: bool,
    toggle: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> Stateful<Div> {
    let knob = div().size(px(16.)).rounded_full().bg(if on { p.accent_ink } else { gpui_kit::white() });
    let track = div()
        .w(px(34.))
        .h(px(20.))
        .flex_none()
        .rounded_full()
        .p(px(2.))
        .flex()
        .when(on, |d| d.justify_end().bg(p.accent))
        .when(!on, |d| d.bg(p.line_strong))
        .child(knob);
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(12.))
        .py(px(6.))
        .on_click(toggle)
        .child(track)
        .child(div().text_size(px(14.)).font_weight(FontWeight::MEDIUM).child(text.into()))
}

/// A red line saying what went wrong.
pub fn error_line(p: &Palette, text: impl Into<SharedString>) -> Div {
    div()
        .px(px(12.))
        .py(px(9.))
        .rounded(px(9.))
        .bg(p.danger.opacity(0.12))
        .text_color(p.danger)
        .text_size(px(13.5))
        .child(text.into())
}

/// A line saying something went as asked, on the accent's wash.
pub fn notice_line(p: &Palette, text: impl Into<SharedString>) -> Div {
    div().px(px(12.)).py(px(9.)).rounded(px(9.)).bg(p.wash).text_size(px(13.5)).child(text.into())
}

/// A notice as GNOME's toasts: a dark round pill, shown at the top of the
/// window (the portal's and the meeting's).
pub fn toast(p: &Palette, text: impl Into<SharedString>) -> Div {
    div()
        .min_h(px(40.))
        .max_w(px(560.))
        .px(px(20.))
        .py(px(10.))
        .rounded_full()
        .bg(gpui_kit::rgb(0x3C3C40))
        .shadow_lg()
        .flex()
        .items_center()
        .text_color(p.ink)
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .child(crate::assets::emoji_fallback(div()).child(text.into()))
}

/// A count in a red pill: unread messages, people waiting.
pub fn count(p: &Palette, n: usize) -> Div {
    div()
        .min_w(px(18.))
        .h(px(18.))
        .px(px(5.))
        .rounded_full()
        .bg(p.live)
        .text_color(gpui_kit::white())
        .text_size(px(10.5))
        .font_weight(FontWeight::BOLD)
        .flex()
        .items_center()
        .justify_center()
        .child(n.to_string())
}

/// The space between a segmented control's segments.
const SEG_GAP: f32 = 3.;

/// A segmented control, as the web app's `.seg`: its segments (`segment`),
/// equal and side by side on the field's shade, and under the chosen one a
/// lighter grey that slides across when the choice changes. `id` keeps the
/// slide's place between frames.
pub fn segmented(p: &Palette, id: impl Into<ElementId>, chosen: usize, segments: Vec<Stateful<Div>>) -> Div {
    let share = 1. / segments.len().max(1) as f32;
    // Each segment, and the grey under the chosen one, keeps SEG_GAP / 2 to
    // either side, so a hovered segment never touches the chosen one.
    let grey = div().size_full().rounded(px(7.)).bg(p.line_strong).shadow_sm();
    let thumb = div().absolute().top_0().bottom_0().w(relative(share)).px(px(SEG_GAP / 2.)).child(grey);
    let thumb = crate::motion::spring_to(thumb, id, chosen as f32, move |el, at| el.left(relative(at * share)));
    div()
        .px(px(3. - SEG_GAP / 2.))
        .py(px(3.))
        .rounded(px(10.))
        .bg(p.field)
        .border_1()
        .border_color(p.line)
        .child(div().relative().flex().child(thumb).children(segments))
}

/// One choice in a segmented control, the chosen one in white over the
/// sliding grey: quieter than the web's accent, as GNOME's.
pub fn segment(p: &Palette, id: impl Into<ElementId>, text: impl Into<SharedString>, chosen: bool) -> Stateful<Div> {
    div()
        .id(id)
        // Equal shares, whatever the text, so the grey under the chosen one
        // fits it; text too long for its share is cut short.
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .mx(px(SEG_GAP / 2.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .px(px(12.))
        .py(px(6.))
        .rounded(px(7.))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .when(chosen, |d| d.text_color(p.ink))
        .when(!chosen, |d| d.text_color(p.muted).hover(|s| s.bg(p.hover)))
        .child(div().min_w_0().truncate().child(text.into()))
}

/// A card as the web app's: surface, outline, round corners.
pub fn card(p: &Palette) -> Div {
    div().rounded(px(14.)).bg(p.surface).border_1().border_color(p.line)
}

/// A check box with its label, as the web app's settings rows (`.check`).
pub fn check(p: &Palette, id: impl Into<ElementId>, text: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    let tick = div()
        .size(px(17.))
        .flex_none()
        .rounded(px(4.))
        .border_1()
        .border_color(if on { p.accent } else { p.line_strong })
        .when(on, |d| d.bg(p.accent))
        .when(!on, |d| d.bg(p.field))
        .flex()
        .items_center()
        .justify_center()
        .when(on, |d| d.child(icon("tick", 13., p.accent_ink)));
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(11.))
        .py(px(6.))
        .text_size(px(14.5))
        .text_color(p.muted)
        .child(tick)
        .child(text.into())
}

/// A drop-down's box, as a field: what is chosen, and the arrow. `key`
/// names it, and its list opens under it (popover.rs).
pub fn select_box(p: &Palette, key: &str, text: impl Into<SharedString>, open: bool) -> Stateful<Div> {
    div()
        .id(ElementId::Name(SharedString::from(key.to_owned())))
        .relative()
        .child(crate::popover::anchor(key.to_owned()))
        .h(px(42.))
        .px(px(14.))
        .rounded(px(10.))
        .bg(p.field)
        .border_1()
        .border_color(if open { p.accent } else { p.line })
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .text_size(px(14.5))
        .child(div().truncate().child(text.into()))
        .child(icon(if open { "chevron-up" } else { "chevron-down" }, 16., p.muted))
}

/// A heading over a group of settings (`.setting-label`).
pub fn setting_label(p: &Palette, text: impl Into<SharedString>) -> Div {
    label(p, text).mt(px(18.)).mb(px(6.))
}

/// A line of small print under a setting (`.hint`).
pub fn hint(p: &Palette, text: impl Into<SharedString>) -> Div {
    div().text_size(px(13.)).text_color(p.faint).child(text.into())
}
