//! Menus and drop-down lists, as GNOME's popovers: they open over the
//! window, never pushing what is below them, centered on the control that
//! opened them with an arrow pointing back at it, and close on a click
//! anywhere else (Escape is the owning view's). Each control that opens
//! one carries an `anchor`, which notes where it was last drawn.

use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, AnimationExt, AnyElement, App, Bounds, Div, ElementId, Global, MouseButton, Pixels, SharedString, Size,
    Window, anchored, canvas, deferred, div, point, px, size, svg,
};

use crate::motion::{QUICK, ease_out, inert};
use crate::palette::Palette;

/// Where the controls that open popovers were last drawn, by name.
#[derive(Default)]
struct Anchors(HashMap<SharedString, Bounds<Pixels>>);

impl Global for Anchors {}

/// Notes where its parent is drawn, under `key`. The parent is `relative`.
pub fn anchor(key: impl Into<SharedString>) -> impl IntoElement {
    let key = key.into();
    canvas(move |bounds, _, cx| cx.default_global::<Anchors>().0.insert(key, bounds), |_, _, _, _| {})
        .absolute()
        .inset_0()
}

/// Where the control named `key` was last drawn; else a point at the mouse.
pub fn bounds_of(key: &str, window: &Window, cx: &App) -> Bounds<Pixels> {
    cx.try_global::<Anchors>()
        .and_then(|a| a.0.get(key).copied())
        .unwrap_or_else(|| Bounds::new(window.mouse_position(), size(px(1.), px(1.))))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side {
    Above,
    Below,
    /// Below the control in the upper part of the window, else above it.
    Auto,
}

/// Where a popover opens: beside `target`, `width` wide; a menu points at
/// it with an arrow, a drop-down list lines up under it instead.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub target: Bounds<Pixels>,
    pub side: Side,
    pub width: f32,
    pub arrow: bool,
}

impl Place {
    pub fn menu(target: Bounds<Pixels>, side: Side, width: f32) -> Self {
        Place { target, side, width, arrow: true }
    }

    /// A drop-down's list: under its box (over it near the window's foot),
    /// as wide.
    pub fn list(target: Bounds<Pixels>) -> Self {
        Place { target, side: Side::Auto, width: f32::from(target.size.width), arrow: false }
    }
}

const ARROW_W: f32 = 22.;
const ARROW_H: f32 = 9.;
/// From the control to the panel: the arrow's height and a little air.
const MENU_GAP: f32 = 3.;
const LIST_GAP: f32 = 6.;
const MARGIN: f32 = 8.;
/// How far it travels as it opens.
const RISE: f32 = 6.;

/// The panel's left edge and the arrow's place along it, kept in the window.
fn horizontal(place: &Place, window_w: f32) -> (f32, f32) {
    let (left, center) = (f32::from(place.target.left()), f32::from(place.target.center().x));
    let x = if place.arrow { center - place.width / 2. } else { left };
    let x = x.min(window_w - MARGIN - place.width).max(MARGIN);
    let corner = 14.;
    let tip = (center - x - ARROW_W / 2.).clamp(corner, (place.width - corner - ARROW_W).max(corner));
    (x, tip)
}

fn side_of(place: &Place, window_h: f32) -> Side {
    match place.side {
        Side::Auto if f32::from(place.target.center().y) > window_h * 0.55 => Side::Above,
        Side::Auto => Side::Below,
        side => side,
    }
}

/// The panel with its arrow, where `place` says, `RISE` short of it toward
/// the control: the opening slides the rest of the way.
fn placed(p: &Palette, place: &Place, side: Side, panel: Div, viewport: Size<Pixels>) -> (Div, Anchor, f32, f32) {
    let (x, tip) = horizontal(place, f32::from(viewport.width));
    let gap = if place.arrow { MENU_GAP } else { LIST_GAP };
    let arrow = place.arrow.then(|| {
        let name = if side == Side::Above { "img/arrow-down.svg" } else { "img/arrow-up.svg" };
        div().h(px(ARROW_H)).pl(px(tip)).child(svg().path(name).w(px(ARROW_W)).h(px(ARROW_H)).text_color(p.surface))
    });
    let group = div().w(px(place.width)).flex().flex_col();
    let t = &place.target;
    match side {
        Side::Above => {
            let y = f32::from(t.top()) - gap + RISE;
            (group.child(panel).children(arrow), Anchor::BottomLeft, x, y)
        }
        _ => {
            let y = f32::from(t.bottom()) + gap - RISE;
            (group.children(arrow).child(panel), Anchor::TopLeft, x, y)
        }
    }
}

/// A popover over everything: `panel` placed by `place`, with a layer that
/// closes it on a click elsewhere. While it leaves, `leaving` is how much
/// of it still shows, and nothing in it can be clicked.
pub struct Popover {
    pub id: ElementId,
    pub place: Place,
    pub panel: Div,
    pub leaving: Option<f32>,
}

impl Popover {
    /// Drawn in a window `viewport` large; `close` closes it.
    pub fn render(
        self,
        p: &Palette,
        viewport: Size<Pixels>,
        close: impl Fn(&mut Window, &mut App) + Clone + 'static,
    ) -> AnyElement {
        let side = side_of(&self.place, f32::from(viewport.height));
        let panel = self.panel.occlude().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        let (group, corner, x, y) = placed(p, &self.place, side, panel, viewport);
        let shift = move |el: Div, t: f32| match side {
            Side::Above => el.pb(px(RISE * t)),
            _ => el.pt(px(RISE * t)),
        };
        let shown: AnyElement = match self.leaving {
            Some(left) => shift(div().relative().child(group).child(inert()), 1.).opacity(left).into_any_element(),
            None => div()
                .child(group)
                .with_animation(self.id, gpui_kit::Animation::new(QUICK).with_easing(ease_out), move |el, t| {
                    shift(el, t).opacity(t)
                })
                .into_any_element(),
        };
        let mut both = div().child(
            anchored().position(point(px(x), px(y))).anchor(corner).snap_to_window_with_margin(px(MARGIN)).child(shown),
        );
        if self.leaving.is_none() {
            let outside = close.clone();
            let layer = div()
                .w(viewport.width)
                .h(viewport.height)
                .occlude()
                .on_mouse_down(MouseButton::Left, move |_, window, cx| outside(window, cx))
                .on_mouse_down(MouseButton::Right, {
                    let outside = close.clone();
                    move |_, window, cx| outside(window, cx)
                });
            both = div().child(anchored().position(point(px(0.), px(0.))).child(layer)).child(both);
        }
        deferred(both).with_priority(1).into_any_element()
    }
}

/// How long a popover takes to fade out.
pub const LEAVE: Duration = Duration::from_millis(120);

#[cfg(test)]
mod tests {
    use super::{Place, Side, horizontal};
    use gpui_kit::{Bounds, point, px, size};

    fn at(x: f32, w: f32) -> Bounds<gpui_kit::Pixels> {
        Bounds::new(point(px(x), px(500.)), size(px(w), px(40.)))
    }

    #[test]
    fn a_menu_is_centered_on_its_control() {
        let (x, tip) = horizontal(&Place::menu(at(400., 40.), Side::Above, 300.), 1200.);
        assert_eq!(x, 270.);
        assert_eq!(tip + 11., 150.);
    }

    #[test]
    fn near_an_edge_the_menu_stays_in_the_window_and_the_arrow_follows() {
        let (x, tip) = horizontal(&Place::menu(at(1130., 40.), Side::Above, 260.), 1200.);
        assert_eq!(x, 1200. - 8. - 260.);
        assert_eq!(x + tip + 11., 1150.);
        // Never into the panel's round corner, even for a control at the edge.
        let (_, tip) = horizontal(&Place::menu(at(1180., 20.), Side::Above, 260.), 1200.);
        assert_eq!(tip, 260. - 14. - 22.);
    }

    #[test]
    fn a_list_lines_up_under_its_box() {
        let (x, _) = horizontal(&Place::list(at(100., 300.)), 1200.);
        assert_eq!(x, 100.);
    }
}
