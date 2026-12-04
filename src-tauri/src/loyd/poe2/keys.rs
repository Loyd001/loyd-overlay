//! The PoE2 module's hotkeys: set in Settings → Keybinds (stored as
//! `loyd.poe2.key.<action>` in the app's settings), combinations only, and a
//! reset needs two presses within `RESET_CONFIRM_MS`, so one slip cannot wipe
//! a run on stream.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::path::Path;

/// The second press of reset must come within this, ms.
pub const RESET_CONFIRM_MS: i64 = 3_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    StartPause,
    Split,
    Reset,
    Window,
}

impl Action {
    pub const ALL: [Action; 4] = [Action::StartPause, Action::Split, Action::Reset, Action::Window];

    /// The settings key.
    pub fn key(self) -> &'static str {
        match self {
            Action::StartPause => "loyd.poe2.key.startPause",
            Action::Split => "loyd.poe2.key.split",
            Action::Reset => "loyd.poe2.key.reset",
            Action::Window => "loyd.poe2.key.window",
        }
    }

    /// Combinations by default: F12 alone is Steam's screenshot key, and a
    /// bare F10/F11 is pressed by accident too easily (TEST-POE2 review).
    pub fn default_label(self) -> &'static str {
        match self {
            Action::StartPause => "Ctrl+Shift+F9",
            Action::Split => "Ctrl+Shift+F10",
            Action::Reset => "Ctrl+Shift+F11",
            Action::Window => "Ctrl+Shift+F12",
        }
    }
}

/// Each action's key as set (or its default), in `Action::ALL`'s order. A
/// label without Ctrl, Alt, Shift or Win is not taken: the default stands.
pub fn labels(settings_dir: &Path) -> Vec<(Action, String)> {
    let settings: serde_json::Value = std::fs::read_to_string(settings_dir.join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    Action::ALL
        .iter()
        .map(|&a| {
            let set = settings.get(a.key()).and_then(|v| v.as_str()).map(str::trim).filter(|l| is_combination(l));
            (a, set.unwrap_or(a.default_label()).to_string())
        })
        .collect()
}

/// Whether a label is a combination: a modifier and a key.
pub fn is_combination(label: &str) -> bool {
    matches!(crate::platform::hotkeys::parse_hotkey_label(label), Some((mods, vk)) if mods != 0 && vk != 0)
}

/// Reset's two presses: the first arms it, a second within the time resets.
#[derive(Debug, Default)]
pub struct ResetGuard {
    armed_at: Option<i64>,
}

impl ResetGuard {
    /// True when this press resets.
    pub fn press(&mut self, now: i64) -> bool {
        match self.armed_at {
            Some(at) if now - at <= RESET_CONFIRM_MS => {
                self.armed_at = None;
                true
            }
            _ => {
                self.armed_at = Some(now);
                false
            }
        }
    }

    /// Waiting for the second press (the page says so).
    pub fn armed(&self, now: i64) -> bool {
        self.armed_at.is_some_and(|at| now - at <= RESET_CONFIRM_MS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_needs_two_presses_close_together() {
        let mut g = ResetGuard::default();
        assert!(!g.press(1_000));
        assert!(g.armed(2_000));
        assert!(g.press(2_500), "second press within 3 s");
        assert!(!g.armed(2_600));
        assert!(!g.press(10_000));
        assert!(!g.press(14_000), "too late: arms again instead");
        assert!(g.press(15_000));
    }

    #[test]
    fn only_combinations_are_taken() {
        assert!(is_combination("Ctrl+Shift+F9"));
        assert!(is_combination("Alt+K"));
        assert!(!is_combination("F12"), "a bare key is not taken");
        assert!(!is_combination(""));
    }

    #[test]
    fn labels_fall_back_to_the_defaults() {
        let dir = std::env::temp_dir().join(format!("loyd-keys-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("settings.json"), r#"{"loyd.poe2.key.split":"Ctrl+Alt+S","loyd.poe2.key.reset":"F11"}"#).unwrap();
        let l = labels(&dir);
        assert_eq!(l[0].1, "Ctrl+Shift+F9");
        assert_eq!(l[1].1, "Ctrl+Alt+S");
        assert_eq!(l[2].1, "Ctrl+Shift+F11", "bare F11 refused");
        std::fs::remove_dir_all(&dir).ok();
    }
}
