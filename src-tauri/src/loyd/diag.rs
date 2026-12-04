//! `loyd-diagnose.log` in the app's folder: what the overlay decided about
//! who you are and which target is a dummy, and why. Always on, small (it
//! rotates at `MAX_BYTES`), no packets, no chat, no other players' names.
//! Sent by the player when something is not recognised (TEST-2c: "write
//! what is needed into a log by itself").
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

use parking_lot::Mutex;

const MAX_BYTES: u64 = 512 * 1024;

static FILE: OnceLock<Mutex<PathBuf>> = OnceLock::new();

pub fn init(dir: &std::path::Path) {
    let _ = FILE.set(Mutex::new(dir.join("loyd-diagnose.log")));
    line("overlay started");
}

/// One line, with the time.
pub fn line(text: &str) {
    tracing::info!("loyd: {text}");
    let Some(lock) = FILE.get() else { return };
    let path = lock.lock();
    if std::fs::metadata(&*path).is_ok_and(|m| m.len() > MAX_BYTES) {
        let _ = std::fs::rename(&*path, path.with_extension("log.old"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&*path) {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = writeln!(f, "{now}  {text}");
    }
}
