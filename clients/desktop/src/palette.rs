//! Room's design tokens (room/static/css/tokens.css), as a global the views
//! read, and pushed into the component library's theme so its text boxes
//! match. Room has one theme, dark, as on the web: neutral greys, as Flaq's
//! dark theme, with the accent kept for the mark and what is chosen.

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
    /// A surface under the pointer: `surface` lifted, opaque.
    pub raised: Hsla,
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
        bg: c(0x202020),
        panel: c(0x1A1A1A),
        surface: c(0x292929),
        field: c(0x222222),
        ink: c(0xECECEC),
        muted: c(0xB0B0B0),
        faint: c(0x9A9A9A),
        line: c(0x373737),
        line_strong: c(0x474747),
        wash: ca(0xFFFFFF12),
        selected: ca(0xFFFFFF17),
        hover: ca(0xFFFFFF0F),
        raised: c(0x323232),
        scrim: ca(0x00000094),
        stage: c(0x161616),
        tile: c(0x222222),
        tile_line: c(0x2E2E2E),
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
        t.colors.selection = p.accent.opacity(0.28);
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
