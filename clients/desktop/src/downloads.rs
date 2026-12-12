//! Saving into the Downloads folder, as a browser saves what it downloads:
//! a recording, a file sent in chat, the chat itself.

use std::path::PathBuf;

/// Writes `bytes` to Downloads as `name` (made safe for a file name), next
/// to what is there rather than over it, and says where.
pub fn save(name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let (path, mut file) = create(name)?;
    std::io::Write::write_all(&mut file, bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

/// A new file in Downloads named `name` (made safe), for writing as it
/// comes, such as a recording.
pub fn create(name: &str) -> Result<(PathBuf, std::fs::File), String> {
    let dir = directories::UserDirs::new()
        .and_then(|d| d.download_dir().map(|p| p.to_path_buf()))
        .unwrap_or_else(std::env::temp_dir);
    let _ = std::fs::create_dir_all(&dir);
    let safe: String = name.chars().map(|c| if matches!(c, '/' | '\\' | '\0') { '-' } else { c }).collect();
    let path = free(&dir, if safe.trim().is_empty() { "download" } else { &safe });
    let file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    Ok((path, file))
}

/// `name` in `dir`, or "name (2).ext" and on when that is taken.
fn free(dir: &std::path::Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    (2..).map(|n| dir.join(format!("{stem} ({n}){ext}"))).find(|p| !p.exists()).expect("a free name")
}

#[cfg(test)]
mod tests {
    use super::free;

    #[test]
    fn a_taken_name_gets_a_number() {
        let dir = std::env::temp_dir().join(format!("room-dl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), b"x").unwrap();
        assert_eq!(free(&dir, "a.txt"), dir.join("a (2).txt"));
        assert_eq!(free(&dir, "b.txt"), dir.join("b.txt"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
