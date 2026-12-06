//! Room's design tokens (room/static/css/tokens.css), as a global the views
//! read, and pushed into the component library's theme so its text boxes
//! match. Room has one theme, dark, as on the web.

use gpui_kit::component::theme::Theme;
use gpui_kit::{App, Global, Hsla, Rgba, Window, WindowAppearance, px, rgb, rgba};

#[derive(Clone, Copy)]
pub struct Palette {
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
    // The meeting window's own (meeting.css).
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

/// Room's one theme, dark (tokens.css).
pub fn room() -> Palette {
    Palette {
        accent: c(0xF7DF1E),
        accent_ink: c(0x171300),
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
        stage: c(0x13181E),
        tile: c(0x1C232B),
        tile_line: c(0x2B333D),
        leave: c(0xD93A2F),
        live: c(0xE5484D),
        online: c(0x3DD68C),
    }
}

pub fn palette(cx: &App) -> Palette {
    *cx.global::<Palette>()
}

/// The palette, as a global, and the component library's theme to match.
pub fn apply(window: &mut Window, cx: &mut App) {
    let p = room();
    cx.set_global(p);
    Theme::change(WindowAppearance::Dark, None, cx);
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
