//! Room's design tokens (room/static/css/tokens.css), light and dark, as a
//! global the views read, and pushed into the component library's theme so
//! its text boxes match. Dark is the default, as on the web.

use gpui_kit::component::theme::Theme;
use gpui_kit::{App, Global, Hsla, Rgba, Window, WindowAppearance, px, rgb, rgba};

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub accent: Hsla,
    pub accent_ink: Hsla,
    pub danger: Hsla,
    pub bg: Hsla,
    pub panel: Hsla,
    pub surface: Hsla,
    pub field: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub line: Hsla,
    pub line_strong: Hsla,
    pub wash: Hsla,
    pub selected: Hsla,
    pub hover: Hsla,
    pub scrim: Hsla,
    // The meeting window's own (meeting.css), the same in both themes.
    pub stage: Hsla,
    pub tile: Hsla,
    pub tile_line: Hsla,
    pub leave: Hsla,
    pub live: Hsla,
    pub online: Hsla,
}

impl Global for Palette {}

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn ca(hex: u32) -> Hsla {
    let color: Rgba = rgba(hex);
    color.into()
}

pub fn light() -> Palette {
    Palette {
        dark: false,
        accent: c(0xFFD60A),
        accent_ink: c(0x171300),
        danger: c(0xAC362E),
        bg: c(0xF6F6F6),
        panel: c(0xEFEFEF),
        surface: c(0xFFFFFF),
        field: c(0xF3F3F3),
        ink: c(0x191919),
        muted: c(0x555555),
        faint: c(0x616161),
        line: c(0xE4E4E4),
        line_strong: c(0xD4D4D4),
        wash: ca(0xFFD60A2B),
        selected: c(0xE2E2E2),
        hover: c(0xE8E8E8),
        scrim: ca(0x19191966),
        stage: c(0x13181E),
        tile: c(0x1C232B),
        tile_line: c(0x2B333D),
        leave: c(0xD93A2F),
        live: c(0xE5484D),
        online: c(0x3DD68C),
    }
}

pub fn dark() -> Palette {
    Palette {
        dark: true,
        accent: c(0xF7DF1E),
        danger: c(0xEC7A70),
        bg: c(0x212830),
        panel: c(0x1B2128),
        surface: c(0x29313B),
        field: c(0x1E252D),
        ink: c(0xECEFF2),
        muted: c(0xB0B8C2),
        faint: c(0x9AA4AF),
        line: c(0x343D48),
        line_strong: c(0x45505D),
        wash: ca(0xF7DF1E1A),
        selected: ca(0xF7DF1E1A),
        hover: ca(0xF7DF1E1A),
        scrim: ca(0x080C1094),
        ..light()
    }
}

/// The person's choice: "dark" (the default), "light", or "system".
pub struct ThemePref(pub String);

impl Global for ThemePref {}

pub fn palette(cx: &App) -> Palette {
    *cx.global::<Palette>()
}

pub fn set_preference(pref: &str, window: &mut Window, cx: &mut App) {
    cx.set_global(ThemePref(pref.to_owned()));
    apply(window, cx);
}

/// The person's theme, or the system's light or dark appearance.
pub fn apply(window: &mut Window, cx: &mut App) {
    let system = matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
    let dark = match cx.try_global::<ThemePref>().map(|p| p.0.as_str()) {
        Some("light") => false,
        Some("system") => system,
        _ => true,
    };
    let p = if dark { self::dark() } else { light() };
    cx.set_global(p);
    let mode = if dark { WindowAppearance::Dark } else { WindowAppearance::Light };
    Theme::change(mode, None, cx);
    Theme::update(cx, |t| {
        t.font_family = "Inter".into();
        t.font_size = px(15.);
        t.radius = px(10.);
        t.window_radius = px(crate::chrome::RADIUS);
        t.colors.window_border = gpui_kit::transparent_black();
        t.colors.background = gpui_kit::transparent_black();
        t.colors.foreground = p.ink;
        t.colors.border = p.line_strong;
        t.colors.input = p.line;
        t.colors.ring = p.accent;
        t.colors.caret = p.accent;
        t.colors.selection = p.wash;
        t.colors.primary = p.accent;
        t.colors.primary_foreground = p.accent_ink;
        t.colors.muted_foreground = p.faint;
        t.colors.accent = p.hover;
        t.colors.accent_foreground = p.ink;
        t.colors.popover = p.surface;
        t.colors.popover_foreground = p.ink;
        t.colors.scrollbar_thumb = p.line_strong;
    });
    window.refresh();
}
