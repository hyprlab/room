//! Backgrounds, as the web app's (m-background.js): none, blur, strong
//! blur, one of the pictures, or one of my own, chosen in Settings and
//! applied to my camera whenever it runs (room-core's background.rs does
//! the work). My own picture is kept on this computer, as the web app keeps
//! it in the browser.

use std::path::PathBuf;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, ElementId, ObjectFit, PathPromptOptions, SharedString, div, img, px};
use serde_json::json;

use super::MeetingView;
use crate::palette::Palette;

/// The pictures to choose from, as the web app has them.
pub const IMAGES: [&str; 6] = ["studio", "office", "dusk", "forest", "ocean", "night"];

/// Where my own picture is kept.
pub fn custom_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("org", "hyprlab", "room").map(|d| d.config_dir().join("background.jpg"))
}

fn titled(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}

impl MeetingView {
    /// The background chosen: "none", "blur-light", "blur-strong",
    /// "img:<name>" or "custom".
    pub fn background(&self) -> String {
        self.pref("background").as_str().unwrap_or("none").to_owned()
    }

    fn choose_background(&mut self, id: String, cx: &mut Context<Self>) {
        self.set_pref("background", json!(id), cx);
    }

    /// Tells the camera what to do with what's behind me.
    pub fn apply_background(&self) {
        let choice = self.background();
        let picture: Option<Vec<u8>> = match choice.strip_prefix("img:") {
            Some(name) => crate::assets::Assets::get(&format!("img/bg-{name}.svg")).map(|f| f.data.into_owned()),
            None => None,
        };
        let custom = (choice == "custom").then(custom_path).flatten();
        let low_light = self.pref("low_light").as_bool().unwrap_or(false);
        let effect = room_core::background::Effect::from_choice(&choice, picture, custom, low_light);
        room_core::background::set(effect);
    }

    /// Asks for a picture, keeps it as mine, and uses it.
    fn upload_background(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Use this picture".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let kept = room_core::rt::io(async move {
                let to = custom_path().ok_or("There's nowhere to keep it on this computer.")?;
                room_core::background::keep_picture(&path, &to)
            })
            .await;
            let _ = this.update(cx, |this, cx| match kept {
                Ok(()) => this.choose_background("custom".into(), cx),
                Err(err) => this.say(err, cx),
            });
        })
        .detach();
    }

    fn background_tile(
        &self,
        p: &Palette,
        id: &str,
        words: &str,
        thumb: Option<gpui_kit::AnyElement>,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<Div> {
        let on = self.background() == id;
        let choice = id.to_owned();
        div()
            .id(ElementId::Name(SharedString::from(format!("bg-{id}"))))
            .h(px(60.))
            .rounded(px(10.))
            .border_2()
            .border_color(if on { p.accent } else { p.line })
            .bg(p.field)
            .overflow_hidden()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.5))
            .text_color(if on { p.ink } else { p.muted })
            .hover(|s| s.border_color(p.line_strong))
            .on_click(cx.listener(move |this, _, _, cx| this.choose_background(choice.clone(), cx)))
            .map(|d| match thumb {
                Some(t) => d.child(t),
                None => d.child(words.to_owned()),
            })
    }

    pub fn background_choices(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut tiles = vec![
            self.background_tile(p, "none", "None", None, cx),
            self.background_tile(p, "blur-light", "Blur", None, cx),
            self.background_tile(p, "blur-strong", "Strong blur", None, cx),
        ];
        for name in IMAGES {
            let thumb = img(format!("img/bg-{name}.svg")).size_full().object_fit(ObjectFit::Cover).into_any_element();
            tiles.push(self.background_tile(p, &format!("img:{name}"), &titled(name), Some(thumb), cx));
        }
        if let Some(path) = custom_path().filter(|p| p.exists()) {
            let thumb = img(path).size_full().object_fit(ObjectFit::Cover).into_any_element();
            tiles.push(self.background_tile(p, "custom", "My picture", Some(thumb), cx));
        }
        let add = div()
            .id("bg-add")
            .h(px(60.))
            .rounded(px(10.))
            .border_2()
            .border_dashed()
            .border_color(p.line)
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.5))
            .text_color(p.muted)
            .on_click(cx.listener(|this, _, _, cx| this.upload_background(cx)))
            .child("Upload a picture");
        tiles.push(add);
        // Five to a row, as the web's grid of 96-pixel choices.
        div().flex().flex_wrap().gap(px(8.)).children(tiles.into_iter().map(|t| t.w(px(102.))))
    }
}
