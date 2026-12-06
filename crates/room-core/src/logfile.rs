//! What the app and LiveKit log, written to the file ROOM_LOG names, for
//! finding out what happened where there is no terminal (a Windows app has
//! none). Without ROOM_LOG nothing is logged. ROOM_LOG_LEVEL picks how
//! much: error, warn, info (the default) or debug.

use std::fs::File;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use log::{Level, Metadata, Record};
use parking_lot::Mutex;

struct FileLog {
    file: Mutex<File>,
    level: Level,
}

impl log::Log for FileLog {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= self.level
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0., |d| d.as_secs_f64());
        let line = format!("{at:.3} {} {}: {}\n", record.level(), record.target(), record.args());
        let _ = self.file.lock().write_all(line.as_bytes());
    }

    fn flush(&self) {
        let _ = self.file.lock().flush();
    }
}

/// Starts logging to ROOM_LOG's file, if it names one.
pub fn start() {
    let Some(path) = std::env::var_os("ROOM_LOG").filter(|p| !p.is_empty()) else { return };
    let Ok(file) = File::create(path) else { return };
    let level = match std::env::var("ROOM_LOG_LEVEL").as_deref() {
        Ok("error") => Level::Error,
        Ok("warn") => Level::Warn,
        Ok("debug") => Level::Debug,
        _ => Level::Info,
    };
    if log::set_boxed_logger(Box::new(FileLog { file: Mutex::new(file), level })).is_ok() {
        log::set_max_level(level.to_level_filter());
    }
}
