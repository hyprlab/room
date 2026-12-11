//! Updates of the desktop app, as Sparkle finds them: what the downloads
//! site (room.hyprlab.co, a Flatout) publishes about the newest Room, the
//! download of it, checked against what the site published, and on Linux
//! the Flatpak portal that updates a Flatpak in place. No UI: the app's
//! updates.rs runs this and shows it.
//!
//! - An AppImage reads the site's zsync file for its channel and this
//!   machine's processor, which names the newest AppImage, its size and
//!   SHA-1 (feed.rs), and downloads it beside itself (get.rs).
//! - A Windows install reads the site's WinSparkle feed, whose installers
//!   carry the site's Ed25519 signature, checked before one runs.
//! - A Flatpak reads the same zsync file for the version's number and asks
//!   the portal to install it (flatpak.rs).

pub mod feed;
#[cfg(target_os = "linux")]
pub mod flatpak;
pub mod get;

use std::time::Duration;

/// Where Room is downloaded, for a copy that can't update itself.
pub const DOWNLOADS: &str = "https://room.hyprlab.co/";
const SITE: &str = "https://room.hyprlab.co";

/// The newest Room on the app's channel.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub version: String,
    /// What to download: an AppImage, or a Windows installer. None for a
    /// Flatpak, which the portal fetches itself.
    pub file: Option<File>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub url: String,
    pub length: u64,
    pub check: Check,
}

/// How a download is known to be what the site published.
#[derive(Clone, Debug, PartialEq)]
pub enum Check {
    /// Its SHA-1 in hex, from the site over HTTPS (an AppImage).
    Sha1(String),
    /// The site's Ed25519 signature over it, in base64 (an installer).
    Signed(String),
}

/// Whether `version` is newer than `than`, as SemVer orders them; anything
/// that isn't a version counts as older.
pub fn newer(than: &str, version: &str) -> bool {
    match (semver::Version::parse(version), semver::Version::parse(than)) {
        (Ok(a), Ok(b)) => a > b,
        _ => false,
    }
}

/// A beta (a version with a pre-release part) follows the betas and the
/// stable releases; a stable one only the stable releases.
pub fn is_beta(version: &str) -> bool {
    version.contains('-')
}

/// The zsync file of a channel's AppImage for this machine ("" for stable,
/// "beta/"): x86_64 or aarch64, so an ARM computer is never offered the
/// Intel/AMD build.
fn zsync_url(channel: &str) -> String {
    format!("{SITE}/download/{channel}Room-{}.AppImage.zsync", std::env::consts::ARCH)
}

/// The WinSparkle feed: the beta one carries the stable releases too.
fn appcast_url(beta: bool) -> String {
    format!("{SITE}/winsparkle/appcast{}.xml", if beta { "-beta" } else { "" })
}

/// The newest AppImage on the channels `running` follows. A Flatpak asks
/// the same, for the number: the two are published together.
pub async fn latest_appimage(running: &str) -> Result<Option<Found>, String> {
    let channels: &[&str] = if is_beta(running) { &["", "beta/"] } else { &[""] };
    let mut best: Option<Found> = None;
    for channel in channels {
        let Some(found) = fetch(&zsync_url(channel)).await?.as_deref().and_then(feed::from_zsync) else { continue };
        if best.as_ref().is_none_or(|b| newer(&b.version, &found.version)) {
            best = Some(found);
        }
    }
    Ok(best)
}

/// The newest installer the feed offers this machine.
pub async fn latest_installer(running: &str) -> Result<Option<Found>, String> {
    let xml = fetch(&appcast_url(is_beta(running))).await?.unwrap_or_default();
    Ok(feed::from_appcast(&String::from_utf8_lossy(&xml)))
}

/// A file from the site, or None where there is none (404).
pub async fn fetch(url: &str) -> Result<Option<Vec<u8>>, String> {
    let unreachable = |err: reqwest::Error| {
        log::warn!("updates: {url}: {err}");
        "room.hyprlab.co couldn't be reached. Check your connection and try again.".to_owned()
    };
    let resp = client()?.get(url).send().await.map_err(unreachable)?;
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let resp = resp.error_for_status().map_err(unreachable)?;
    Ok(Some(resp.bytes().await.map_err(unreachable)?.to_vec()))
}

/// The client the updates come through. It fails, rather than panic as
/// reqwest's default does, where the system has no certificates to check
/// the site with, so a bare system still starts.
fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!("Room-Desktop/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(20))
        .build()
        .map_err(|err| {
            log::warn!("updates: {err}");
            "Room can't check room.hyprlab.co: this system has no certificates to check it with.".to_owned()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_order_as_semver_does() {
        assert!(newer("1.0.0-beta.9", "1.0.0-beta.10"));
        assert!(newer("1.0.0-beta.10", "1.0.0"));
        assert!(newer("1.0.0", "1.1.0-beta.1"));
        assert!(!newer("1.0.0", "1.0.0"));
        assert!(!newer("1.0.0", "1.0.0-beta.10"));
        assert!(!newer("1.0.0", "not a version"));
    }
}
