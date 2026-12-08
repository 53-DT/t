//! Tiny file + stderr logger. The TV has no console the owner can watch, so every
//! important step of the UI (SDL init, window, GL context, every raw input event) is also
//! appended to a log file that can be read back over ares-shell / SFTP.
//!
//! Log path: `$NETFILES_LOG`, else /media/developer/netfiles-stage2.log, else
//! /tmp/netfiles-stage2.log, else ./netfiles-stage2.log (first one that can be created).

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

static FILE: Mutex<Option<File>> = Mutex::new(None);
static START: OnceLock<Instant> = OnceLock::new();

/// Seconds since the logger (and so the process) started.
pub fn uptime() -> f64 {
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// Opens (truncating) the log file. Returns the path that was opened, if any.
pub fn init() -> Option<PathBuf> {
    let _ = uptime();
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("NETFILES_LOG") {
        if !p.is_empty() {
            candidates.push(PathBuf::from(p));
        }
    }
    candidates.push(PathBuf::from("/media/developer/netfiles-stage2.log"));
    candidates.push(PathBuf::from("/tmp/netfiles-stage2.log"));
    candidates.push(PathBuf::from("netfiles-stage2.log"));
    for path in candidates {
        if let Ok(f) = File::create(&path) {
            if let Ok(mut guard) = FILE.lock() {
                *guard = Some(f);
            }
            return Some(path);
        }
    }
    None
}

/// Writes one line to stderr and to the log file (flushed immediately, so the last line
/// survives a crash or a kill by the system).
pub fn log(msg: &str) {
    let line = format!("[{:9.3}] {}", uptime(), msg);
    eprintln!("{}", line);
    if let Ok(mut guard) = FILE.lock() {
        if let Some(f) = guard.as_mut() {
            let _ = writeln!(f, "{}", line);
            let _ = f.flush();
        }
    }
}

#[macro_export]
macro_rules! nlog {
    ($($arg:tt)*) => {
        $crate::logger::log(&format!($($arg)*))
    };
}
