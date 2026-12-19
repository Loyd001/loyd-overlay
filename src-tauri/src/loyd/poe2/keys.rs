//! The PoE2 module's hotkeys. In normal play no key is needed: the timer
//! starts by itself, acts come from the log, and pause / split / reset are
//! buttons on the overlay. One key by default, **F7**, shows or hides the
//! overlay: not among PoE2's known default keys (F1 performance, F8
//! screenshot, PageUp/Down zoom, letters and 1/2/6/7), not Steam's F12, on
//! every keyboard (unlike Pause or Insert).
//!
//! Settings → Keybinds sets any key for any action (stored as
//! `loyd.poe2.key.<action>`, "" for none): a single key, a combination, or a
//! mouse side button ("Mouse4", "Mouse5"; `crate::loyd::mouse`). Settings only warns about a
//! key the game or another program may use. A key taken this way reaches no
//! other program (Windows' RegisterHotKey), so keys are held only while
//! PoE2 runs (`wanted`) and let go as it closes; a mouse button always
//! reaches the game. Reset needs two presses within `RESET_CONFIRM_MS`.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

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
    /// Item-Check: sends Ctrl+C to PoE2 (the game copies the item under the
    /// mouse); one press, one copy, only with PoE2 in front.
    ItemCheck,
    /// 2.1.26: the passive tree's window (open / close), F6 by default
    /// (not among PoE2's known default keys either).
    Tree,
    /// 2.1.48 (Loyd): "Preis direkt prüfen", Ctrl+D by default (as Exiled Exchange 2): the item
    /// under the mouse is copied (Ctrl+C to PoE2, like the item check) and its price asked – one
    /// press, one price. Held only while PoE2 is in front (`wanted`), so Ctrl+D stays the
    /// browser's bookmark key everywhere else.
    PriceCheck,
    /// Umbau: the overlay library (every overlay on/off, its settings, the edit mode), Alt+E by default.
    Library,
    /// Umbau: one overlay on/off (`parts::PARTS`'s index), a key of its own (none by default).
    Part(u8),
    /// Umbau 2, Teil C: the stopwatch – start or stop (none by default).
    Watch,
}

/// Umbau: the settings keys of the overlays' own keys, in `parts::PARTS`'s order.
pub const PART_KEYS: [&str; 20] = [
    "loyd.poe2.key.part.info",
    "loyd.poe2.key.part.quest",
    "loyd.poe2.key.part.boss",
    "loyd.poe2.key.part.build",
    "loyd.poe2.key.part.times",
    "loyd.poe2.key.part.map",
    "loyd.poe2.key.part.keys",
    "loyd.poe2.key.part.gear",
    "loyd.poe2.key.part.endgame",
    "loyd.poe2.key.part.bar",
    "loyd.poe2.key.part.notes",
    "loyd.poe2.key.part.xp",
    "loyd.poe2.key.part.cheat",
    "loyd.poe2.key.part.watch",
    "loyd.poe2.key.part.gems",
    "loyd.poe2.key.part.plan",
    "loyd.poe2.key.part.miss",
    "loyd.poe2.key.part.egplan",
    "loyd.poe2.key.part.lex",
    "loyd.poe2.key.part.race",
];

/// Umbau: a key PoE2 or Steam uses itself (Settings warns about the same ones): F1, F8, F12, Bild auf/ab, Leertaste,
/// Tab, Enter, Shift+Tab – and a plain letter or digit (the game's skill and menu keys).
pub fn game_key(label: &str) -> bool {
    let l = label.trim().to_ascii_lowercase();
    const TAKEN: [&str; 9] = ["f1", "f8", "f12", "pageup", "pagedown", "space", "tab", "enter", "shift+tab"];
    TAKEN.contains(&l.as_str()) || (l.chars().count() == 1 && l.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// Umbau: keys set twice (the same key for two things): the key and the things, for the player to see.
pub fn conflicts(labels: &[(Action, String)]) -> Vec<(String, Vec<Action>)> {
    let mut out: Vec<(String, Vec<Action>)> = Vec::new();
    for (a, l) in labels.iter().filter(|(_, l)| !l.is_empty()) {
        let k = parse(l);
        match out.iter_mut().find(|(o, _)| parse(o) == k) {
            Some((_, list)) => list.push(*a),
            None => out.push((l.clone(), vec![*a])),
        }
    }
    out.retain(|(_, list)| list.len() > 1);
    out
}

impl Action {
    pub const ALL: [Action; 10] = [Action::StartPause, Action::Split, Action::Reset, Action::Window, Action::Glossary, Action::ItemCheck, Action::Tree, Action::PriceCheck, Action::Library, Action::Watch];

    /// The settings key.
    pub fn key(self) -> &'static str {
        match self {
            Action::StartPause => "loyd.poe2.key.startPause",
            Action::Split => "loyd.poe2.key.split",
            Action::Reset => "loyd.poe2.key.reset",
            Action::Window => "loyd.poe2.key.window",
            Action::Glossary => "loyd.poe2.key.glossary",
            Action::ItemCheck => "loyd.poe2.key.itemCheck",
            Action::Tree => "loyd.poe2.key.tree",
            Action::PriceCheck => "loyd.poe2.key.priceCheck",
            Action::Library => "loyd.poe2.key.library",
            Action::Watch => "loyd.poe2.key.watch",
            Action::Part(i) => PART_KEYS.get(i as usize).copied().unwrap_or("loyd.poe2.key.part.none"),
        }
    }

    /// Only the overlay's on/off has a key by default; the rest are buttons.
    pub fn default_label(self) -> &'static str {
        match self {
            Action::Window => "F7",
            Action::ItemCheck => "Mouse4",
            Action::Tree => "F6",
            Action::PriceCheck => "Ctrl+D",
            Action::Library => "Alt+E",
            _ => "",
        }
    }

    pub fn from_name(name: &str) -> Option<Action> {
        Action::ALL.into_iter().chain((0..PART_KEYS.len() as u8).map(Action::Part)).find(|a| a.key().trim_start_matches("loyd.poe2.key.") == name)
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
        l if crate::loyd::mouse::parse_label(l).is_some() => crate::loyd::mouse::parse_label(l).map(Key::Mouse),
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
    // Umbau: and every overlay's own key (after the others: their places in the list stay).
    let mut out: Vec<(Action, String)> = Action::ALL
        .iter()
        .copied()
        .chain((0..PART_KEYS.len() as u8).map(Action::Part))
        .map(|a| {
            let set = settings.get(a.key()).and_then(|v| v.as_str()).map(str::trim);
            let label = match set {
                Some(l) if l.is_empty() || parse(l).is_some() => l,
                _ => a.default_label(),
            };
            (a, label.to_string())
        })
        .collect();
    // The item check's default (Mouse4) gives way when the player put
    // another action on that key; so does the price key's (Ctrl+D, 2.1.48).
    for gives in [Action::ItemCheck, Action::PriceCheck] {
        let taken: Vec<String> = out.iter().filter(|(a, _)| *a != gives).map(|(_, l)| l.to_ascii_lowercase()).collect();
        for (a, l) in out.iter_mut() {
            if *a == gives && !l.is_empty() && taken.contains(&l.to_ascii_lowercase()) {
                l.clear();
            }
        }
    }
    out
}

/// The keys to hold right now: all of them while PoE2 runs, none otherwise,
/// so F7 (or any key the player chose) reaches every other program as soon
/// as the game is closed. 2.1.48: the price key (a keyboard one) only while PoE2 is in front
/// (`front`) – Ctrl+D in the browser stays a bookmark.
pub fn wanted(game_running: bool, front: bool, labels: &[(Action, String)]) -> Vec<(Action, String)> {
    if game_running {
        labels
            .iter()
            .filter(|(_, l)| !l.is_empty())
            .filter(|(a, l)| !matches!(a, Action::PriceCheck | Action::Library | Action::Part(_)) || front || matches!(parse(l), Some(Key::Mouse(_))))
            .cloned()
            .collect()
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
        assert!(wanted(false, true, &labels).is_empty(), "game closed: no key held, not even one the player chose");
        let on = wanted(true, true, &labels);
        assert_eq!(on.len(), 2, "running: every key set, none for a cleared one");
        assert!(on.contains(&(Action::Split, "Mouse4".to_string())));
        assert!(wanted(false, true, &on).is_empty(), "closed again: all released");
        // 2.1.48: the price key only while PoE2 is in front (Ctrl+D in the browser stays a bookmark).
        let with_price = vec![(Action::Window, "F7".to_string()), (Action::PriceCheck, "Ctrl+D".to_string())];
        assert_eq!(wanted(true, true, &with_price).len(), 2);
        assert_eq!(wanted(true, false, &with_price), vec![(Action::Window, "F7".to_string())], "another program in front: Ctrl+D is not taken");
        let on_mouse = vec![(Action::PriceCheck, "Mouse5".to_string())];
        assert_eq!(wanted(true, false, &on_mouse).len(), 1, "a mouse button is only watched, never taken");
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
        assert_eq!(labels(&dir)[5].1, "Mouse4", "item check: mouse button 4 by default");
        std::fs::write(dir.join("settings.json"), r#"{"loyd.poe2.key.split":"Mouse4"}"#).unwrap();
        assert_eq!(labels(&dir)[5].1, "", "Mouse4 taken by the player: the default gives way");
        // 2.1.48: the price key, Ctrl+D by default; it gives way the same.
        std::fs::write(dir.join("settings.json"), "{}").unwrap();
        assert_eq!(labels(&dir)[7], (Action::PriceCheck, "Ctrl+D".to_string()));
        assert_eq!(parse("Ctrl+D"), Some(Key::Keyboard { mods: 2, vk: 0x44 }));
        std::fs::write(dir.join("settings.json"), r#"{"loyd.poe2.key.tree":"Ctrl+D"}"#).unwrap();
        assert_eq!(labels(&dir)[7].1, "", "Ctrl+D put on another action: the price key's default gives way");
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod part_key_tests {
    use super::*;

    /// Umbau: every overlay can have its own key; a key set twice is found; a taken key is refused.
    #[test]
    fn overlays_have_their_own_keys_and_twice_is_found() {
        assert_eq!(PART_KEYS.len(), crate::loyd::poe2::parts::PARTS.len());
        for (k, p) in PART_KEYS.iter().zip(crate::loyd::poe2::parts::PARTS) {
            assert_eq!(*k, format!("loyd.poe2.key.part.{p}"));
        }
        let dir = std::env::temp_dir().join(format!("loyd-partkey-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("settings.json"), r#"{"loyd.poe2.key.part.boss":"F9"}"#).unwrap();
        let l = labels(&dir);
        assert!(l.iter().any(|(a, k)| *a == Action::Part(2) && k == "F9"), "the boss overlay's key");
        assert_eq!(Action::from_name("part.boss"), Some(Action::Part(2)));
        assert!(conflicts(&l).is_empty(), "nothing twice by default");
        let twice = vec![(Action::Window, "F7".to_string()), (Action::Part(1), "f7".to_string()), (Action::Tree, String::new())];
        assert_eq!(conflicts(&twice).len(), 1, "F7 and f7 are one key");
        let out = crate::loyd::poe2::server::part_key(&dir, "build", "F7");
        assert_eq!((out["ok"].clone(), out["with"].clone()), (serde_json::json!(false), serde_json::json!("window")), "F7 is the overlay's on/off");
        assert_eq!(crate::loyd::poe2::server::part_key(&dir, "build", "F10")["ok"], true);
        assert_eq!(crate::loyd::poe2::server::part_key(&dir, "build", "")["ok"], true, "cleared");
        assert_eq!(crate::loyd::poe2::server::part_key(&dir, "nope", "F8")["why"], "part");
        assert_eq!(crate::loyd::poe2::server::part_key(&dir, "build", "Bogus+Key")["why"], "bad");
        // The game's own keys are never taken: plain letters, Space, Tab, F1 …
        for g in ["I", "q", "Space", "Tab", "F1"] {
            assert_eq!(crate::loyd::poe2::server::part_key(&dir, "build", g)["why"], "game", "{g}");
        }
        assert_eq!(crate::loyd::poe2::server::part_key(&dir, "build", "Ctrl+I")["ok"], true, "with a modifier: fine");
        // Held only while PoE2 is in front (a keyboard key), like Alt+E.
        assert!(wanted(true, false, &[(Action::Part(1), "F9".into())]).is_empty());
        assert_eq!(wanted(true, true, &[(Action::Part(1), "F9".into())]).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
