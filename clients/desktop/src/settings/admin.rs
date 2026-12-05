//! Settings, Server, General and Security, as the web app's Admin and
//! Security sections (admin.html, security.html): sign-up, the limits on
//! meetings, and Cloudflare Turnstile. Turning Turnstile on means passing its
//! challenge, which only a browser shows, so that one step is done on the
//! website; turning it off is done here. Admins only.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, FontWeight, div, px};
use serde_json::json;

use super::SettingsPage;
use crate::palette::Palette;
use crate::ui::{check, field, ghost, hint, setting_label};

pub fn chip(p: &Palette, words: &str, lit: bool) -> Div {
    div()
        .px(px(7.))
        .rounded_full()
        .when(lit, |d| d.bg(p.accent).text_color(p.accent_ink))
        .when(!lit, |d| d.bg(p.field).text_color(p.muted))
        .text_size(px(11.))
        .font_weight(FontWeight::BOLD)
        .child(words.to_uppercase())
}

impl SettingsPage {
    pub fn general_pane(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(admin) = self.data.as_ref().and_then(|d| d.admin.clone()) else { return div() };
        let open = admin.registration;
        let inputs = self.inputs();
        div()
            .flex()
            .flex_col()
            .child(setting_label(p, "Sign-up").mt(px(0.)))
            .child(div().child(check(p, "reg-open", "Allow new account registration", open).on_click(cx.listener(move |this, _, _, cx| {
                this.post("/admin/registration".into(), json!({"open": !open}), cx, |this, _, cx| this.load(cx));
            }))))
            .child(div().mt(px(6.)).child(hint(p, "When off, only an admin adds accounts, in Users.")))
            .child(setting_label(p, "Meetings"))
            .child(
                div()
                    .flex()
                    .gap(px(14.))
                    .child(div().flex_1().child(field(p, "People per meeting, at most", &inputs.max)))
                    .child(div().flex_1().child(field(p, "Background work every (minutes)", &inputs.worker))),
            )
            .child(div().mt(px(8.)).child(hint(
                p,
                "More than 50 people in one meeting needs a fast machine and network. The background work ends meetings everyone has left; 0 minutes pauses it. Saved when you leave a box or press Enter.",
            )))
    }

    pub fn security_pane(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(admin) = self.data.as_ref().and_then(|d| d.admin.clone()) else { return div() };
        let ts = admin.turnstile;
        let status = match (ts.on, ts.source.as_deref()) {
            (_, Some("environment")) => "From the TURNSTILE_SITE_KEY and TURNSTILE_SECRET_KEY environment variables.",
            (true, _) => "Sign-in and sign-up show a challenge.",
            _ => "Sign-in and sign-up have no challenge.",
        };
        let server = self.account.as_ref().map(|a| a.server.url.trim_end_matches('/').to_owned()).unwrap_or_default();
        let security = format!("{server}/#settings-security");
        let mut actions = div().mt(px(14.)).flex().gap(px(10.)).child(
            ghost(p, "ts-website", if ts.on { "Change the keys on the website" } else { "Turn on, on the website" })
                .on_click(move |_, _, cx| cx.open_url(&security)),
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
            .child(div().mt(px(14.)).child(hint(p, "Turning it on proves the keys work with a challenge only a browser can show, so that one step is done on the website: the button opens its Security section.")))
    }
}
