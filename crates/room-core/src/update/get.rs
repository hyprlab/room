//! Getting an update: the new version downloads to where it waits to be
//! installed, and is kept only once it checks out: an AppImage by the size
//! and SHA-1 in the site's zsync file, a Windows installer by the site's
//! Ed25519 signature.

use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};

use aws_lc_rs::digest;
use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
use base64::Engine;

use super::{Check, File, client};

/// room.hyprlab.co's update key (Flatout's Repository > Signing, the
/// WinSparkle public key): only installers it signed are run. It never
/// changes without every Windows install being told by an update signed
/// with the old one.
const KEY: &str = "mAwA3Tzho6tmRKAn9CDVHv4/ZqljOpMinVcqUl6oLBI=";

/// Downloads `file` to `to`, counting the share done in `done` (percent);
/// what came is removed unless it checks out.
pub async fn download(file: &File, to: &Path, done: &AtomicU8) -> Result<(), String> {
    let checked = write_part(file, to, done).await.and_then(|sha1| {
        if checks_out(&file.check, to, &sha1) {
            Ok(())
        } else {
            Err("The download didn't match what room.hyprlab.co published, so it wasn't used. Try again.".to_owned())
        }
    });
    if checked.is_err() {
        let _ = std::fs::remove_file(to);
    }
    checked
}

/// Downloads `file` to `part`: the SHA-1 of what came, in hex.
async fn write_part(file: &File, part: &Path, done: &AtomicU8) -> Result<String, String> {
    let stopped = |err: reqwest::Error| {
        log::warn!("updates: {}: {err}", file.url);
        "The download from room.hyprlab.co stopped. Try again.".to_owned()
    };
    let unwritable = |err: std::io::Error| format!("Room couldn't write {}: {err}", part.display());
    let mut resp = client()?.get(&file.url).send().await.and_then(|r| r.error_for_status()).map_err(stopped)?;
    if let Some(folder) = part.parent() {
        std::fs::create_dir_all(folder).map_err(unwritable)?;
    }
    let mut out = std::fs::File::create(part).map_err(unwritable)?;
    let (mut hash, mut got) = (digest::Context::new(&digest::SHA1_FOR_LEGACY_USE_ONLY), 0u64);
    while let Some(chunk) = resp.chunk().await.map_err(stopped)? {
        hash.update(&chunk);
        out.write_all(&chunk).map_err(unwritable)?;
        got += chunk.len() as u64;
        done.store((got * 100 / file.length.max(1)).min(100) as u8, Ordering::Relaxed);
    }
    out.sync_all().map_err(unwritable)?;
    if got != file.length {
        return Err("The download from room.hyprlab.co stopped. Try again.".to_owned());
    }
    Ok(hash.finish().as_ref().iter().map(|b| format!("{b:02x}")).collect())
}

/// Whether what came at `part`, with this SHA-1, is what the site published.
fn checks_out(check: &Check, part: &Path, sha1: &str) -> bool {
    match check {
        Check::Sha1(want) => want == sha1,
        Check::Signed(signature) => std::fs::read(part).is_ok_and(|data| signed(KEY, &data, signature)),
    }
}

/// Whether `signature` (Ed25519, in base64, as Sparkle's feeds carry it)
/// is `key`'s over `data`.
fn signed(key: &str, data: &[u8], signature: &str) -> bool {
    let b64 = base64::engine::general_purpose::STANDARD;
    let (Ok(key), Ok(signature)) = (b64.decode(key), b64.decode(signature)) else { return false };
    UnparsedPublicKey::new(&ED25519, key).verify(data, &signature).is_ok()
}

#[cfg(test)]
mod tests {
    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
    use base64::Engine;

    use super::signed;

    #[test]
    fn only_the_keys_own_signature_passes() {
        let b64 = base64::engine::general_purpose::STANDARD;
        let pair = Ed25519KeyPair::generate().expect("a key");
        let key = b64.encode(pair.public_key().as_ref());
        let signature = b64.encode(pair.sign(b"Room").as_ref());
        assert!(signed(&key, b"Room", &signature));
        assert!(!signed(&key, b"Rome", &signature));
        assert!(!signed(super::KEY, b"Room", &signature));
        assert!(!signed(&key, b"Room", "not base64"));
    }
}
