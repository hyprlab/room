//! A dialog over the window: a card on a dimmed layer, closed by Escape or
//! a click outside it, as the web app's dialogs are. The layer fades in and
//! the card rises the last few pixels into place.

use gpui_kit::prelude::*;
use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, Div, FocusHandle, FontWeight, KeyDownEvent, MouseButton, Pixels,
    SharedString, Window, div, px,
};

use crate::motion::{SMOOTH, ease_out, pop_in};
use crate::palette::Palette;
use crate::ui::{clickable, icon};

/// Calls `close` on Escape, from anywhere inside `el`.
pub fn on_escape(el: Div, focus: &FocusHandle, close: impl Fn(&mut Window, &mut App) + 'static) -> Div {
    el.track_focus(focus).on_key_down(move |ev: &KeyDownEvent, window, cx| {
        if ev.keystroke.key == "escape" {
            close(window, cx);
        }
    })
}

/// The dialog's card, `width` wide, with a title and a close button.
pub fn dialog(
    p: &Palette,
    title: impl Into<SharedString>,
    width: f32,
    close: impl Fn(&mut Window, &mut App) + Clone + 'static,
    body: impl IntoElement,
) -> Div {
    let shut = close.clone();
    let head = div()
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_size(px(19.)).font_weight(FontWeight::BOLD).child(title.into()))
        .child(
            clickable(div().id("dialog-close"), p.hover)
                .size(px(32.))
                .rounded(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .on_click(move |_, window, cx| shut(window, cx))
                .child(icon("close", 18., p.muted)),
        );
    div()
        .w(px(width))
        .max_w_full()
        .p(px(24.))
        .rounded(px(16.))
        .bg(p.surface)
        .shadow_lg()
        .text_color(p.ink)
        .flex()
        .flex_col()
        .gap(px(18.))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(head)
        .child(body)
}

/// A dialog's card with a title and no close button, for a question that
/// wants an answer (the web app's confirm and ask dialogs).
pub fn question(p: &Palette, title: impl Into<SharedString>, width: f32, body: impl IntoElement) -> Div {
    div()
        .w(px(width))
        .max_w_full()
        .p(px(24.))
        .rounded(px(16.))
        .bg(p.surface)
        .shadow_lg()
        .text_color(p.ink)
        .flex()
        .flex_col()
        .gap(px(18.))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(div().text_size(px(19.)).font_weight(FontWeight::BOLD).child(title.into()))
        .child(body)
}

/// The dimmed layer over the whole window, holding `card` in its middle.
pub fn layer(
    p: &Palette,
    corner: Pixels,
    focus: &FocusHandle,
    close: impl Fn(&mut Window, &mut App) + Clone + 'static,
    card: Div,
) -> AnyElement {
    let outside = close.clone();
    let layer = div()
        .absolute()
        .inset_0()
        .rounded(corner)
        .bg(p.scrim)
        .flex()
        .items_center()
        .justify_center()
        .p(px(24.))
        .occlude()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| outside(window, cx))
        .child(pop_in(card, "dialog-card"));
    on_escape(layer, focus, close)
        .with_animation("dialog-layer", Animation::new(SMOOTH).with_easing(ease_out), |el, t| el.opacity(t))
        .into_any_element()
}
