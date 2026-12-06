//! 2.1.37 Baukasten: the card's parts as small windows of their own, like a
//! quest log – each on or off, each moved where you like (kept), see-through
//! by its own slider. A small loyd.gg knob is the mini mode: a click folds all
//! in or out, a right click (or its cog) opens the menu (presets "Einfach",
//! "Profi", "Alles in einer Karte" – the card as before –, the switches,
//! "Fixieren", "Anordnung zurücksetzen").
//!
//! Every part window is built like the card (no frame, see-through, on top,
//! no taskbar, never focused when shown) and takes the mouse only over its
//! own content (`hover` in mod.rs, the same watcher as the card): clicks and
//! the mouse wheel elsewhere go to the game; the keyboard goes back to the
//! game once the mouse leaves our windows; F7 hides them all; Alt-Tab away
//! hides them, back to PoE2 shows them.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{Poe2, read_json};

/// The parts that can be windows of their own, in their menu's order.
pub const PARTS: [&str; 10] = ["info", "quest", "boss", "build", "times", "map", "keys", "gear", "endgame", "bar"];
/// Switched in the same menu, but no window of its own: the item window (it
/// comes only after Strg+C, as before).
pub const ITEM: &str = "item";
pub const KNOB: &str = "knob";
pub const PRESETS: [&str; 3] = ["simple", "pro", "card"];
pub const FILE: &str = "poe2-layout.json";
/// Well readable, not too see-through (the slider goes 40–100 %).
pub const DEFAULT_OPACITY: u8 = 92;
/// A part window's width at scale 1 (the card's, logical px).
pub const WIDTH: f64 = 326.0;
const KNOB_SIZE: f64 = 64.0;

/// What is on in each preset ("card": the one card, no part windows).
pub fn preset_parts(preset: &str) -> &'static [&'static str] {
    match preset {
        "simple" => &["info", "quest", "boss", ITEM],
        "pro" => &["info", "quest", "boss", "build", "times", "map", "keys", "endgame", "bar", ITEM],
        _ => &[ITEM],
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Layout {
    /// "simple", "pro" or "card".
    pub preset: String,
    /// The player's own switches, over the preset's (cleared on a new preset).
    pub on: BTreeMap<String, bool>,
    /// Where each window was moved to (physical px, its top left).
    pub places: BTreeMap<String, (i32, i32)>,
    pub opacity: BTreeMap<String, u8>,
    /// "Fixieren": nothing moves by accident.
    pub locked: bool,
    /// The knob clicked: all folded in (the knob stays).
    pub collapsed: bool,
}

impl Layout {
    /// The kept one; none yet: a player from before keeps the card as it was,
    /// a new install starts with "Einfach".
    pub fn load(dir: &Path, played_before: bool) -> Layout {
        let mut l: Layout = read_json(&dir.join(FILE));
        if !PRESETS.contains(&l.preset.as_str()) {
            l.preset = if played_before { "card" } else { "simple" }.into();
        }
        l
    }

    pub fn save(&self, dir: &Path) {
        if cfg!(test) {
            return;
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = crate::atomic_file::write(&dir.join(FILE), text.as_bytes());
        }
    }

    pub fn is_on(&self, part: &str) -> bool {
        self.on.get(part).copied().unwrap_or_else(|| preset_parts(&self.preset).contains(&part))
    }

    pub fn windows(&self) -> bool {
        matches!(self.preset.as_str(), "simple" | "pro")
    }

    pub fn set_preset(&mut self, preset: &str) {
        if PRESETS.contains(&preset) {
            self.preset = preset.into();
            self.on.clear();
            self.collapsed = false;
        }
    }

    pub fn set_on(&mut self, part: &str, on: bool) {
        if PARTS.contains(&part) || part == ITEM {
            self.on.insert(part.into(), on);
        }
    }

    pub fn opacity(&self, part: &str) -> u8 {
        self.opacity.get(part).copied().unwrap_or(DEFAULT_OPACITY).clamp(40, 100)
    }

    pub fn set_opacity(&mut self, part: &str, v: u8) {
        if PARTS.contains(&part) {
            self.opacity.insert(part.into(), v.clamp(40, 100));
        }
    }

    /// How the parts draw: the preset's look; the card keeps its own switch.
    pub fn mode(&self) -> Option<&'static str> {
        match self.preset.as_str() {
            "simple" => Some("simple"),
            "pro" => Some("pro"),
            _ => None,
        }
    }

    /// The notes (update, new features, the log not found …) go into the
    /// first part that is on, so they are never lost.
    pub fn notes_in(&self) -> Option<&'static str> {
        ["info", "quest", "build", "times", "bar", "map", "keys", "boss", "gear", "endgame"].into_iter().find(|p| self.is_on(p))
    }

    pub fn json(&self) -> serde_json::Value {
        let on: BTreeMap<&str, bool> = PARTS.iter().chain([ITEM].iter()).map(|p| (*p, self.is_on(p))).collect();
        let opacity: BTreeMap<&str, u8> = PARTS.iter().map(|p| (*p, self.opacity(p))).collect();
        json!({
            "preset": self.preset,
            "windows": self.windows(),
            "on": on,
            "opacity": opacity,
            "locked": self.locked,
            "collapsed": self.collapsed,
            "notesIn": self.notes_in(),
        })
    }
}

/// A part's window label ("loyd-poe2-p-quest"; the knob "loyd-poe2-p-knob").
pub fn label(part: &str) -> String {
    format!("loyd-poe2-p-{part}")
}

/// Every label of a part window, the knob last.
pub fn labels() -> Vec<String> {
    PARTS.iter().chain([KNOB].iter()).map(|p| label(p)).collect()
}

pub fn part_of(label: &str) -> Option<&'static str> {
    let p = label.strip_prefix("loyd-poe2-p-")?;
    PARTS.iter().chain([KNOB].iter()).copied().find(|x| *x == p)
}

/// The part as the page names it (only ours).
pub fn known(part: &str) -> Option<&'static str> {
    PARTS.iter().chain([KNOB].iter()).copied().find(|x| *x == part)
}

/// Where a part starts (logical px from the screen's top left, the screen
/// `w`×`h` logical): the knob and the quest on the left, under the place the
/// card had; the area map, the build and the times on the right below the
/// game's minimap; the keys and the bar low on the left. Never off the screen.
pub fn home(part: &str, w: f64, h: f64) -> (f64, f64) {
    let right = (w - WIDTH - 24.0).max(40.0);
    let (x, y) = match part {
        KNOB => (40.0, 96.0),
        "info" => (40.0, 160.0),
        "quest" => (40.0, 250.0),
        "boss" => (40.0, 600.0),
        "endgame" => (40.0, 250.0),
        "map" => (right, 330.0),
        "build" => (right, 600.0),
        "times" => (right, h - 300.0),
        "gear" => (right, 160.0),
        "bar" => (40.0, h - 250.0),
        "keys" => (40.0, h - 170.0),
        _ => (40.0, 160.0),
    };
    (x.clamp(0.0, (w - 80.0).max(0.0)), y.clamp(0.0, (h - 60.0).max(0.0)))
}

/// Whether a window at `place` with `size` can be reached: at least 60×30 px
/// of it on one of the screens (x, y, w, h). A monitor removed or a lower
/// resolution: false, and it is brought back.
pub fn reachable(place: (i32, i32), size: (i32, i32), screens: &[(i32, i32, i32, i32)]) -> bool {
    let (x, y) = place;
    let (w, h) = (size.0.max(1), size.1.max(1));
    screens.iter().any(|&(sx, sy, sw, sh)| {
        let ix = (x + w).min(sx + sw) - x.max(sx);
        let iy = (y + h).min(sy + sh) - y.max(sy);
        ix >= w.min(60) && iy >= h.min(30) && y >= sy - 10
    })
}

// ------------------------------------------------------------ the windows

fn screens(w: &tauri::WebviewWindow) -> Vec<(i32, i32, i32, i32)> {
    w.available_monitors().unwrap_or_default().iter().map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32)).collect()
}

/// The home place in physical px on the primary screen (the game's).
fn home_physical(w: &tauri::WebviewWindow, part: &str) -> (i32, i32) {
    let m = w.primary_monitor().ok().flatten().or_else(|| w.current_monitor().ok().flatten());
    match m {
        Some(m) => {
            let f = m.scale_factor().max(0.5);
            let (lw, lh) = (m.size().width as f64 / f, m.size().height as f64 / f);
            let (x, y) = home(part, lw, lh);
            (m.position().x + (x * f) as i32, m.position().y + (y * f) as i32)
        }
        None => (40, 160),
    }
}

/// The window of `part`, built when first needed (like the card).
fn ensure(app: &tauri::AppHandle, port: u16, part: &str, place: Option<(i32, i32)>, scale: f64) -> Option<tauri::WebviewWindow> {
    use tauri::Manager;
    let l = label(part);
    if let Some(w) = app.get_webview_window(&l) {
        return Some(w);
    }
    let url = format!("http://127.0.0.1:{port}/poe2?view=overlay&part={part}").parse().ok()?;
    let (w0, h0) = if part == KNOB { (KNOB_SIZE, KNOB_SIZE) } else { (WIDTH * scale, 120.0) };
    let built = crate::platform::window::share_process(
        tauri::WebviewWindowBuilder::new(app, &l, tauri::WebviewUrl::External(url)),
        crate::platform::ProcessGroup::Plugins,
    )
    .title(format!("loyd.gg Overlay — {part}"))
    .inner_size(w0, h0)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .focused(false)
    .visible(false)
    .build();
    match built {
        Ok(w) => {
            let size = w.outer_size().map(|s| (s.width as i32, s.height as i32)).unwrap_or((326, 120));
            let at = place.filter(|p| reachable(*p, size, &screens(&w))).unwrap_or_else(|| home_physical(&w, part));
            let _ = w.set_position(tauri::PhysicalPosition::new(at.0, at.1));
            let _ = w.set_ignore_cursor_events(true);
            crate::loyd::diag::line(&format!("part window built: {part}"));
            Some(w)
        }
        Err(e) => {
            crate::loyd::diag::line(&format!("part window {part}: not created: {e}"));
            None
        }
    }
}

/// Shown, hidden, built: what each part window should be now. `all`: the
/// overlay shows at all (PoE2 the game shown and in front, not hidden by F7).
pub fn sync(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>, all: bool) {
    use tauri::Manager;
    let (lay, port, scale) = {
        let s = state.lock();
        (s.x.layout.clone(), s.port, s.scale)
    };
    let Some(port) = port else { return };
    let parts_on = all && lay.windows() && !lay.collapsed;
    // Only the parts that are on are asked whether they have something to show.
    let relevant: Vec<bool> = {
        let s = state.lock();
        PARTS.iter().map(|p| parts_on && lay.is_on(p) && s.part_relevant(p)).collect()
    };
    let mut shown = SHOWN.lock();
    for (i, part) in PARTS.iter().chain([KNOB].iter()).enumerate() {
        let want = if *part == KNOB { all } else { relevant[i] };
        let l = label(part);
        // What we set last (only this code shows or hides them): no question to the window.
        if shown.get(&l).copied() == Some(want) {
            continue;
        }
        match app.get_webview_window(&l) {
            Some(w) => {
                if want {
                    let _ = w.show();
                    let _ = w.set_ignore_cursor_events(true);
                } else {
                    let _ = w.hide();
                }
                shown.insert(l, want);
            }
            None if want => {
                if let Some(w) = ensure(app, port, part, lay.places.get(*part).copied(), scale) {
                    let _ = w.show();
                    let _ = w.set_ignore_cursor_events(true);
                    shown.insert(l, true);
                }
            }
            None => {
                shown.insert(l, false);
            }
        }
    }
}

/// 2.1.37: which part windows show now, as `sync` set them (the mouse watcher
/// looks only at these, without asking each window 16 times a second).
static SHOWN: Mutex<BTreeMap<String, bool>> = Mutex::new(BTreeMap::new());

pub fn shown_labels() -> Vec<String> {
    SHOWN.lock().iter().filter(|(_, v)| **v).map(|(k, _)| k.clone()).collect()
}

/// A part's height as its content needs (CSS px, before the zoom).
pub fn size(app: &tauri::AppHandle, part: &str, h: f64, scale: f64) {
    use tauri::Manager;
    let Some(w) = app.get_webview_window(&label(part)) else { return };
    if part == KNOB {
        return;
    }
    let max = super::max_height(&w);
    let _ = w.set_size(tauri::LogicalSize::new(WIDTH * scale, h.clamp(30.0, 1600.0).min(max)));
}

/// Moved with the pointer while the button is held (not while "Fixieren"),
/// then its place kept.
pub fn drag(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>, part: &str) {
    use tauri::Manager;
    if state.lock().x.layout.locked {
        return;
    }
    let l = if part == ITEM { super::ITEM_LABEL.to_string() } else { label(part) };
    let Some(w) = app.get_webview_window(&l) else { return };
    let (state, part) = (state.clone(), part.to_string());
    std::thread::spawn(move || {
        super::drag_follow(&w, None);
        if let Ok(p) = w.outer_position() {
            let mut s = state.lock();
            s.x.layout.places.insert(part, (p.x, p.y));
            let dir = s.dir_path().to_path_buf();
            s.x.layout.save(&dir);
        }
    });
}

/// Every window back where it starts ("Anordnung zurücksetzen").
pub fn reset(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>) {
    use tauri::Manager;
    {
        let mut s = state.lock();
        s.x.layout.places.clear();
        let dir = s.dir_path().to_path_buf();
        s.x.layout.save(&dir);
    }
    for part in PARTS.iter().chain([KNOB].iter()) {
        if let Some(w) = app.get_webview_window(&label(part)) {
            let at = home_physical(&w, part);
            let _ = w.set_position(tauri::PhysicalPosition::new(at.0, at.1));
        }
    }
    crate::loyd::diag::line("parts: places reset");
}

/// Windows off every screen now (a monitor removed, another resolution):
/// back to their home place. Every 2 seconds while they show.
pub fn rescue(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>) {
    use tauri::Manager;
    let mut moved = Vec::new();
    for part in PARTS.iter().chain([KNOB].iter()) {
        let Some(w) = app.get_webview_window(&label(part)) else { continue };
        if !w.is_visible().unwrap_or(false) {
            continue;
        }
        let (Ok(p), Ok(sz)) = (w.outer_position(), w.outer_size()) else { continue };
        let sc = screens(&w);
        if !sc.is_empty() && !reachable((p.x, p.y), (sz.width as i32, sz.height as i32), &sc) {
            let at = home_physical(&w, part);
            let _ = w.set_position(tauri::PhysicalPosition::new(at.0, at.1));
            moved.push(*part);
        }
    }
    // The card too (it only checked its place at the start).
    if let Some(w) = app.get_webview_window(super::WINDOW_LABEL).filter(|w| w.is_visible().unwrap_or(false)) {
        if let (Ok(p), Ok(sz)) = (w.outer_position(), w.outer_size()) {
            let sc = screens(&w);
            if !sc.is_empty() && !reachable((p.x, p.y), (sz.width as i32 / 2, 120), &sc) {
                let _ = w.set_position(tauri::PhysicalPosition::new(super::HOME.0, super::HOME.1));
                moved.push("card");
            }
        }
    }
    if !moved.is_empty() {
        crate::loyd::diag::line(&format!("parts: brought back onto the screen: {moved:?}"));
        let mut s = state.lock();
        for p in &moved {
            s.x.layout.places.remove(*p);
        }
        let dir = s.dir_path().to_path_buf();
        s.x.layout.save(&dir);
    }
}

/// The rectangle (physical px) of the window to put another one beside: the
/// card when it shows, else the part last used (its window), else the knob.
pub fn anchor_rect(app: &tauri::AppHandle, last: Option<&str>) -> Option<(i32, i32, i32, i32)> {
    use tauri::Manager;
    let cands: Vec<String> = last.map(label).into_iter().chain([label("quest"), label("info"), label(KNOB)]).collect();
    for l in cands {
        if let Some(w) = app.get_webview_window(&l).filter(|w| w.is_visible().unwrap_or(false)) {
            if let (Ok(p), Ok(sz)) = (w.outer_position(), w.outer_size()) {
                return Some((p.x, p.y, sz.width as i32, sz.height as i32));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_choose_the_parts_and_switches_win() {
        let mut l = Layout { preset: "simple".into(), ..Default::default() };
        assert!(l.is_on("quest") && l.is_on("boss") && l.is_on("info") && l.is_on(ITEM));
        assert!(!l.is_on("map") && !l.is_on("build"));
        assert_eq!(l.mode(), Some("simple"));
        l.set_on("map", true);
        l.set_on("boss", false);
        assert!(l.is_on("map") && !l.is_on("boss"));
        l.set_preset("pro");
        assert!(l.is_on("map") && l.is_on("boss") && l.is_on("keys"), "a preset sets its own parts again");
        assert!(!l.is_on("gear"), "Ausrüstung only by its switch");
        l.set_preset("card");
        assert!(!l.windows() && l.mode().is_none());
        l.set_preset("nonsense");
        assert_eq!(l.preset, "card");
        l.set_on("nonsense", true);
        assert!(!l.on.contains_key("nonsense"));
    }

    #[test]
    fn a_new_install_starts_simple_and_a_player_from_before_keeps_the_card() {
        let dir = std::env::temp_dir().join(format!("loyd-parts-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::remove_file(dir.join(FILE));
        assert_eq!(Layout::load(&dir, false).preset, "simple");
        assert_eq!(Layout::load(&dir, true).preset, "card");
    }

    #[test]
    fn opacity_is_readable_by_default_and_kept_in_range() {
        let mut l = Layout { preset: "pro".into(), ..Default::default() };
        assert_eq!(l.opacity("quest"), 92);
        l.set_opacity("quest", 5);
        assert_eq!(l.opacity("quest"), 40);
        l.set_opacity("map", 250);
        assert_eq!(l.opacity("map"), 100);
    }

    #[test]
    fn notes_go_to_the_first_part_that_is_on() {
        let mut l = Layout { preset: "simple".into(), ..Default::default() };
        assert_eq!(l.notes_in(), Some("info"));
        l.set_on("info", false);
        assert_eq!(l.notes_in(), Some("quest"));
        l.set_on("quest", false);
        l.set_on("boss", false);
        assert_eq!(l.notes_in(), None);
    }

    /// Off the screen (a second monitor gone): not reachable, brought back.
    #[test]
    fn windows_off_the_screen_are_not_reachable() {
        let one = [(0, 0, 1920, 1080)];
        assert!(reachable((40, 160), (326, 300), &one));
        assert!(reachable((1800, 1000), (326, 300), &one), "a corner in sight is enough");
        assert!(!reachable((2100, 200), (326, 300), &one), "on the monitor that is gone");
        assert!(!reachable((1900, 200), (326, 300), &one), "only 20 px left");
        assert!(!reachable((40, -400), (326, 300), &one), "above the screen");
        let two = [(0, 0, 1920, 1080), (1920, 0, 2560, 1440)];
        assert!(reachable((2100, 200), (326, 300), &two));
        for p in PARTS.iter().chain([KNOB].iter()) {
            let (x, y) = home(p, 1366.0, 768.0);
            assert!(reachable((x as i32, y as i32), (326, 60), &[(0, 0, 1366, 768)]), "{p} starts in sight on a small screen");
        }
    }

    #[test]
    fn labels_are_ours_only() {
        assert_eq!(part_of(&label("quest")), Some("quest"));
        assert_eq!(part_of(&label(KNOB)), Some(KNOB));
        assert_eq!(part_of("loyd-poe2-p-evil"), None);
        assert_eq!(known("map"), Some("map"));
        assert_eq!(known("../x"), None);
    }
}
