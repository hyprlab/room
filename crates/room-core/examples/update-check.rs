//! What the app's updater would do, from the command line, against the
//! live downloads site: find the newest AppImage and Windows installer
//! newer than VERSION, download each, and check it (SHA-1 for the AppImage,
//! the site's Ed25519 signature for the installer). Nothing is installed.
//!
//!   cargo run -p room-core --example update-check -- 1.0.0-beta.0 /tmp/room-update-check

use std::sync::atomic::AtomicU8;

use room_core::update::{self, get};

fn main() {
    let mut args = std::env::args().skip(1);
    let running = args.next().unwrap_or_else(|| "0.0.0".into());
    let folder = std::path::PathBuf::from(args.next().unwrap_or_else(|| "/tmp/room-update-check".into()));
    room_core::rt::runtime().block_on(async {
        for (what, found) in [
            ("AppImage", update::latest_appimage(&running).await),
            ("installer", update::latest_installer(&running).await),
        ] {
            match found {
                Ok(Some(found)) if update::newer(&running, &found.version) => {
                    let Some(file) = found.file else {
                        println!("{what}: {} has no file this app can check", found.version);
                        continue;
                    };
                    let to = folder.join(file.url.rsplit('/').next().unwrap_or("download"));
                    let checked = get::download(&file, &to, &AtomicU8::new(0)).await;
                    println!("{what}: {} -> {} ({checked:?})", found.version, to.display());
                }
                Ok(other) => println!("{what}: nothing newer than {running} ({other:?})"),
                Err(why) => println!("{what}: {why}"),
            }
        }
    });
}
