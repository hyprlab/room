//! The meeting's dialogs, over the whole window as the web app's are
//! (meeting/dialogs.html): Meeting information to begin with, and each
//! dialog a feature brings. One is open at a time; Escape or a click
//! outside closes it.

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, ClipboardItem, Context, Div, ElementId, FontWeight, SharedString, Window, div, px};

use super::MeetingView;
use crate::palette::Palette;
use crate::ui::{danger, ghost, icon, label, menu_choice, primary, select_box};

/// `text` made safe for a link's query, as encodeURIComponent makes it.
fn encoded(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// A dialog open over the meeting.
#[derive(Clone, PartialEq)]
pub enum Dialog {
    Info,
    /// Leave the meeting?, with a host's End for all and Assign and leave.
    Leave,
    /// Rename someone, by identity (myself included).
    Rename(String),
    Claim,
    /// The host asks me to unmute ("unmute") or start my video ("video"),
    /// and who asks.
    Ask(String, String),
    Confirm(super::asks::Question),
    /// Create breakout rooms (rooms.rs).
    Rooms,
    /// A poll to answer, its thanks, or its results (polls.rs).
    Poll,
    /// Connection statistics (stats.rs).
    Stats,
    /// The meeting's own Settings (msettings.rs).
    Settings,
}

impl MeetingView {
    pub fn open_dialog(&mut self, dialog: Dialog, cx: &mut Context<Self>) {
        self.close_pop(cx);
        self.dialog_pick = None;
        self.dialog_list = false;
        self.dialog = Some(dialog);
        cx.notify();
    }

    pub fn close_dialog(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        cx.notify();
    }

    /// The link that joins this meeting, with its passcode when known.
    pub fn invite_link(&self) -> String {
        let mut link = format!("{}/j/{}", self.target.server.url, self.target.code);
        if !self.meta.passcode.is_empty() {
            link.push_str(&format!("?pwd={}", self.meta.passcode));
        }
        link
    }

    fn pretty(&self) -> String {
        self.config.as_ref().map(|c| c.pretty.clone()).unwrap_or_else(|| self.target.code.clone())
    }

    fn topic(&self) -> String {
        if self.meta.topic.is_empty() {
            self.config.as_ref().map(|c| c.topic.clone()).unwrap_or_default()
        } else {
            self.meta.topic.clone()
        }
    }

    /// The invitation as the web app writes it (m-settings.js invitation).
    pub fn invitation(&self) -> String {
        let host = if self.meta.host.is_empty() { "The host" } else { &self.meta.host };
        let mut lines = vec![
            format!("{host} is inviting you to a meeting."),
            String::new(),
            format!("Topic: {}", self.topic()),
            String::new(),
            "Join from a browser, no account or app needed:".into(),
            self.invite_link(),
            String::new(),
            format!("Meeting ID: {}", self.pretty()),
        ];
        if !self.meta.passcode.is_empty() {
            lines.push(format!("Passcode: {}", self.meta.passcode));
        }
        lines.join("\n")
    }

    fn passcode_text(&self) -> String {
        match (&self.meta.passcode, self.config.as_ref().is_some_and(|c| c.needs_passcode)) {
            (code, _) if !code.is_empty() => code.clone(),
            (_, true) => "Included in the link".into(),
            _ => "Not needed".into(),
        }
    }

    /// The server's address, without its scheme, as a browser's bar shows it.
    fn server_name(&self) -> String {
        let url = &self.target.server.url;
        url.split_once("://").map_or(url.as_str(), |(_, rest)| rest).trim_end_matches('/').to_owned()
    }

    fn info_dialog(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let fact = |k: &str, v: Div| {
            div()
                .flex()
                .gap(px(14.))
                .text_size(px(14.))
                .child(div().w(px(110.)).flex_none().text_color(p.faint).child(k.to_owned()))
                .child(v.flex_1().min_w_0())
        };
        let text = |v: String| div().child(v);
        let code = div().flex().flex_col().gap(px(4.)).child(
            div().font_weight(FontWeight::BOLD).child(self.security_code()),
        ).child(div().text_size(px(12.5)).text_color(p.faint).child(
            "Everyone in the meeting sees the same code. Compare it aloud: if someone's differs, someone may be listening in.",
        ));
        let mail = format!(
            "mailto:?subject={}&body={}",
            encoded(&format!("Invitation: {}", self.topic())),
            encoded(&self.invitation())
        );
        let actions = div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .child(
                primary(p, "info-copy-link", "", false)
                    .child(icon("copy", 16., p.accent_ink))
                    .child("Copy invite link")
                    .on_click(cx.listener(|this, _, _, cx| this.copy_invite(cx))),
            )
            .child(ghost(p, "info-copy-text", "Copy invitation").h(px(42.)).px(px(18.)).text_size(px(14.5)).on_click(
                cx.listener(|this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(this.invitation()));
                    this.say("Invitation copied", cx);
                }),
            ))
            .child(
                ghost(p, "info-email", "Email")
                    .h(px(42.))
                    .px(px(18.))
                    .text_size(px(14.5))
                    .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&mail))),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(fact("Meeting ID", text(self.pretty())))
            .child(fact("Host", text(self.meta.host.clone())))
            .child(fact("Passcode", text(self.passcode_text())))
            .child(fact("Invite link", text(self.invite_link())))
            .child(fact("Server", text(self.server_name())))
            .child(fact(
                "Encryption",
                text("End-to-end: audio, video, chat and files are sealed on each person's computer, and this server can't open them".into()),
            ))
            .child(fact("Security code", code))
            .child(div().pt(px(8.)).child(actions))
    }

    /// A drop-down in a dialog, as a form's select: `options` as (value,
    /// words), `self.dialog_pick` the one chosen; its list opens under it.
    fn dialog_select(
        &self,
        p: &Palette,
        key: &'static str,
        options: Vec<(String, String)>,
        cx: &mut Context<Self>,
    ) -> Div {
        let chosen = self.dialog_pick.clone().or_else(|| options.first().map(|o| o.0.clone())).unwrap_or_default();
        let words = options.iter().find(|o| o.0 == chosen).map(|o| o.1.clone()).unwrap_or_default();
        let open = self.dialog_list;
        let list = open.then(|| {
            div()
                .id(ElementId::Name(SharedString::from(format!("{key}-list"))))
                .absolute()
                .top(px(46.))
                .left_0()
                .right_0()
                .p(px(6.))
                .rounded(px(12.))
                .bg(p.raised)
                .border_1()
                .border_color(p.line_strong)
                .shadow_lg()
                .max_h(px(240.))
                .overflow_y_scroll()
                .occlude()
                .children(options.into_iter().map(|(value, words)| {
                    let on = value == chosen;
                    menu_choice(p, ElementId::Name(SharedString::from(format!("{key}-{value}"))), words, on).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.dialog_pick = Some(value.clone());
                            this.dialog_list = false;
                            cx.notify();
                        }),
                    )
                }))
        });
        div()
            .relative()
            .child(select_box(p, key, words, open).on_click(cx.listener(|this, _, _, cx| {
                this.dialog_list = !this.dialog_list;
                cx.notify();
            })))
            .children(list)
    }

    /// Everyone but me, who could be the next host.
    fn others(&self) -> Vec<(String, String)> {
        self.people.iter().filter(|p| !p.local).map(|p| (p.identity.clone(), p.name.clone())).collect()
    }

    /// Hands the meeting to whoever is chosen, then leaves.
    fn assign_and_leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.dialog_pick.clone().or_else(|| self.others().first().map(|o| o.0.clone())) else {
            return;
        };
        let (server, code) = (self.target.server.clone(), self.target.code.clone());
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let done = room_core::rt::io(async move {
                server.act(&code, "role", serde_json::json!({"target": target, "role": "host"})).await
            })
            .await;
            let _ = handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |this, cx| match done {
                    Ok(_) => this.leave(false, window, cx),
                    Err(err) => this.say(err.to_string(), cx),
                });
            });
        })
        .detach();
    }

    fn leave_dialog(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let full = |b: gpui_kit::Stateful<Div>| b.w_full();
        let leave = full(danger(p, "leave-confirm", "Leave meeting"))
            .on_click(cx.listener(|this, _, window, cx| this.leave(false, window, cx)));
        if !self.is_host() {
            return div().flex().flex_col().gap(px(12.)).child(leave);
        }
        let others = self.others();
        let pick = (!others.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(div().flex().flex_col().gap(px(7.)).child(label(p, "New host")).child(self.dialog_select(
                    p,
                    "leave-new-host",
                    others,
                    cx,
                )))
                .child(
                    full(ghost(p, "leave-assign", "Assign and leave").h(px(42.)).justify_center())
                        .on_click(cx.listener(|this, _, window, cx| this.assign_and_leave(window, cx))),
                )
        });
        let end = full(primary(p, "leave-end", "End meeting for all", false))
            .bg(p.leave)
            .text_color(gpui_kit::white())
            .on_click(cx.listener(|this, _, window, cx| this.leave(true, window, cx)));
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .text_size(px(13.5))
                    .text_color(p.muted)
                    .child("Everyone else can stay if you pick a new host first."),
            )
            .children(pick)
            .child(end)
            .child(leave)
    }

    /// The open dialog over everything, dimming the meeting under it.
    pub fn dialog_layer(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let open = self.dialog.clone()?;
        let weak = cx.entity().downgrade();
        let close = move |_: &mut Window, cx: &mut gpui_kit::App| {
            let _ = weak.update(cx, |this, cx| this.close_dialog(cx));
        };
        let card = match open {
            Dialog::Ask(what, from) => {
                let title = if what == "video" {
                    "The host asks you to start your video"
                } else {
                    "The host asks you to unmute"
                };
                crate::modal::question(p, title, 420., self.ask_dialog(p, &what, &from, cx))
            }
            Dialog::Confirm(q) => crate::modal::question(p, q.title.clone(), 420., self.confirm_dialog(p, &q, cx)),
            other => {
                let (title, width, body) = match other {
                    Dialog::Info => (self.topic(), 520., self.info_dialog(p, cx)),
                    Dialog::Leave => ("Leave the meeting?".into(), 420., self.leave_dialog(p, cx)),
                    Dialog::Rename(_) => ("Rename".into(), 420., self.rename_dialog(p, cx)),
                    Dialog::Rooms => ("Create breakout rooms".into(), 560., self.rooms_dialog(p, cx)),
                    Dialog::Poll => (self.poll_title(), 560., self.poll_dialog(p, cx)),
                    Dialog::Stats => ("Connection statistics".into(), 560., self.stats_dialog(p)),
                    Dialog::Settings => ("Settings".into(), 600., self.settings_dialog(p, cx)),
                    _ => ("Claim host".into(), 420., self.claim_dialog(p, cx)),
                };
                crate::modal::dialog(p, title, width, close.clone(), body)
            }
        };
        Some(crate::modal::layer(p, crate::chrome::inner_radius(window), &self.focus, close, card))
    }
}

#[cfg(test)]
mod tests {
    use super::encoded;

    #[test]
    fn a_link_carries_any_text() {
        assert_eq!(encoded("Topic: a/b c\n"), "Topic%3A%20a%2Fb%20c%0A");
        assert_eq!(encoded("é"), "%C3%A9");
    }
}
