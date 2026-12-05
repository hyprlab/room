//! An AppImage enters the desktop's list of apps, as an installed app does.
//!
//! GNOME and other desktops find a window's icon through a desktop file
//! named for the app's id (org.hyprlab.Room). An AppImage carries its own only inside the image,
//! where no desktop looks, so its windows had a generic icon. On each start
//! it writes that file, pointing at wherever the image now is, to the
//! user's applications folder, and its icon to the user's icon theme. A file
//! that already says the same is left alone. Outside an AppImage nothing is
//! written: a package installs its own.

use std::path::{Path, PathBuf};

const APP_ID: &str = "org.hyprlab.Room";
const ENTRY: &str = include_str!("../packaging/linux/org.hyprlab.Room.desktop");
const ICON: &[u8] = include_bytes!("../assets/img/icon-512.png");

/// Writes the desktop file and icon, if this is an AppImage. Before the
/// first window: GNOME matches a window to its app when the window appears,
/// and one that appears first keeps a generic icon.
pub fn integrate() {
    let Some(image) = std::env::var_os("APPIMAGE").map(PathBuf::from) else {
        return;
    };
    if let Err(err) = write_files(&image) {
        eprintln!("room: couldn't add Room to the desktop's apps: {err}");
    }
}

fn write_files(image: &Path) -> std::io::Result<()> {
    let Some(data) = directories::BaseDirs::new().map(|d| d.data_dir().to_path_buf()) else {
        return Ok(());
    };
    let apps = data.join("applications");
    let theme = data.join("icons/hicolor");
    let icon = theme.join("512x512/apps").join(format!("{APP_ID}.png"));
    write_if_changed(&icon, ICON)?;
    outdate_cache(&theme, &icon)?;
    if write_if_changed(&apps.join(format!("{APP_ID}.desktop")), entry(image).as_bytes())? {
        // Desktops that lack the tool read the folder; it needn't hold up the window.
        std::thread::spawn(move || {
            let _ = std::process::Command::new("update-desktop-database").arg(&apps).status();
        });
    }
    Ok(())
}

/// The packaged desktop file, starting this image.
fn entry(image: &Path) -> String {
    let exec = format!("Exec={} %U", quoted(&image.to_string_lossy()));
    ENTRY
        .lines()
        .map(|line| if line.starts_with("Exec=") { exec.as_str() } else { line })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// A path as a desktop file's Exec takes it: in quotes, with `"`, `` ` ``,
/// `$` and `\` escaped, and `%` doubled.
pub fn quoted(path: &str) -> String {
    let mut out = String::from("\"");
    for ch in path.chars() {
        match ch {
            '"' | '`' | '$' | '\\' => out.extend(['\\', ch]),
            '%' => out.push_str("%%"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

/// Has GTK, and GNOME Shell's copy of it, look at the theme again: they
/// notice icons only when the theme's folder itself changes (to the
/// second), not the size folder an icon goes in, and they trust a cache made
/// no earlier than that folder. An icon written since the folder last
/// changed is unseen, the window's icon generic, so the folder is touched.
fn outdate_cache(theme: &Path, icon: &Path) -> std::io::Result<()> {
    let at = |p: &Path| std::fs::metadata(p)?.modified();
    if at(icon)? >= at(theme)? {
        std::fs::File::open(theme)?.set_modified(std::time::SystemTime::now())?;
    }
    Ok(())
}

/// Writes `bytes` unless the file holds them already; whether it wrote.
fn write_if_changed(path: &Path, bytes: &[u8]) -> std::io::Result<bool> {
    if std::fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(false);
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, bytes)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_starts_the_image() {
        let text = entry(Path::new("/home/a b/Room $1.AppImage"));
        assert!(text.contains("\nExec=\"/home/a b/Room \\$1.AppImage\" %U\n"));
        assert!(text.contains("\nIcon=org.hyprlab.Room\n"));
        assert_eq!(text.matches("Exec=").count(), 1);
    }

    #[test]
    fn a_new_icon_outdates_the_theme() {
        let theme = std::env::temp_dir().join(format!("room-theme-{}", std::process::id()));
        let icon = theme.join("512x512/apps/org.hyprlab.Room.png");
        write_if_changed(&icon, b"png").unwrap();
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1);
        std::fs::File::open(&theme).unwrap().set_modified(old).unwrap();
        outdate_cache(&theme, &icon).unwrap();
        let touched = std::fs::metadata(&theme).unwrap().modified().unwrap();
        assert!(touched >= std::fs::metadata(&icon).unwrap().modified().unwrap());
        std::fs::remove_dir_all(&theme).unwrap();
    }

    #[test]
    fn percent_signs_are_doubled() {
        assert_eq!(quoted("/x/100%.AppImage"), "\"/x/100%%.AppImage\"");
    }
}
