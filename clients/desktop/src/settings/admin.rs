//! Admin and Security, as the web app's sections (admin.html,
//! security.html): registration, the instance's numbers, the users, and
//! Cloudflare Turnstile. Turning Turnstile on means passing its challenge,
//! which only a browser shows, so that is done on the website.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, SharedString, Window, div, px};
use room_core::models::AdminUser;
use serde_json::json;

use super::SettingsDialog;
use super::inputs::text;
use crate::palette::Palette;
use crate::ui::{avatar, check, field, ghost, hint, icon_button, primary, setting_label, text_box, tip};

fn chip(p: &Palette, words: &str, lit: bool) -> Div {
    div()
        .px(px(7.))
        .rounded_full()
        .when(lit, |d| d.bg(p.accent).text_color(p.accent_ink))
        .when(!lit, |d| d.bg(p.field).text_color(p.muted))
        .text_size(px(11.))
        .font_weight(FontWeight::BOLD)
        .child(words.to_uppercase())
}

impl SettingsDialog {
    pub fn add_user(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let i = self.inputs();
        let (name, email, password) = (text(&i.new_name, cx), text(&i.new_email, cx), text(&i.new_password, cx));
        let is_admin = self.open == Some("new-admin");
        let body = json!({"name": name, "username": email, "password": password, "is_admin": is_admin});
        for input in [i.new_name.clone(), i.new_email.clone(), i.new_password.clone()] {
            input.update(cx, |i, cx| i.set_value("", window, cx));
        }
        self.post("/admin/users".into(), body, cx, |this, _, cx| {
            this.say("User added.", cx);
            this.load(cx);
        });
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

    pub fn admin_pane(&self, p: &Palette, _: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(admin) = self.data.as_ref().and_then(|d| d.admin.clone()) else { return div() };
        let open = admin.registration;
        let new_admin = self.open == Some("new-admin");
        let inputs = self.inputs();
        let add = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(div().flex_1().child(text_box(p, &inputs.new_name)))
                    .child(div().flex_1().child(text_box(p, &inputs.new_email)))
                    .child(div().flex_1().child(text_box(p, &inputs.new_password))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(14.))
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
            .child(setting_label(p, "Instance").mt(px(0.)))
            .child(div().child(check(p, "reg-open", "Allow new account registration", open).on_click(cx.listener(move |this, _, _, cx| {
                this.post("/admin/registration".into(), json!({"open": !open}), cx, |this, _, cx| this.load(cx));
            }))))
            .child(
                div()
                    .mt(px(8.))
                    .flex()
                    .gap(px(14.))
                    .child(div().flex_1().child(field(p, "Background work every (minutes)", &inputs.worker)))
                    .child(div().flex_1().child(field(p, "People per meeting, at most", &inputs.max))),
            )
            .child(div().mt(px(8.)).child(hint(
                p,
                "The background work ends meetings everyone has left; 0 minutes pauses it. More than 50 people in one meeting needs a fast machine and network. Saved when you leave a box or press Enter.",
            )))
            .child(setting_label(p, "Users"))
            .child(add)
            .child(div().mt(px(10.)).children(admin.users.iter().map(|u| self.user_row(p, u, cx))))
    }

    pub fn security_pane(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(admin) = self.data.as_ref().and_then(|d| d.admin.clone()) else { return div() };
        let ts = admin.turnstile;
        let status = match (ts.on, ts.source.as_deref()) {
            (_, Some("environment")) => "From the TURNSTILE_SITE_KEY and TURNSTILE_SECRET_KEY environment variables.",
            (true, _) => "Sign-in and sign-up show a challenge.",
            _ => "Sign-in and sign-up have no challenge.",
        };
        let server = self.account.as_ref().map(|a| a.server.url.clone()).unwrap_or_default();
        let mut actions = div().mt(px(14.)).flex().gap(px(10.)).child(
            ghost(p, "ts-website", if ts.on { "Change the keys on the website" } else { "Turn on, on the website" })
                .on_click(move |_, _, cx| cx.open_url(&server)),
        );
        if ts.on && ts.source.as_deref() != Some("environment") {
            actions = actions.child(ghost(p, "ts-off", "Turn off").on_click(cx.listener(|this, _, _, cx| {
                this.post("/admin/turnstile/disable".into(), json!({}), cx, |this, _, cx| this.load(cx));
            })));
        }
        let facts = (!ts.site_key.is_empty()).then(|| {
            let secret = if ts.secret_hint.is_empty() {
                String::new()
            } else {
                format!(" · secret ends in {}", ts.secret_hint)
            };
            div().mt(px(10.)).text_size(px(13.5)).text_color(p.muted).child(format!("Site key {}{secret}", ts.site_key))
        });
        div()
            .flex()
            .flex_col()
            .child(setting_label(p, "Cloudflare Turnstile").mt(px(0.)))
            .child(hint(
                p,
                "Adds a Cloudflare challenge to the sign-in and sign-up pages, which stops most automated password guessing and sign-up spam. The app signs in without it; the sign-in throttle still applies.",
            ))
            .child(div().mt(px(12.)).flex().items_center().gap(px(8.)).child(chip(p, if ts.on { "On" } else { "Off" }, ts.on)).child(hint(p, status)))
            .children(facts)
            .child(actions)
            .child(div().mt(px(14.)).child(hint(p, "Turning it on proves the keys work with a challenge only a browser can show, so it is done in Settings on the website.")))
    }
}
