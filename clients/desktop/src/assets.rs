//! Everything the app draws that isn't code: Inter, Room's icons (made from
//! the web app's by dev/icons.py), the logo, the app icon, and on Linux an
//! emoji font.

use std::borrow::Cow;

use gpui_kit::{App, AssetSource, Result, SharedString};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "assets"]
#[include = "icons/*.svg"]
#[include = "img/*"]
#[include = "fonts/*.ttf"]
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(file) = Self::get(path) {
            return Ok(Some(file.data));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(Self::iter().filter(|p| p.starts_with(path)).map(|p| p.to_string().into()).collect())
    }
}

/// One of the bundled fonts' files, such as "Inter-SemiBold.ttf", for
/// drawing outside the window (a saved whiteboard, a recording).
pub fn font_file(name: &str) -> Vec<u8> {
    Assets::get(&format!("fonts/{name}")).map(|f| f.data.into_owned()).unwrap_or_default()
}

/// Inter, and on Linux the emoji font (Noto Color Emoji as color bitmaps,
/// renamed by dev/emoji-font.py), since GPUI paints none of the emoji fonts
/// Linux systems ship. Windows and macOS have their own.
pub fn load_fonts(cx: &App) {
    let fonts = Assets::iter().filter(|p| p.starts_with("fonts/")).filter_map(|p| Assets::get(&p)).map(|f| f.data);
    #[cfg(target_os = "linux")]
    let fonts = fonts.chain([Cow::Borrowed(&include_bytes!("../assets/linux/RoomEmoji.ttf")[..])]);
    cx.text_system().add_fonts(fonts.collect()).expect("the bundled fonts load");
}

/// Text inside falls back to the emoji font for what Inter lacks.
pub fn emoji_fallback<E: gpui_kit::Styled>(mut el: E) -> E {
    if cfg!(target_os = "linux") {
        el.text_style().font_fallbacks = Some(gpui_kit::FontFallbacks::from_fonts(vec!["Room Emoji".into()]));
    }
    el
}
