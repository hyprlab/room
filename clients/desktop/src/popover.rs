//! Menus and drop-down lists, as GNOME's popovers: they open over the
//! window, never pushing what is below them, centered on the control that
//! opened them with an arrow pointing back at it, and close on a click
//! anywhere else (Escape is the owning view's). Each control that opens
//! one carries an `anchor`, which notes where it was last drawn.

use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, AnimationExt, AnyElement, App, Bounds, Div, ElementId, Global, MouseButton, Pixels, SharedString, Window,
    anchored, canvas, deferred, div, point, px, size, svg,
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
/// it with an arrow, a drop-down list lines up under it instead. One beside
/// a card points at `tip`, the control in it that opened it.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub target: Bounds<Pixels>,
    pub side: Side,
    pub width: f32,
    pub arrow: bool,
    pub tip: Option<Pixels>,
}

impl Place {
    pub fn menu(target: Bounds<Pixels>, side: Side, width: f32) -> Self {
        Place { target, side, width, arrow: true, tip: None }
    }

    /// Over the whole of `card`, as wide, pointing at `control` in it.
    pub fn card(card: Bounds<Pixels>, control: Bounds<Pixels>) -> Self {
        let width = f32::from(card.size.width);
        Place { target: card, side: Side::Above, width, arrow: true, tip: Some(control.center().x) }
    }

    /// A drop-down's list: under its box (over it near the window's foot),
    /// as wide.
    pub fn list(target: Bounds<Pixels>) -> Self {
        Place { target, side: Side::Auto, width: f32::from(target.size.width), arrow: false, tip: None }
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

/// The panel's left edge and the arrow's place along it, kept within the
/// window's content between `lo` and `hi`.
fn horizontal(place: &Place, (lo, hi): (f32, f32)) -> (f32, f32) {
    let (left, center) = (f32::from(place.target.left()), f32::from(place.target.center().x));
    let x = if place.arrow { center - place.width / 2. } else { left };
    let x = x.min(hi - MARGIN - place.width).max(lo + MARGIN);
    let corner = 14.;
    let at = place.tip.map_or(center, f32::from);
    let tip = (at - x - ARROW_W / 2.).clamp(corner, (place.width - corner - ARROW_W).max(corner));
    (x, tip)
}

fn side_of(place: &Place, area: &Bounds<Pixels>) -> Side {
    let low = f32::from(area.top()) + f32::from(area.size.height) * 0.55;
    match place.side {
        Side::Auto if f32::from(place.target.center().y) > low => Side::Above,
        Side::Auto => Side::Below,
        side => side,
    }
}

/// The panel with its arrow, where `place` says, `RISE` short of it toward
/// the control: the opening slides the rest of the way.
fn placed(p: &Palette, place: &Place, side: Side, panel: Div, area: &Bounds<Pixels>) -> (Div, Anchor, f32, f32) {
    let (x, tip) = horizontal(place, (f32::from(area.left()), f32::from(area.right())));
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
    /// Drawn within `area`, the window's content (chrome::content_bounds);
    /// `close` closes it.
    pub fn render(
        self,
        p: &Palette,
        area: Bounds<Pixels>,
        close: impl Fn(&mut Window, &mut App) + Clone + 'static,
    ) -> AnyElement {
        let side = side_of(&self.place, &area);
        let panel = self.panel.occlude().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        let (group, corner, x, y) = placed(p, &self.place, side, panel, &area);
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
                .w(area.size.width)
                .h(area.size.height)
                .occlude()
                .on_mouse_down(MouseButton::Left, move |_, window, cx| outside(window, cx))
                .on_mouse_down(MouseButton::Right, {
                    let outside = close.clone();
                    move |_, window, cx| outside(window, cx)
                });
            both = div().child(anchored().position(area.origin).child(layer)).child(both);
        }
        deferred(both).with_priority(1).into_any_element()
    }
}

/// How long a popover takes to fade out.
pub const LEAVE: Duration = Duration::from_millis(120);

/// What a drop-down list's row does when chosen.
pub type Chosen = Box<dyn Fn(&gpui_kit::ClickEvent, &mut Window, &mut App)>;

/// A drop-down's open list under its box at `at`, as the web app's
/// `<select>`: (words, chosen, what choosing does) for each row, scrolling
/// past 300 pixels, inside `area`.
pub fn choice_list(
    p: &Palette,
    name: &str,
    at: Bounds<Pixels>,
    area: Bounds<Pixels>,
    rows: Vec<(String, bool, Chosen)>,
    close: impl Fn(&mut Window, &mut App) + Clone + 'static,
) -> AnyElement {
    let rows = rows.into_iter().enumerate().map(|(i, (words, chosen, then))| {
        crate::ui::menu_choice(p, ElementId::Name(SharedString::from(format!("{name}-{i}"))), words, chosen)
            .on_click(move |ev, window, cx| then(ev, window, cx))
    });
    let list =
        div().id(ElementId::Name(SharedString::from(format!("{name}-list")))).max_h(px(300.)).overflow_y_scroll();
    let place = Place::list(at);
    let panel = crate::ui::menu_panel(p, place.width).child(list.children(rows));
    Popover { id: ElementId::Name(SharedString::from(format!("{name}-pop"))), place, panel, leaving: None }
        .render(p, area, close)
}

#[cfg(test)]
mod tests {
    use super::{Place, Side, horizontal};
    use gpui_kit::{Bounds, point, px, size};

    fn at(x: f32, w: f32) -> Bounds<gpui_kit::Pixels> {
        Bounds::new(point(px(x), px(500.)), size(px(w), px(40.)))
    }

    #[test]
    fn a_menu_is_centered_on_its_control() {
        let (x, tip) = horizontal(&Place::menu(at(400., 40.), Side::Above, 300.), (0., 1200.));
        assert_eq!(x, 270.);
        assert_eq!(tip + 11., 150.);
    }

    #[test]
    fn near_an_edge_the_menu_stays_in_the_window_and_the_arrow_follows() {
        let (x, tip) = horizontal(&Place::menu(at(1130., 40.), Side::Above, 260.), (0., 1200.));
        assert_eq!(x, 1200. - 8. - 260.);
        assert_eq!(x + tip + 11., 1150.);
        // Never into the panel's round corner, even for a control at the edge.
        let (_, tip) = horizontal(&Place::menu(at(1180., 20.), Side::Above, 260.), (0., 1200.));
        assert_eq!(tip, 260. - 14. - 22.);
    }

    #[test]
    fn a_menu_stays_inside_the_window_frame() {
        // On Linux the window's frame takes 21 pixels at each side.
        let (x, _) = horizontal(&Place::menu(at(1170., 30.), Side::Above, 260.), (21., 1179.));
        assert_eq!(x, 1179. - 8. - 260.);
        let (x, _) = horizontal(&Place::menu(at(20., 30.), Side::Above, 260.), (21., 1179.));
        assert_eq!(x, 21. + 8.);
    }

    #[test]
    fn over_a_card_it_is_as_wide_and_points_at_the_control() {
        // The account box and its Sign out, 7 pixels from the box's edge.
        let (card, control) = (at(35., 232.), at(226., 34.));
        let place = Place::card(card, control);
        assert_eq!(place.width, 232.);
        let (x, tip) = horizontal(&place, (21., 1179.));
        assert_eq!(x, 35.);
        // Within a pixel: the arrow keeps out of the panel's round corner.
        assert!((x + tip + 11. - 243.).abs() <= 1.);
    }

    #[test]
    fn a_list_lines_up_under_its_box() {
        let (x, _) = horizontal(&Place::list(at(100., 300.)), (0., 1200.));
        assert_eq!(x, 100.);
    }
}
