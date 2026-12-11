//! The box at the foot of the portal's sidebar with your picture, name and
//! email, Settings and Sign out, as Flaq's account row. Settings' rail shows
//! it in the same place, its gear in the accent while Settings is open.
//! The picture is fetched from the server.

use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{App, ClickEvent, Div, FontWeight, Image, ImageFormat, Window, div, img, px};
use room_core::api::Server;
use room_core::models::Me;
use room_core::rt::io;

use crate::palette::Palette;
use crate::ui::{clickable, hue, icon, initials, tip};

/// The room between the sidebar's edges and the box.
pub const EDGE: f32 = 14.;

/// What a picture's name says it is, and its type for an upload.
pub fn format_of(name: &str) -> Option<(ImageFormat, &'static str)> {
    match name.rsplit('.').next()?.to_ascii_lowercase().as_str() {
        "png" => Some((ImageFormat::Png, "image/png")),
        "jpg" | "jpeg" => Some((ImageFormat::Jpeg, "image/jpeg")),
        "webp" => Some((ImageFormat::Webp, "image/webp")),
        _ => None,
    }
}

/// An account's picture from its server; none when it has none.
pub async fn fetch_picture(server: Arc<Server>, url: String) -> Option<Arc<Image>> {
    let (format, _) = format_of(&url).filter(|_| !url.is_empty())?;
    let bytes = io(async move { server.download(&url).await }).await.ok()?;
    Some(Arc::new(Image::from_bytes(format, bytes)))
}

/// A face in a rounded square: the picture, or the initials on a color.
pub fn face(name: &str, picture: Option<Arc<Image>>, size: f32) -> Div {
    let square = div().size(px(size)).flex_none().rounded(px(size * 0.26));
    if let Some(picture) = picture {
        let shown = img(picture).size(px(size)).rounded(px(size * 0.26)).object_fit(gpui_kit::ObjectFit::Cover);
        return square.child(shown);
    }
    square
        .bg(hue(name))
        .flex()
        .items_center()
        .justify_center()
        .text_color(gpui_kit::white())
        .text_size(px(size * 0.38))
        .font_weight(FontWeight::BOLD)
        .child(initials(name))
}

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

pub struct AccountBox {
    pub me: Me,
    pub picture: Option<Arc<Image>>,
    /// Whether the server answered last time: the dot is green, or grey.
    pub online: bool,
    /// Whether Settings is open, which colors the gear.
    pub settings_open: bool,
    pub on_settings: OnClick,
    pub on_sign_out: OnClick,
    /// The update button, while a newer Room is found (update_ui.rs).
    pub update: Option<gpui_kit::Stateful<Div>>,
}

impl AccountBox {
    pub fn render(self, p: &Palette) -> Div {
        let dot = div()
            .absolute()
            .right(px(-3.))
            .bottom(px(-3.))
            .size(px(14.))
            .rounded_full()
            .border_2()
            .border_color(p.bg)
            .bg(if self.online { p.online } else { p.faint });
        let meta = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .truncate()
                    .text_size(px(13.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(self.me.name.clone()),
            )
            .child(div().truncate().text_size(px(11.5)).text_color(p.faint).child(self.me.email.clone()));
        let gear = if self.settings_open { p.accent } else { p.muted };
        let (on_settings, on_sign_out) = (std::rc::Rc::new(self.on_settings), self.on_sign_out);
        let open = on_settings.clone();
        // The picture and name open Settings at Account, as the web app's.
        let who = tip(
            clickable(div().id("account-open"), p.hover)
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(7.))
                .p(px(2.))
                .rounded(px(10.))
                .child(face(&self.me.name, self.picture, 36.).relative().child(dot))
                .child(meta),
            "Account settings",
        )
        .on_click(move |ev, window, cx| open(ev, window, cx));
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(56.))
            .gap(px(2.))
            .pl(px(8.))
            .pr(px(6.))
            .rounded(px(14.))
            .border_1()
            .border_color(p.line)
            .bg(p.bg)
            .child(who)
            .children(self.update)
            .child(
                tip(button(p, "account-settings", "settings", gear), "Settings")
                    .on_click(move |ev, window, cx| on_settings(ev, window, cx)),
            )
            .child(tip(button(p, "account-sign-out", "sign-out", p.muted), "Sign out").on_click(on_sign_out))
    }
}

fn button(p: &Palette, id: &'static str, name: &str, color: gpui_kit::Hsla) -> gpui_kit::Stateful<Div> {
    clickable(div().id(id), p.hover)
        .size(px(34.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.))
        .child(icon(name, 20., color))
}
