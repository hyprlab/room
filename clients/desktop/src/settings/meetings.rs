//! Meetings, as the web app's section (settings/meetings.html): how new
//! meetings start out. And the drop-down the settings window uses, which
//! opens in place under its box.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, FontWeight, SharedString, div, px};
use serde_json::{Value, json};

use super::SettingsDialog;
use crate::palette::Palette;
use crate::ui::{check, hint, label, select_box, setting_label};

const JOINING: [&str; 7] = [
    "waiting_room",
    "join_before_host",
    "auth_only",
    "mute_on_entry",
    "host_video",
    "participant_video",
    "sound_on_join",
];
const IN_MEETING: [&str; 13] = [
    "allow_unmute",
    "allow_video",
    "allow_rename",
    "multi_share",
    "file_transfer",
    "reactions",
    "whiteboard",
    "annotation",
    "polls",
    "captions",
    "breakout_rooms",
    "focus_mode",
    "show_count",
];
const SHARE: [(&str, &str); 2] = [("all", "Everyone"), ("host", "Hosts only")];
const CHAT: [(&str, &str); 4] = [
    ("all", "Everyone, publicly and privately"),
    ("public", "Everyone, publicly"),
    ("host", "Hosts only"),
    ("none", "No one"),
];
const RECORD: [(&str, &str); 2] = [("host", "Hosts, and people they allow"), ("all", "Everyone")];

pub type Pick = fn(&mut SettingsDialog, String, &mut Context<SettingsDialog>);

impl SettingsDialog {
    /// A labeled drop-down named `name`: `options` as (value, words), the
    /// one chosen marked; `pick` gets the value chosen.
    pub fn dropdown(
        &self,
        p: &Palette,
        (name, title): (&'static str, &str),
        options: Vec<(String, String)>,
        current: &str,
        pick: Pick,
        cx: &mut Context<Self>,
    ) -> Div {
        let open = self.open == Some(name);
        let words = options.iter().find(|(v, _)| v == current).map_or(current.to_owned(), |(_, w)| w.clone());
        let mut column = div().flex().flex_col().gap(px(7.)).child(label(p, title.to_owned())).child(
            select_box(p, ElementId::Name(SharedString::from(format!("dd-{name}"))), words, open).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.open = if open { None } else { Some(name) };
                    cx.notify();
                }),
            ),
        );
        if open {
            let rows = options.into_iter().enumerate().map(|(i, (value, words))| {
                let chosen = value == current;
                div()
                    .id(ElementId::Name(SharedString::from(format!("dd-{name}-{i}"))))
                    .px(px(10.))
                    .py(px(7.))
                    .rounded(px(7.))
                    .text_size(px(14.))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.hover))
                    .when(chosen, |d| d.font_weight(FontWeight::BOLD))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open = None;
                        pick(this, value.clone(), cx);
                        cx.notify();
                    }))
                    .child(words)
            });
            column = column.child(
                div()
                    .p(px(5.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(p.line_strong)
                    .bg(p.surface)
                    .flex()
                    .flex_col()
                    .children(rows),
            );
        }
        column
    }

    /// A check box for one preference or meeting default, saved when changed.
    pub fn flag_row(&self, p: &Palette, group: &'static str, key: &str, cx: &mut Context<Self>) -> Div {
        let Some(data) = &self.data else { return div() };
        let labels = if group == "prefs" { &data.pref_labels } else { &data.option_labels };
        let words = labels.get(key).cloned().unwrap_or_else(|| key.replace('_', " "));
        let on = self.flag(group, key);
        let key = key.to_owned();
        let id = ElementId::Name(SharedString::from(format!("{group}-{key}")));
        div().child(check(p, id, words, on).on_click(cx.listener(move |this, _, _, cx| {
            this.set(group, key.clone(), Value::Bool(!on), cx);
        })))
    }

    fn option_text(&self, key: &str) -> String {
        let value = self.data.as_ref().and_then(|d| d.defaults.get(key));
        value.and_then(Value::as_str).unwrap_or_default().to_owned()
    }

    pub fn meetings_pane(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let owned =
            |list: &[(&str, &str)]| list.iter().map(|(v, w)| ((*v).to_owned(), (*w).to_owned())).collect::<Vec<_>>();
        let set = |key: &'static str| -> Pick {
            match key {
                "share" => |this, v, cx| this.set("defaults", "share".into(), json!(v), cx),
                "chat" => |this, v, cx| this.set("defaults", "chat".into(), json!(v), cx),
                _ => |this, v, cx| this.set("defaults", "record".into(), json!(v), cx),
            }
        };
        let selects = div()
            .flex()
            .flex_wrap()
            .gap(px(14.))
            .child(div().w(px(300.)).child(self.dropdown(
                p,
                ("share", "Who can share their screen"),
                owned(&SHARE),
                &self.option_text("share"),
                set("share"),
                cx,
            )))
            .child(div().w(px(300.)).child(self.dropdown(
                p,
                ("chat", "Chat"),
                owned(&CHAT),
                &self.option_text("chat"),
                set("chat"),
                cx,
            )))
            .child(div().w(px(300.)).child(self.dropdown(
                p,
                ("record", "Who can record"),
                owned(&RECORD),
                &self.option_text("record"),
                set("record"),
                cx,
            )));
        div()
            .flex()
            .flex_col()
            .child(hint(
                p,
                "How new meetings start out. Each meeting can still be changed when it is scheduled, and the host can change most of these during the meeting.",
            ))
            .child(setting_label(p, "Joining"))
            .children(JOINING.iter().map(|k| self.flag_row(p, "defaults", k, cx)))
            .child(setting_label(p, "In the meeting"))
            .child(selects)
            .child(div().mt(px(8.)).children(IN_MEETING.iter().map(|k| self.flag_row(p, "defaults", k, cx))))
    }
}
