//! Settings, Server, Users, as the web app's Admin section lists them:
//! adding an account, with a strong password the server makes and that is
//! temporary or permanent, and per account resetting its password, making it
//! an admin or not, and deleting it (pressed twice). Admins only.

use gpui_kit::prelude::*;
use gpui_kit::{ClipboardItem, Context, Div, ElementId, FontWeight, SharedString, Window, div, px};
use room_core::models::AdminUser;
use room_core::rt::io;
use serde_json::json;

use super::SettingsPage;
use super::admin::chip;
use super::inputs::text;
use crate::palette::Palette;
use crate::ui::{avatar, check, ghost, hint, icon_button, primary, setting_label, text_box, tip};

impl SettingsPage {
    pub fn add_user(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let i = self.inputs();
        let (name, email, password) = (text(&i.new_name, cx), text(&i.new_email, cx), text(&i.new_password, cx));
        let is_admin = self.open == Some("new-admin");
        let body = json!({
            "name": name, "username": email, "password": password, "is_admin": is_admin, "temporary": self.temporary,
        });
        for input in [i.new_name.clone(), i.new_email.clone()] {
            input.update(cx, |i, cx| i.set_value("", window, cx));
        }
        self.post("/admin/users".into(), body, cx, |this, _, cx| {
            this.say("User added.", cx);
            this.suggest_password(cx);
            this.load(cx);
        });
    }

    /// Another strong password from the server, for the Add user box.
    pub fn suggest_password(&mut self, cx: &mut Context<Self>) {
        let Some(account) = &self.account else { return };
        let server = account.server.clone();
        cx.spawn(async move |this, cx| {
            let answer = io(async move { server.get_value("/admin/password").await }).await;
            let _ = this.update(cx, |this, cx| {
                match answer {
                    Ok(value) => this.suggested = value["password"].as_str().map(str::to_owned),
                    Err(err) => this.error = Some(err.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn copy_password(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text(&self.inputs().new_password, cx)));
        self.say("Password copied.", cx);
    }

    pub fn reset_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.resetting else { return };
        let new = text(&self.inputs().reset_password, cx);
        self.inputs().reset_password.clone().update(cx, |i, cx| i.set_value("", window, cx));
        self.resetting = None;
        self.post(format!("/admin/users/{id}/password"), json!({"new": new}), cx, |this, _, cx| {
            this.say("Password reset.", cx);
        });
    }

    fn user_row(&self, p: &Palette, u: &AdminUser, cx: &mut Context<Self>) -> Div {
        let id = u.id;
        let key = |what: &str| ElementId::Name(SharedString::from(format!("user-{what}-{id}")));
        let meetings = if u.meetings == 1 { "1 meeting".to_owned() } else { format!("{} meetings", u.meetings) };
        let armed = self.deleting == Some(id);
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .py(px(8.))
            .border_b_1()
            .border_color(p.line)
            .child(avatar(&u.name, 32.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(14.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(u.name.clone())
                            .when(u.admin, |d| d.child(chip(p, "admin", true)))
                            .when(u.temporary_password, |d| d.child(chip(p, "temporary password", false)))
                            .when(u.you, |d| d.child(chip(p, "you", false))),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.5))
                            .text_color(p.faint)
                            .child(format!("{} · joined {} · {meetings}", u.email, u.joined)),
                    ),
            )
            .child(tip(icon_button(p, key("pw"), "key", 16.), "Reset password").on_click(cx.listener(
                move |this, _, _, cx| {
                    this.resetting = if this.resetting == Some(id) { None } else { Some(id) };
                    cx.notify();
                },
            )));
        if !u.you {
            let admin_now = u.admin;
            row = row
                .child(
                    tip(
                        icon_button(p, key("admin"), if admin_now { "shield" } else { "admin" }, 16.),
                        if admin_now { "Remove admin" } else { "Make admin" },
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.post(format!("/admin/users/{id}/toggle-admin"), json!({}), cx, |this, _, cx| {
                            this.load(cx)
                        });
                    })),
                )
                .child(if armed {
                    ghost(p, key("delete"), "Delete?").text_color(p.danger).border_color(p.danger).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.deleting = None;
                            this.post(format!("/admin/users/{id}/delete"), json!({}), cx, |this, _, cx| {
                                this.say("User deleted, with their meetings.", cx);
                                this.load(cx);
                            });
                        }),
                    )
                } else {
                    tip(icon_button(p, key("delete"), "delete", 16.), "Delete user").on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.deleting = Some(id);
                            cx.notify();
                        },
                    ))
                });
        }
        let mut block = div().child(row);
        if self.resetting == Some(id) {
            block = block.child(
                div()
                    .py(px(8.))
                    .flex()
                    .gap(px(8.))
                    .child(div().flex_1().child(text_box(p, &self.inputs().reset_password)))
                    .child(
                        primary(p, key("pw-save"), "Reset", false)
                            .on_click(cx.listener(|this, _, window, cx| this.reset_password(window, cx))),
                    ),
            );
        }
        block
    }

    pub fn users_pane(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(admin) = self.data.as_ref().and_then(|d| d.admin.clone()) else { return div() };
        let new_admin = self.open == Some("new-admin");
        let inputs = self.inputs();
        let password = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(div().flex_1().child(text_box(p, &inputs.new_password)))
            .child(
                tip(icon_button(p, "new-password", "refresh", 16.), "Make another password")
                    .on_click(cx.listener(|this, _, _, cx| this.suggest_password(cx))),
            )
            .child(
                tip(icon_button(p, "copy-password", "copy", 16.), "Copy password")
                    .on_click(cx.listener(|this, _, _, cx| this.copy_password(cx))),
            );
        let add = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(div().flex_1().child(text_box(p, &inputs.new_name)))
                    .child(div().flex_1().child(text_box(p, &inputs.new_email))),
            )
            .child(password)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(14.))
                    .child(check(p, "new-temporary", "Temporary", self.temporary).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.temporary = !this.temporary;
                            cx.notify();
                        },
                    )))
                    .child(check(p, "new-admin", "Admin", new_admin).on_click(cx.listener(move |this, _, _, cx| {
                        this.open = if new_admin { None } else { Some("new-admin") };
                        cx.notify();
                    })))
                    .child(
                        primary(p, "add-user", "Add user", false)
                            .on_click(cx.listener(|this, _, window, cx| this.add_user(window, cx))),
                    ),
            );
        div()
            .flex()
            .flex_col()
            .child(setting_label(p, "Add a user").mt(px(0.)))
            .child(add)
            .child(hint(
                p,
                "Copy the password to give it to them. A temporary password is replaced by their own at their first sign-in.",
            ).mt(px(10.)))
            .child(setting_label(p, format!("Everyone ({})", admin.users.len())))
            .child(div().children(admin.users.iter().map(|u| self.user_row(p, u, cx))))
    }
}
