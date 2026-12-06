//! Settings, Server, Email, as the web app's Email section (email.html): the
//! mail server that emails a link to set a forgotten password (mail.py), and
//! a test message to the admin. The password is never sent back; an empty
//! box keeps the one saved. Admins only.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Window, div, px};
use serde_json::json;

use super::SettingsPage;
use super::admin::chip;
use super::inputs::text;
use crate::palette::Palette;
use crate::ui::{field, ghost, hint, primary, setting_label};

const SECURITY: [(&str, &str); 3] = [
    ("starttls", "STARTTLS (usually port 587)"),
    ("tls", "TLS (usually port 465)"),
    ("none", "None (a server on this network)"),
];

impl SettingsPage {
    pub fn save_mail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mail) = self.data.as_ref().and_then(|d| d.admin.as_ref()).and_then(|a| a.mail.as_ref()) else {
            return;
        };
        let i = self.inputs();
        let body = json!({
            "host": text(&i.mail_host, cx),
            "port": text(&i.mail_port, cx),
            "security": mail.security,
            "from": text(&i.mail_from, cx),
            "username": text(&i.mail_username, cx),
            "password": i.mail_password.read(cx).value().to_string(),
        });
        i.mail_password.clone().update(cx, |i, cx| i.set_value("", window, cx));
        self.post("/admin/mail".into(), body, cx, |this, answer, cx| {
            let on = answer["mail"]["on"].as_bool().unwrap_or(false);
            this.say(if on { "Email settings saved." } else { "Email is off." }, cx);
            this.load(cx);
        });
    }

    fn send_test(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        self.post("/admin/mail/test".into(), json!({}), cx, |this, answer, cx| {
            let to = answer["to"].as_str().unwrap_or("you").to_owned();
            this.say(format!("Test message sent to {to}."), cx);
        });
    }

    pub fn email_pane(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(mail) = self.data.as_ref().and_then(|d| d.admin.as_ref()).and_then(|a| a.mail.clone()) else {
            return hint(p, "This server runs a Room from before email. Update the server to set a mail server.");
        };
        let i = self.inputs();
        let status =
            if mail.on { format!("Links in emails point at {}.", mail.links) } else { "Nothing is sent.".into() };
        let password = if mail.has_password { "Password, saved: leave empty to keep it" } else { "Password" };
        let row = |a: Div, b: Div| div().flex().gap(px(14.)).child(a.flex_1()).child(b.flex_1());
        let security = self.dropdown(
            p,
            ("mail-security", "Security"),
            SECURITY.iter().map(|(v, w)| ((*v).to_owned(), (*w).to_owned())).collect(),
            &mail.security,
            |this, value, _| {
                if let Some(mail) = this.data.as_mut().and_then(|d| d.admin.as_mut()).and_then(|a| a.mail.as_mut()) {
                    mail.security = value;
                }
            },
            cx,
        );
        let mut actions = div().mt(px(16.)).flex().gap(px(10.)).child(
            primary(p, "mail-save", "Save", false)
                .on_click(cx.listener(|this, _, window, cx| this.save_mail(window, cx))),
        );
        if mail.on {
            actions = actions.child(
                ghost(p, "mail-test", "Send a test message").on_click(cx.listener(|this, _, _, cx| this.send_test(cx))),
            );
        }
        div()
            .flex()
            .flex_col()
            .child(setting_label(p, "Mail server").mt(px(0.)))
            .child(hint(
                p,
                "With a mail server set, people who forget their password can have a link emailed from the sign-in page, on the web and in the app, that sets a new one. Without one, Room sends no email, and an admin sets new passwords in Users.",
            ))
            .child(div().mt(px(12.)).mb(px(16.)).flex().items_center().gap(px(8.)).child(chip(p, if mail.on { "On" } else { "Off" }, mail.on)).child(hint(p, status)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(row(field(p, "Server", &i.mail_host), field(p, "Port", &i.mail_port)))
                    .child(row(security, field(p, "From", &i.mail_from)))
                    .child(row(field(p, "Username", &i.mail_username), field(p, password, &i.mail_password))),
            )
            .child(actions)
            .child(div().mt(px(14.)).child(hint(
                p,
                "Links in emails point at the address you save this from: here, the server this app is signed in to. An empty server turns email off.",
            )))
    }
}
