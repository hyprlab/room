//! Account, as the web app's section (settings/account.html): the picture,
//! the name and timezone, the personal meeting room and its host key,
//! changing the password, and who is signed in.

use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Div, ElementId, FontWeight, Image, ImageFormat, PathPromptOptions, SharedString, Window, div, img, px,
};
use room_core::rt::io;
use serde_json::json;

use super::SettingsDialog;
use super::inputs::text;
use crate::palette::Palette;
use crate::ui::{avatar, field, ghost, hint, icon, label, primary, select_box, setting_label, text_box};

fn format_of(name: &str) -> Option<(ImageFormat, &'static str)> {
    match name.rsplit('.').next()?.to_ascii_lowercase().as_str() {
        "png" => Some((ImageFormat::Png, "image/png")),
        "jpg" | "jpeg" => Some((ImageFormat::Jpeg, "image/jpeg")),
        "webp" => Some((ImageFormat::Webp, "image/webp")),
        _ => None,
    }
}

impl SettingsDialog {
    /// The account's picture, fetched to show it.
    pub fn load_avatar(&mut self, url: String, cx: &mut Context<Self>) {
        let Some(account) = &self.account else { return };
        let (Some((format, _)), false) = (format_of(&url), url.is_empty()) else {
            self.avatar = None;
            return;
        };
        let server = account.server.clone();
        cx.spawn(async move |this, cx| {
            let bytes = io(async move { server.download(&url).await }).await;
            let _ = this.update(cx, |this, cx| {
                this.avatar = bytes.ok().map(|b| Arc::new(Image::from_bytes(format, b)));
                cx.notify();
            });
        })
        .detach();
    }

    fn choose_avatar(&mut self, cx: &mut Context<Self>) {
        let Some(account) = &self.account else { return };
        let server = account.server.clone();
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose a picture".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let Some((_, mime)) = format_of(&name) else {
                let _ = this.update(cx, |this, cx| {
                    this.error = Some("Choose a PNG, JPEG or WebP picture.".into());
                    cx.notify();
                });
                return;
            };
            let sent = io(async move {
                let bytes = std::fs::read(&path).map_err(|e| room_core::api::ApiError::Refused(e.to_string(), 0))?;
                server.upload("/account/avatar", "avatar", &name, mime, bytes).await
            })
            .await;
            let _ = this.update(cx, |this, cx| {
                match sent {
                    Ok(_) => this.load(cx),
                    Err(err) => this.error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn profile(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let data = self.data.as_ref().expect("checked by the pane");
        let face = match &self.avatar {
            Some(image) => img(image.clone())
                .size(px(64.))
                .rounded_full()
                .object_fit(gpui_kit::ObjectFit::Cover)
                .into_any_element(),
            None => avatar(&data.account.name, 64.).into_any_element(),
        };
        let has_picture = !data.account.avatar.is_empty();
        let upload = ghost(p, "avatar-upload", "")
            .child(icon("upload", 15., p.muted))
            .child("Upload a picture")
            .on_click(cx.listener(|this, _, _, cx| this.choose_avatar(cx)));
        let remove = ghost(p, "avatar-remove", "Remove").on_click(cx.listener(|this, _, _, cx| {
            this.post("/account/avatar/delete".into(), json!({}), cx, |this, _, cx| this.load(cx));
        }));
        div().flex().items_center().gap(px(16.)).child(face).child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(div().flex().gap(px(8.)).child(upload).when(has_picture, |d| d.child(remove)))
                .child(hint(p, "Shown in meetings while your video is off.")),
        )
    }

    fn timezone(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let data = self.data.as_ref().expect("checked by the pane");
        let open = self.open == Some("timezone");
        let current = data.account.timezone.replace('_', " ");
        let mut column = div().flex().flex_col().gap(px(7.)).child(label(p, "Timezone")).child(
            select_box(p, "tz-select", current, open).on_click(cx.listener(move |this, _, window, cx| {
                this.open = if open { None } else { Some("timezone") };
                if !open {
                    let filter = this.inputs().tz_filter.clone();
                    filter.update(cx, |i, cx| i.focus(window, cx));
                }
                cx.notify();
            })),
        );
        if open {
            let filter = text(&self.inputs().tz_filter, cx).to_lowercase().replace(' ', "_");
            let zones =
                data.timezones.iter().filter(|z| filter.is_empty() || z.to_lowercase().contains(&filter)).take(200);
            let list =
                div().id("tz-list").max_h(px(220.)).overflow_y_scroll().flex().flex_col().children(zones.map(|zone| {
                    let picked = zone.clone();
                    div()
                        .id(ElementId::Name(SharedString::from(format!("tz-{zone}"))))
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(7.))
                        .text_size(px(14.))
                        .cursor_pointer()
                        .hover(|s| s.bg(p.hover))
                        .when(*zone == data.account.timezone, |d| d.font_weight(FontWeight::BOLD))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open = None;
                            if let Some(data) = &mut this.data {
                                data.account.timezone = picked.clone();
                            }
                            let body = json!({"timezone": picked});
                            this.post("/settings".into(), body, cx, |this, _, cx| this.say("Timezone saved.", cx));
                        }))
                        .child(zone.replace('_', " "))
                }));
            column = column.child(
                div()
                    .p(px(6.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(p.line_strong)
                    .bg(p.surface)
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(text_box(p, &self.inputs().tz_filter).h(px(36.)))
                    .child(list),
            );
        }
        column
    }

    fn room_facts(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let data = self.data.as_ref().expect("checked by the pane");
        let pmi = if data.account.pmi.is_empty() {
            "Made the first time you use it".to_owned()
        } else {
            data.account.pmi.clone()
        };
        let row = |k: &str| div().w(px(170.)).text_color(p.faint).child(k.to_owned());
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .text_size(px(14.5))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(row("Personal Meeting ID"))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(pmi)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(row("Host key"))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(data.account.host_key.clone()))
                    .child(ghost(p, "host-key-new", "New key").on_click(cx.listener(|this, _, _, cx| {
                        this.post("/account/host-key".into(), json!({}), cx, |this, answer, cx| {
                            if let (Some(data), Some(key)) = (&mut this.data, answer["host_key"].as_str()) {
                                data.account.host_key = key.to_owned();
                            }
                            this.say("A new host key is ready.", cx);
                        });
                    }))),
            )
    }

    pub fn change_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (current, new) = (text(&self.inputs().pw_current, cx), text(&self.inputs().pw_new, cx));
        if current.is_empty() || new.is_empty() {
            self.error = Some("Enter your current password and a new one.".into());
            return cx.notify();
        }
        for input in [self.inputs().pw_current.clone(), self.inputs().pw_new.clone()] {
            input.update(cx, |i, cx| i.set_value("", window, cx));
        }
        self.post("/account/password".into(), json!({"current": current, "new": new}), cx, |this, _, cx| {
            this.say("Password updated. Your other sign-ins have ended.", cx);
        });
    }

    pub fn account_pane(&mut self, p: &Palette, _: &mut Window, cx: &mut Context<Self>) -> Div {
        let data = self.data.as_ref().expect("checked by the pane");
        let since = data.account.since.clone();
        let (email, is_admin) = (data.account.email.clone(), data.account.admin);
        let signed = div()
            .mt(px(18.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(13.))
            .text_color(p.faint)
            .child("Signed in as")
            .child(div().font_weight(FontWeight::BOLD).text_color(p.muted).child(email))
            .when(is_admin, |d| {
                d.child(
                    div()
                        .px(px(7.))
                        .rounded_full()
                        .bg(p.accent)
                        .text_color(p.accent_ink)
                        .text_size(px(11.))
                        .font_weight(FontWeight::BOLD)
                        .child("ADMIN"),
                )
            })
            .child(format!("· member since {since}"));
        let sign_out = ghost(p, "settings-sign-out", "Sign out")
            .on_click(cx.listener(|_, _, _, cx| cx.emit(super::SettingsEvent::SignOut)));
        div()
            .flex()
            .flex_col()
            .child(label(p, "Profile").mb(px(10.)))
            .child(self.profile(p, cx))
            .child(
                div()
                    .mt(px(16.))
                    .flex()
                    .gap(px(14.))
                    .items_start()
                    .child(div().flex_1().child(field(p, "Name", &self.inputs().name)))
                    .child(div().flex_1().child(self.timezone(p, cx))),
            )
            .child(setting_label(p, "Personal meeting room"))
            .child(self.room_facts(p, cx))
            .child(setting_label(p, "Change password"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(field(p, "Current password", &self.inputs().pw_current))
                    .child(field(p, "New password", &self.inputs().pw_new))
                    .child(
                        div().flex().child(
                            primary(p, "password-save", "Update password", false)
                                .on_click(cx.listener(|this, _, window, cx| this.change_password(window, cx))),
                        ),
                    ),
            )
            .child(div().flex().items_center().justify_between().child(signed).child(div().mt(px(18.)).child(sign_out)))
    }
}
