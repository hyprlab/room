//! Settings' frame, as Flaq's settings sheet: the rail where the portal's
//! sidebar is, headed by the back arrow, with About and the account box at
//! its foot where the sidebar has them; the chosen section beside it under
//! a title bar. Back, Escape or the gear returns to where Settings was opened.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, SharedString, Window, div, px};

use super::{Section, SettingsEvent, SettingsPage};
use crate::account_box::{AccountBox, EDGE};
use crate::chrome::{WindowBar, inner_radius};
use crate::modal::on_escape;
use crate::motion::{SMOOTH, arrive};
use crate::palette::{Palette, palette};
use crate::portal::SIDEBAR_W;
use crate::turn;
use crate::ui::{error_line, icon_button, label, marked, nav_row, notice_line, tip};

/// The bars along the top, the rail's and the pane's, one height.
const BAR_H: f32 = 60.;

impl SettingsPage {
    fn rail_item(&self, p: &Palette, section: Section, cx: &mut Context<Self>) -> Div {
        let on = section == self.section;
        let id = ElementId::Name(SharedString::from(section.title()));
        let row = nav_row(p, id, section.icon(), section.title(), on)
            .on_click(cx.listener(move |this, _, _, cx| this.open_section(section, cx)));
        marked(p, row, on)
    }

    fn rail(&self, p: &Palette, window: &Window, cx: &mut Context<Self>) -> Div {
        let back = tip(icon_button(p, "settings-back", "back", 20.), "Back")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Close)));
        // While turning, the portal under it draws the window's buttons.
        let turning = turn::turning(cx);
        let held = div()
            .px(px(10.))
            .gap(px(6.))
            .child(back)
            .child(div().text_size(px(17.)).font_weight(FontWeight::BOLD).child("Settings"));
        let bar =
            WindowBar::new().ends(!turning, false).h(px(BAR_H)).child(turn::bar_part(held, true, true, window, cx));
        let mut list = div().flex().flex_col().gap(px(2.));
        let mut group = "";
        for (section, heading) in self.sections() {
            if heading != group {
                let top = if group.is_empty() { 4. } else { 20. };
                list = list.child(label(p, heading).px(px(12.)).pt(px(top)).pb(px(6.)));
                group = heading;
            }
            list = list.child(self.rail_item(p, section, cx));
        }
        let scroll =
            div().id("settings-rail").flex_1().min_h_0().overflow_y_scroll().px(px(EDGE)).py(px(12.)).child(list);
        let about = div().px(px(EDGE)).pb(px(4.)).child(self.rail_item(p, Section::About, cx));
        // Your name where the portal's sidebar has it, its gear lit.
        let foot = self.account.as_ref().map(|account| {
            let mut me = account.me.clone();
            if let Some(data) = &self.data {
                (me.name, me.email) = (data.account.name.clone(), data.account.email.clone());
            }
            let boxed = AccountBox {
                me,
                picture: self.avatar.clone(),
                online: self.data.is_some(),
                settings_open: true,
                on_settings: Box::new(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Close))),
                on_sign_out: Box::new(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::AskSignOut))),
                update: crate::update_ui::button(p, "settings-update", cx),
            };
            div().px(px(EDGE)).pb(px(EDGE)).child(boxed.render(p).mt(px(10.)))
        });
        let inside = div().flex_1().min_h_0().flex().flex_col().child(scroll).child(about);
        // The account stays where it is while Settings turns: this one, over
        // the portal's, as it opens, and the portal's as it closes.
        let foot = foot.filter(|_| turn::opening(cx) != Some(false));
        div()
            .w(px(SIDEBAR_W))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .overflow_hidden()
            // While turning, the portal's sidebar under it is the panel.
            .when(!turning, |d| d.bg(p.panel))
            // The window's corners don't clip it (chrome.rs).
            .rounded_tl(inner_radius(window))
            .rounded_bl(inner_radius(window))
            .child(bar)
            .child(turn::side(inside, true, window, cx))
            .children(foot)
    }
}

impl Render for SettingsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        if window.focused(cx).is_none() {
            self.focus.focus(window, cx);
        }
        self.ensure_inputs(window, cx);
        self.viewport = crate::chrome::content_bounds(window);
        let title = div().flex_1().text_size(px(17.)).font_weight(FontWeight::BOLD).child(self.section.title());
        let bar = WindowBar::new().ends(false, !turn::turning(cx)).h(px(BAR_H)).pr(px(10.)).child(turn::bar_part(
            div().pl(px(36.)).child(title),
            true,
            false,
            window,
            cx,
        ));
        let notice = self.notice.clone().map(|n| notice_line(&p, n).mb(px(12.)));
        let pane = self.pane(&p, window, cx);
        let shown = div()
            .max_w(px(760.))
            .children(self.error.clone().map(|e| error_line(&p, e).mb(px(12.))))
            .children(notice)
            .child(pane);
        let body = div().id("settings-pane").size_full().overflow_y_scroll().px(px(36.)).py(px(20.)).child(arrive(
            shown,
            ElementId::Name(SharedString::from(self.section.title())),
            10.,
            SMOOTH,
        ));
        let page = div().size_full().flex().text_color(p.ink).child(self.rail(&p, window, cx)).child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(bar)
                .child(div().flex_1().min_h_0().child(turn::main(body, true, window, cx))),
        );
        // Escape closes an open drop-down first, then Settings.
        let close = cx.listener(|this, _: &(), _, cx| {
            if this.open.take().is_some() {
                cx.notify();
            } else {
                cx.emit(SettingsEvent::Close);
            }
        });
        on_escape(page, &self.focus, move |window, cx| close(&(), window, cx))
    }
}
