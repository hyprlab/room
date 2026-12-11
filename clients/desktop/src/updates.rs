//! Updates, as Sparkle does them (room-core's update module finds and
//! fetches them). Soon after the app starts, and every few hours after, it
//! asks room.hyprlab.co for the newest Room on its channel: a beta follows
//! the betas and the stable releases, a stable release the stable ones. A
//! newer AppImage or Windows installer downloads in the background and is
//! checked; then a button at the sidebar's foot, as T3 Code has one,
//! restarts into it (update_ui.rs). Not clicked, it installs as the app
//! quits. A Flatpak updates through the desktop's Flatpak portal when the
//! button is clicked, which may ask for a password, then restarts. A copy
//! that can't update itself (run from cargo, or on another system) opens
//! the downloads site instead.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use gpui_kit::{App, Global};
use room_core::rt::io;
use room_core::update::{self, DOWNLOADS, Found};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The first look, once the app is up, and the time between looks.
const FIRST: Duration = Duration::from_secs(10);
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Step {
    #[default]
    Idle,
    Checking,
    UpToDate,
    /// The look failed: why, for a person.
    CheckFailed(String),
    /// Downloading or installing, with the share done in percent.
    Getting(u8),
    /// Downloaded and checked, or installed: it starts on a restart.
    Ready,
    /// Restarting into it.
    Installing,
    Failed(String),
}

/// What kind of copy this is, which decides how it updates.
#[derive(Clone, Debug, PartialEq)]
enum Kind {
    /// An AppImage, at this path, which the new one replaces.
    AppImage(PathBuf),
    #[cfg(target_os = "linux")]
    Flatpak,
    /// The installed Windows app, which the new installer replaces.
    Installed,
    /// Anything else: the downloads site.
    Other,
}

fn kind() -> Kind {
    if let Some(image) = std::env::var_os("APPIMAGE") {
        return Kind::AppImage(image.into());
    }
    #[cfg(target_os = "linux")]
    if update::flatpak::running_in() {
        return Kind::Flatpak;
    }
    if installed_on_windows() {
        return Kind::Installed;
    }
    Kind::Other
}

/// Whether this is the installed Windows app, where the installer puts it.
fn installed_on_windows() -> bool {
    if !cfg!(windows) {
        return false;
    }
    let (Ok(exe), Some(local)) = (std::env::current_exe(), std::env::var_os("LOCALAPPDATA")) else { return false };
    let installed = PathBuf::from(local).join("Programs").join("Room").join("room.exe");
    exe.to_string_lossy().eq_ignore_ascii_case(&installed.to_string_lossy())
}

#[derive(Default)]
pub struct Updates {
    /// The newest Room, once found newer than this app.
    pub found: Option<Found>,
    pub step: Step,
    /// The button was clicked: restart once the update is ready.
    restart_when_ready: bool,
}

impl Global for Updates {}

pub fn state(cx: &App) -> &Updates {
    cx.global::<Updates>()
}

fn change(cx: &mut App, f: impl FnOnce(&mut Updates)) {
    f(cx.global_mut::<Updates>());
    cx.refresh_windows();
}

/// Whether this copy updates itself, rather than sending you to the site.
pub fn can_install() -> bool {
    kind() != Kind::Other
}

/// Starts looking for updates in the background, every few hours, and
/// installs a downloaded one as the app quits.
pub fn start(cx: &mut App) {
    cx.set_global(Updates::default());
    clear();
    cx.on_app_quit(|cx| {
        if state(cx).step == Step::Ready
            && let Some(found) = state(cx).found.clone()
        {
            install_at_quit(&found);
        }
        async {}
    })
    .detach();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(FIRST).await;
        loop {
            cx.update(check);
            cx.background_executor().timer(EVERY).await;
        }
    })
    .detach();
}

/// Asks the site for the newest Room now, and downloads it in the
/// background where that's how this copy updates.
pub fn check(cx: &mut App) {
    if matches!(state(cx).step, Step::Checking | Step::Getting(_) | Step::Ready | Step::Installing) {
        return;
    }
    change(cx, |u| u.step = Step::Checking);
    cx.spawn(async move |cx| {
        let got = io(latest()).await.map(|newest| newest.filter(|f| update::newer(VERSION, &f.version)));
        cx.update(|cx| {
            change(cx, |u| match got {
                Ok(found) => {
                    u.step = if found.is_some() { Step::Idle } else { Step::UpToDate };
                    u.found = found;
                }
                Err(why) => u.step = Step::CheckFailed(why),
            });
            // A Flatpak updates only when asked: the portal may want a password.
            if state(cx).found.is_some() && matches!(kind(), Kind::AppImage(_) | Kind::Installed) {
                get(cx);
            }
        });
    })
    .detach();
}

async fn latest() -> Result<Option<Found>, String> {
    match kind() {
        Kind::Installed => update::latest_installer(VERSION).await,
        Kind::Other if cfg!(windows) => update::latest_installer(VERSION).await,
        Kind::Other if !cfg!(target_os = "linux") => Ok(None),
        _ => update::latest_appimage(VERSION).await,
    }
}

/// Where a downloaded update waits: beside the AppImage, on the same disk,
/// so it moves in at once; a Windows installer in the temporary folder.
fn staged(version: &str) -> Option<PathBuf> {
    match kind() {
        Kind::AppImage(image) => {
            let name = image.file_name()?.to_string_lossy().into_owned();
            Some(image.with_file_name(format!(".{name}.update")))
        }
        Kind::Installed => Some(std::env::temp_dir().join("Room-update").join(format!("Room-{version}.msi"))),
        _ => None,
    }
}

/// Fetches the found update: downloads and checks it, or for a Flatpak
/// installs it through the portal.
fn get(cx: &mut App) {
    let Some(found) = state(cx).found.clone() else { return };
    change(cx, |u| u.step = Step::Getting(0));
    let done = Arc::new(AtomicU8::new(0));
    let (kind, to, counter) = (kind(), staged(&found.version), done.clone());
    let task = io(async move {
        match (kind, found.file, to) {
            #[cfg(target_os = "linux")]
            (Kind::Flatpak, _, _) => update::flatpak::install(&counter).await,
            (_, Some(file), Some(to)) => update::get::download(&file, &to, &counter).await,
            _ => Err("This copy of Room can't update itself.".to_owned()),
        }
    });
    cx.spawn(async move |cx| {
        let step = match task.await {
            Ok(()) => Step::Ready,
            Err(why) => Step::Failed(why),
        };
        cx.update(|cx| {
            change(cx, |u| u.step = step);
            if state(cx).step == Step::Ready && state(cx).restart_when_ready {
                install(cx);
            }
        });
    })
    .detach();
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(Duration::from_millis(250)).await;
            let going = cx.update(|cx| {
                let going = matches!(state(cx).step, Step::Getting(_));
                if going {
                    change(cx, |u| u.step = Step::Getting(done.load(Ordering::Relaxed)));
                }
                going
            });
            if !going {
                break;
            }
        }
    })
    .detach();
}

/// The button: restarts into the ready update, or fetches it and then
/// restarts; opens the downloads site where the app can't update itself.
pub fn install(cx: &mut App) {
    if state(cx).found.is_none() || !can_install() {
        cx.open_url(DOWNLOADS);
        return;
    }
    match state(cx).step {
        Step::Ready => {
            change(cx, |u| u.step = Step::Installing);
            install_now(cx);
        }
        Step::Getting(_) | Step::Installing => change(cx, |u| u.restart_when_ready = true),
        _ => {
            change(cx, |u| u.restart_when_ready = true);
            get(cx);
        }
    }
}

/// Puts the update in place and starts it.
fn install_now(cx: &mut App) {
    let version = state(cx).found.as_ref().map(|f| f.version.clone()).unwrap_or_default();
    match kind() {
        Kind::AppImage(image) => match place(&image, &version) {
            Ok(()) => {
                cx.set_restart_path(image);
                cx.restart();
            }
            Err(why) => change(cx, |u| u.step = Step::Failed(why)),
        },
        Kind::Installed => match run_installer(&version, "/passive") {
            Ok(()) => cx.quit(),
            Err(why) => change(cx, |u| u.step = Step::Failed(why)),
        },
        #[cfg(target_os = "linux")]
        Kind::Flatpak => {
            cx.spawn(async move |cx| {
                let started = io(update::flatpak::start_newest()).await;
                cx.update(|cx| match started {
                    Ok(()) => cx.quit(),
                    Err(why) => change(cx, |u| u.step = Step::Failed(why)),
                });
            })
            .detach();
        }
        _ => cx.open_url(DOWNLOADS),
    }
}

/// As the app quits with an update downloaded: an AppImage takes its place
/// for the next start; an installer runs silently, opening nothing after.
/// A Flatpak's is installed already.
fn install_at_quit(found: &Found) {
    let done = match kind() {
        Kind::AppImage(image) => place(&image, &found.version),
        Kind::Installed => run_installer(&found.version, "/qn"),
        _ => Ok(()),
    };
    if let Err(why) = done {
        eprintln!("room: updates: {why}");
    }
}

/// Makes the downloaded AppImage runnable and puts it where the running
/// one is: the desktop entry and any shortcut keep working.
#[cfg(unix)]
fn place(image: &std::path::Path, version: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let staged = staged(version).ok_or("Only the AppImage updates itself this way.")?;
    let failed = |err: std::io::Error| format!("Room couldn't replace {}: {err}", image.display());
    std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755)).map_err(failed)?;
    std::fs::rename(&staged, image).map_err(failed)
}

#[cfg(not(unix))]
fn place(_: &std::path::Path, _: &str) -> Result<(), String> {
    Err("Only the AppImage updates itself this way.".to_owned())
}

/// Runs the downloaded installer: with its progress bar on a restart (it
/// opens Room again when done), silently at quit.
fn run_installer(version: &str, ui: &str) -> Result<(), String> {
    let msi = staged(version).ok_or("Only the installed app updates itself this way.")?;
    std::process::Command::new("msiexec")
        .arg("/i")
        .arg(msi)
        .arg(ui)
        .spawn()
        .map(drop)
        .map_err(|err| format!("Windows couldn't start the installer: {err}"))
}

/// Removes a download no quit installed: it comes again, newer perhaps.
fn clear() {
    match kind() {
        Kind::AppImage(_) => {
            if let Some(staged) = staged("") {
                let _ = std::fs::remove_file(staged);
            }
        }
        Kind::Installed => {
            let _ = std::fs::remove_dir_all(std::env::temp_dir().join("Room-update"));
        }
        _ => {}
    }
}
