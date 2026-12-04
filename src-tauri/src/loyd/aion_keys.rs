//! The meter's (A2Tools') keys, held only while AION 2 runs: Windows gives a
//! registered key to no other program, so a key like F9 is let go the moment
//! the game closes and taken again as it starts. Checked every half second.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static GAME_OPEN: AtomicBool = AtomicBool::new(false);

/// Whether the meter's keys may be registered now (app.rs asks).
pub fn allowed() -> bool {
    GAME_OPEN.load(Ordering::Relaxed)
}

/// Keys on: turned on in Settings and the game running.
pub fn keys_on(setting_on: bool, game_open: bool) -> bool {
    setting_on && game_open
}

/// Follow the game; `restart` registers the keys anew (app.rs), which now
/// holds or frees them by `allowed`.
pub fn start(app: tauri::AppHandle, restart: fn(&tauri::AppHandle)) {
    std::thread::Builder::new()
        .name("loyd-aion-keys".into())
        .spawn(move || loop {
            let open = crate::platform::window_detector::find_aion2_window()
                && !crate::loyd::games::hidden(crate::loyd::games::AION2);
            if GAME_OPEN.swap(open, Ordering::Relaxed) != open {
                tracing::info!("loyd: AION 2 {}, meter keys {}", if open { "running" } else { "closed" }, if open { "held" } else { "freed" });
                restart(&app);
            }
            std::thread::sleep(Duration::from_millis(500));
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_keys_only_while_aion_runs() {
        assert!(!keys_on(true, false), "game closed: no key held");
        assert!(keys_on(true, true));
        assert!(!keys_on(false, true), "turned off in Settings stays off");
        assert!(!allowed(), "nothing held before the game was seen");
    }
}
