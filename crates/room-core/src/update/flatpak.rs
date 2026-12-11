//! Updating a Flatpak from inside it, through the desktop's Flatpak portal
//! (org.freedesktop.portal.Flatpak): it installs the newest commit of the
//! app's branch from the remote it came from (room.hyprlab.co's
//! repository), and starts the newest version when the app restarts. The
//! running copy goes on as it was until then.

use std::collections::HashMap;
use std::os::fd::OwnedFd;
use std::sync::atomic::{AtomicU8, Ordering};

use ashpd::flatpak::update_monitor::{UpdateOptions, UpdateStatus};
use ashpd::flatpak::{CreateUpdateMonitorOptions, Flatpak, SpawnFlags, SpawnOptions};
use futures_util::StreamExt;

/// Whether this is a Flatpak: the sandbox puts its description at the root.
pub fn running_in() -> bool {
    std::path::Path::new("/.flatpak-info").exists()
}

/// Installs the newest version of this app's branch, counting the share
/// done in `done`; Ok once it is installed, ready for a restart.
pub async fn install(done: &AtomicU8) -> Result<(), String> {
    let failed = |err: ashpd::Error| {
        log::warn!("updates: flatpak portal: {err}");
        "The update couldn't be installed through Flatpak. Try again, or update Room from your software center."
            .to_owned()
    };
    let portal = Flatpak::new().await.map_err(failed)?;
    let monitor = portal.create_update_monitor(CreateUpdateMonitorOptions::default()).await.map_err(failed)?;
    let mut progress = monitor.receive_progress().await.map_err(failed)?;
    monitor.update(None, UpdateOptions::default()).await.map_err(failed)?;
    let result = loop {
        let Some(step) = progress.next().await else {
            break Err("The Flatpak portal stopped answering. Try again.".to_owned());
        };
        if let Some(share) = step.progress() {
            done.store(share.min(100) as u8, Ordering::Relaxed);
        }
        match step.status() {
            Some(UpdateStatus::Done | UpdateStatus::Empty) => break Ok(()),
            Some(UpdateStatus::Failed) => {
                let why = step.error_message().unwrap_or("it failed").to_owned();
                break Err(format!("Flatpak couldn't install the update: {why}"));
            }
            _ => {}
        }
    };
    let _ = monitor.close().await;
    result
}

/// Starts the newest installed version of the app, alongside this one,
/// which then quits.
pub async fn start_newest() -> Result<(), String> {
    let failed = |err: ashpd::Error| format!("Room couldn't start its new version: {err}");
    let portal = Flatpak::new().await.map_err(failed)?;
    let exe = std::env::current_exe().map_err(|err| format!("Room couldn't find itself: {err}"))?;
    let cwd = std::env::current_dir().unwrap_or_else(|_| "/".into());
    portal
        .spawn(
            cwd,
            &[exe],
            HashMap::<u32, OwnedFd>::new(),
            HashMap::new(),
            SpawnFlags::LatestVersion.into(),
            SpawnOptions::default(),
        )
        .await
        .map_err(failed)?;
    Ok(())
}
