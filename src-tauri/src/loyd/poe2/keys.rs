//! The PoE2 module's hotkeys. In normal play no key is needed: the timer
//! starts by itself, acts come from the log, and pause / split / reset are
//! buttons on the overlay. One key by default, **F7**, shows or hides the
//! overlay: not among PoE2's known default keys (F1 performance, F8
//! screenshot, PageUp/Down zoom, letters and 1/2/6/7), not Steam's F12, on
//! every keyboard (unlike Pause or Insert).
//!
//! Settings → Keybinds sets any key for any action (stored as
//! `loyd.poe2.key.<action>`, "" for none): a single key, a combination, or a
//! mouse side button ("Mouse4", "Mouse5"; `mouse`). Settings only warns about a
//! key the game or another program may use. A key taken this way reaches no
//! other program (Windows' RegisterHotKey), so keys are held only while
//! PoE2 runs (`wanted`) and let go as it closes; a mouse button always
//! reaches the game. Reset needs two presses within `RESET_CONFIRM_MS`.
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
    Glossary,
}

impl Action {
    pub const ALL: [Action; 5] = [Action::StartPause, Action::Split, Action::Reset, Action::Window, Action::Glossary];

    /// The settings key.
    pub fn key(self) -> &'static str {
        match self {
            Action::StartPause => "loyd.poe2.key.startPause",
            Action::Split => "loyd.poe2.key.split",
            Action::Reset => "loyd.poe2.key.reset",
            Action::Window => "loyd.poe2.key.window",
            Action::Glossary => "loyd.poe2.key.glossary",
        }
    }

    /// Only the overlay's on/off has a key by default; the rest are buttons.
    pub fn default_label(self) -> &'static str {
        match self {
            Action::Window => "F7",
            _ => "",
        }
    }

    pub fn from_name(name: &str) -> Option<Action> {
        Action::ALL.into_iter().find(|a| a.key().trim_start_matches("loyd.poe2.key.") == name)
    }
}

/// A key as set: on the keyboard (Win32 modifiers and key code) or a mouse
/// side button (1 = Mouse4, 2 = Mouse5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Keyboard { mods: u32, vk: u32 },
    Mouse(u16),
}

pub fn parse(label: &str) -> Option<Key> {
    match label.trim().to_ascii_lowercase().as_str() {
        "" => None,
        "mouse4" | "xbutton1" => Some(Key::Mouse(1)),
        "mouse5" | "xbutton2" => Some(Key::Mouse(2)),
        _ => crate::platform::hotkeys::parse_hotkey_label(label).map(|(mods, vk)| Key::Keyboard { mods, vk }),
    }
}

/// Each action's key as set (or its default), in `Action::ALL`'s order;
/// "" = none.
pub fn labels(settings_dir: &Path) -> Vec<(Action, String)> {
    let settings: serde_json::Value = std::fs::read_to_string(settings_dir.join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    Action::ALL
        .iter()
        .map(|&a| {
            let set = settings.get(a.key()).and_then(|v| v.as_str()).map(str::trim);
            let label = match set {
                Some(l) if l.is_empty() || parse(l).is_some() => l,
                _ => a.default_label(),
            };
            (a, label.to_string())
        })
        .collect()
}

/// The keys to hold right now: all of them while PoE2 runs, none otherwise,
/// so F7 (or any key the player chose) reaches every other program as soon
/// as the game is closed.
pub fn wanted(game_running: bool, labels: &[(Action, String)]) -> Vec<(Action, String)> {
    if game_running {
        labels.iter().filter(|(_, l)| !l.is_empty()).cloned().collect()
    } else {
        Vec::new()
    }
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

/// Mouse side buttons, from a low-level mouse hook on a thread of its own.
/// The button still reaches the game (the hook only watches).
#[cfg(windows)]
pub mod mouse {
    use std::sync::OnceLock;

    use parking_lot::Mutex;

    type Handler = Box<dyn Fn(u16) + Send + Sync>;
    static HANDLER: OnceLock<Handler> = OnceLock::new();
    static WATCHED: Mutex<Vec<u16>> = Mutex::new(Vec::new());

    /// Watch `buttons` (1 = Mouse4, 2 = Mouse5); `on_press` runs for them.
    pub fn watch(buttons: Vec<u16>, on_press: impl Fn(u16) + Send + Sync + 'static) {
        *WATCHED.lock() = buttons;
        if HANDLER.set(Box::new(on_press)).is_ok() {
            std::thread::Builder::new().name("loyd-mouse".into()).spawn(run).ok();
        }
    }

    fn run() {
        use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::*;
        unsafe extern "system" fn proc_(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
            if code >= 0 && wparam.0 as u32 == WM_XBUTTONDOWN {
                let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
                let button = (info.mouseData >> 16) as u16;
                if WATCHED.lock().contains(&button) {
                    if let Some(h) = HANDLER.get() {
                        // Out of the hook at once: Windows drops slow hooks.
                        let b = button;
                        std::thread::spawn(move || h(b));
                    }
                }
            }
            unsafe { CallNextHookEx(None, code, wparam, lparam) }
        }
        unsafe {
            if SetWindowsHookExW(WH_MOUSE_LL, Some(proc_), None, 0).is_err() {
                tracing::warn!("loyd poe2: mouse hook not set");
                return;
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
        }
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
    fn keys_only_while_the_game_runs() {
        let labels = vec![(Action::Window, "F7".to_string()), (Action::Split, "Mouse4".to_string()), (Action::Reset, String::new())];
        assert!(wanted(false, &labels).is_empty(), "game closed: no key held, not even one the player chose");
        let on = wanted(true, &labels);
        assert_eq!(on.len(), 2, "running: every key set, none for a cleared one");
        assert!(on.contains(&(Action::Split, "Mouse4".to_string())));
        assert!(wanted(false, &on).is_empty(), "closed again: all released");
    }

    #[test]
    fn any_key_single_combination_or_mouse() {
        assert_eq!(parse("F7"), Some(Key::Keyboard { mods: 0, vk: 0x76 }));
        assert_eq!(parse("Ctrl+Shift+F9"), Some(Key::Keyboard { mods: 6, vk: 0x78 }));
        assert_eq!(parse("Mouse4"), Some(Key::Mouse(1)));
        assert_eq!(parse("mouse5"), Some(Key::Mouse(2)));
        assert_eq!(parse(""), None);
    }

    #[test]
    fn only_the_window_key_by_default_and_none_is_kept() {
        let dir = std::env::temp_dir().join(format!("loyd-keys-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("settings.json"), r#"{"loyd.poe2.key.split":"Mouse4","loyd.poe2.key.window":""}"#).unwrap();
        let l = labels(&dir);
        assert_eq!(l[0].1, "", "start/pause: a button, no key");
        assert_eq!(l[1].1, "Mouse4");
        assert_eq!(l[3].1, "", "window key cleared by the player stays cleared");
        std::fs::write(dir.join("settings.json"), "{}").unwrap();
        assert_eq!(labels(&dir)[3].1, "F7");
        std::fs::remove_dir_all(&dir).ok();
    }
}
