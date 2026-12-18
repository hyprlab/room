//! Room for the desktop, drawn natively with GPUI: the host portal and
//! meetings of any Room server, through the same API as the web app
//! (docs/API.md) and the same media server (docs/DESKTOP.md).

// A window app on Windows, with no console window beside it.
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod account_box;
mod app;
#[cfg(target_os = "linux")]
mod appimage;
mod assets;
mod chrome;
mod dashboard;
mod downloads;
mod emoji;
mod home_page;
mod join_dialog;
mod lists;
mod meeting;
mod modal;
mod motion;
mod pages;
mod palette;
mod poll_dialog;
mod popover;
mod portal;
mod schedule_dialog;
mod settings;
mod sign_in;
mod sign_in_side;
mod store;
mod turn;
mod ui;
mod update_ui;
mod updates;
mod warp;

use gpui_kit::component::TitleBar;
use gpui_kit::{AppContext, Bounds, TitlebarOptions, WindowBounds, WindowDecorations, WindowOptions, px, size};
use room_core::accounts::Saved;

fn main() {
    room_core::logfile::start();
    // Its icon in the desktop's list of apps, for an AppImage, which no
    // package installs.
    #[cfg(target_os = "linux")]
    appimage::integrate();
    gpui_kit::application().with_assets(assets::Assets).run(|cx| {
        gpui_kit::init(cx);
        cx.set_app_identity("org.hyprlab.Room", "Room");
        assets::load_fonts(cx);
        let saved = Saved::load();
        cx.set_global(store::Store(saved));
        // Updates, as Sparkle does them (updates.rs).
        updates::start(cx);
        // The app draws its own title bar and window controls (chrome.rs).
        let options = WindowOptions {
            titlebar: Some(TitlebarOptions { title: Some("Room".into()), ..TitleBar::title_bar_options() }),
            window_decorations: Some(WindowDecorations::Client),
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1180.), px(760.)), cx))),
            window_min_size: Some(size(px(760.), px(520.))),
            app_id: Some("org.hyprlab.Room".into()),
            ..TitleBar::window_options()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            palette::apply(window, cx);
            cx.new(|cx| app::RoomApp::new(window, cx))
        })
        .expect("the window opens");
        // The app ends when its last window closes.
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
