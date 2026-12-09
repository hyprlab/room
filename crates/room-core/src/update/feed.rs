//! What the downloads site publishes about each release, read: the zsync
//! file naming the newest AppImage, and the WinSparkle feed (Sparkle's
//! appcast format) with the Windows installers and the site's signature on
//! each. As Flaq's update_feed.rs reads flaq.dev's.

use super::{Check, File, Found};

/// The newest AppImage a zsync file names: its version, from the file's
/// name (Room-<version>-x86_64.AppImage, or aarch64 on ARM: only this
/// machine's), and where it is, its size and its SHA-1, from the lines
/// before the checksums.
pub fn from_zsync(data: &[u8]) -> Option<Found> {
    let end = data.windows(2).position(|w| w == b"\n\n")?;
    let head = String::from_utf8_lossy(&data[..end]);
    let (mut name, mut url, mut sha1, mut length) = (None, None, None, None);
    for line in head.lines() {
        let Some((key, value)) = line.split_once(": ") else { continue };
        let value = value.trim();
        match key {
            "Filename" => name = Some(value),
            "URL" => url = Some(value),
            "SHA-1" => sha1 = Some(value.to_ascii_lowercase()),
            "Length" => length = value.parse().ok(),
            _ => {}
        }
    }
    let suffix = format!("-{}.AppImage", std::env::consts::ARCH);
    let version = name?.strip_prefix("Room-")?.strip_suffix(suffix.as_str())?;
    semver::Version::parse(version).ok()?;
    let (url, sha1, length) = (url?.to_owned(), sha1?, length?);
    let hex = sha1.len() == 40 && sha1.bytes().all(|b| b.is_ascii_hexdigit());
    (url.starts_with("https://") && hex)
        .then(|| Found { version: version.to_owned(), file: Some(File { url, length, check: Check::Sha1(sha1) }) })
}

/// What the feed calls this machine's processor (sparkle:os).
fn appcast_os() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "windows-arm64",
        "x86" => "windows-x86",
        _ => "windows-x64",
    }
}

/// The newest release the feed offers this machine, with its installer
/// where the item has one the app can check (over HTTPS, and signed). An
/// item for another processor is left out.
pub fn from_appcast(xml: &str) -> Option<Found> {
    let mine = format!("{}\"", appcast_os());
    xml.split("<item>")
        .skip(1)
        .filter(|item| item.split_once("sparkle:os=\"").is_none_or(|(_, os)| os.starts_with(&mine)))
        .filter_map(|item| Some((semver::Version::parse(version_of(item)?).ok()?, item)))
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(version, item)| Found { version: version.to_string(), file: installer(item) })
}

fn version_of(item: &str) -> Option<&str> {
    between(item, "<sparkle:version>", "</sparkle:version>").map(str::trim)
}

fn installer(item: &str) -> Option<File> {
    let url = attr(item, "url")?.replace("&amp;", "&");
    let length = attr(item, "length")?.parse().ok()?;
    let signature = attr(item, "sparkle:edSignature")?.to_owned();
    (url.starts_with("https://") && !signature.is_empty()).then_some(File {
        url,
        length,
        check: Check::Signed(signature),
    })
}

fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<&'a str> {
    text.split_once(open)?.1.split_once(close).map(|(inside, _)| inside)
}

/// An attribute's value, as `name="value"`.
fn attr<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    between(text, &format!(" {name}=\""), "\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zsync_file_names_the_appimage() {
        let zsync = |arch: &str| {
            let name = format!("Room-1.0.0-beta.10-{arch}.AppImage");
            let head = format!(
                "zsync: 0.6.2\nFilename: {name}\nBlocksize: 2048\nLength: 48298488\nURL: https://room.hyprlab.co/appimage/30/{name}\nSHA-1: 910F04A4B67478FD862E3DF42E63279D3B2DF0CA\n\n"
            );
            [head.as_bytes(), b"\x00\x9f binary"].concat()
        };
        let arch = std::env::consts::ARCH;
        let found = from_zsync(&zsync(arch)).expect("a zsync file");
        assert_eq!(found.version, "1.0.0-beta.10");
        let file = found.file.expect("its file");
        assert_eq!(file.url, format!("https://room.hyprlab.co/appimage/30/Room-1.0.0-beta.10-{arch}.AppImage"));
        assert_eq!(file.length, 48298488);
        assert_eq!(file.check, Check::Sha1("910f04a4b67478fd862e3df42e63279d3b2df0ca".into()));
        // Another processor's AppImage is never this machine's update.
        let other = if arch == "aarch64" { "x86_64" } else { "aarch64" };
        assert!(from_zsync(&zsync(other)).is_none());
    }

    #[test]
    fn a_zsync_file_over_plain_http_is_refused() {
        let data = b"Filename: Room-1.0.0-x86_64.AppImage\nLength: 1\nURL: http://room.hyprlab.co/a\nSHA-1: 910f04a4b67478fd862e3df42e63279d3b2df0ca\n\n";
        assert_eq!(from_zsync(data), None);
    }

    #[test]
    fn the_newest_in_an_appcast_wins() {
        let xml = "<item><sparkle:version>1.0.0-beta.9</sparkle:version></item>\
                   <item><sparkle:version> 1.0.0-beta.10 </sparkle:version></item>\
                   <item><sparkle:version>1.0.0-beta.2</sparkle:version></item>";
        assert_eq!(from_appcast(xml).map(|f| f.version).as_deref(), Some("1.0.0-beta.10"));
        assert_eq!(from_appcast("<rss/>"), None);
    }

    #[test]
    fn an_appcast_offers_only_this_machines_build() {
        let item = |version: &str, os: &str| {
            format!("<item><sparkle:version>{version}</sparkle:version><enclosure sparkle:os=\"{os}\"/></item>")
        };
        let xml = [item("1.0.0", "windows-x64"), item("1.1.0", "windows-arm64"), item("1.2.0", "windows-x86")].concat();
        let mine = match appcast_os() {
            "windows-arm64" => "1.1.0",
            "windows-x86" => "1.2.0",
            _ => "1.0.0",
        };
        assert_eq!(from_appcast(&xml).map(|f| f.version).as_deref(), Some(mine));
    }

    /// An item as room.hyprlab.co writes it.
    const ITEM: &str = "<item><title>Room 1.0.0-beta.1</title>\
        <sparkle:version>1.0.0-beta.1</sparkle:version>\
        <enclosure url=\"https://room.hyprlab.co/windows/31/Room-1.0.0-beta.1-x86_64.msi\" length=\"28667904\" \
        type=\"application/x-msi\" sparkle:edSignature=\"Am/ekfViNo8N==\" sparkle:os=\"windows-x64\" \
        sparkle:installerArguments=\"/passive\"/></item>";

    #[test]
    fn an_appcast_item_has_its_installer() {
        if appcast_os() != "windows-x64" {
            return;
        }
        let file = from_appcast(ITEM).and_then(|f| f.file).expect("its installer");
        assert_eq!(file.url, "https://room.hyprlab.co/windows/31/Room-1.0.0-beta.1-x86_64.msi");
        assert_eq!((file.length, file.check), (28667904, Check::Signed("Am/ekfViNo8N==".into())));
    }

    #[test]
    fn an_unsigned_or_plain_installer_is_none() {
        let unsigned = ITEM.replace(" sparkle:edSignature=\"Am/ekfViNo8N==\"", "");
        assert_eq!(from_appcast(&unsigned).and_then(|f| f.file), None);
        let plain = ITEM.replace("https://", "http://");
        assert_eq!(from_appcast(&plain).and_then(|f| f.file), None);
    }
}
