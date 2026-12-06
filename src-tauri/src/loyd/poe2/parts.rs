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
/// A part window's width at scale 1 (logical px). 2.1.37b: narrower than the
/// card (326) – three columns fit beside the game's controls on Full HD (TEST-29).
pub const WIDTH: f64 = 290.0;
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

/// 2.1.37b (TEST-29: at 2560×1440 windows lay over the game's quest tracker,
/// both orbs, the flasks, the skill bar and the inventory's heading): the
/// game's own controls, as parts of the screen (x, y, w, h – fractions of its
/// width and height, PoE2 at 16:9 and 16:10). Nothing of ours starts there.
pub const GAME_ZONES: [(&str, f64, f64, f64, f64); 8] = [
    ("Buffs", 0.0, 0.0, 0.26, 0.065),
    ("Boss-Leben", 0.33, 0.0, 0.34, 0.065),
    ("Minikarte", 0.80, 0.0, 0.20, 0.30),
    ("Quest-Anzeige", 0.76, 0.25, 0.24, 0.42),
    ("Inventar (rechte Hälfte)", 0.5, 0.0, 0.5, 1.0),
    ("Lebenskugel + Tränke", 0.0, 0.79, 0.31, 0.21),
    ("Erfahrung + Menü", 0.31, 0.92, 0.31, 0.08),
    ("Fertigkeiten + Manakugel", 0.62, 0.79, 0.38, 0.21),
];

/// How far down a window at `x` (`ww` wide) that starts at `y` may reach before
/// the first of the game's controls below it (logical px; the screen `w`×`h`).
pub fn free_below(x: f64, ww: f64, y: f64, w: f64, h: f64) -> f64 {
    GAME_ZONES
        .iter()
        .filter(|(_, zx, _, zw, _)| x < (zx + zw) * w && x + ww > zx * w)
        .map(|(_, _, zy, _, _)| zy * h)
        .filter(|zy| *zy > y + 1.0)
        .fold(h, f64::min)
}

/// How tall each part usually is (logical px at zoom 1), to lay them out.
fn usual_height(part: &str) -> f64 {
    match part {
        KNOB => KNOB_SIZE,
        "info" => 96.0,
        "quest" | "endgame" => 270.0,
        "boss" => 230.0,
        "build" => 380.0,
        "map" => 400.0,
        "times" => 110.0,
        "keys" => 90.0,
        "bar" => 70.0,
        "gear" => 220.0,
        _ => 120.0,
    }
}

/// Where each part starts on a screen `w`×`h` (logical px) with the card's zoom
/// `scale`, for the parts `on`: all on the left edge and at the top towards the
/// middle (left of it), narrow, never over the game's controls (`GAME_ZONES`):
/// the knob top left below the buffs, then column by column from the left
/// (mini infos, quest, boss; build, guide, …), the small ones (times, keys, bar)
/// at the top beside the middle when there is room for a third column.
pub fn plan(on: &[&str], w: f64, h: f64, scale: f64) -> BTreeMap<&'static str, (f64, f64)> {
    let s = scale.clamp(0.5, 2.0);
    plan_with(on, w, h, scale, &|p| usual_height(p) * s)
}

/// `plan` with each part's real height (logical px) where its window knows it.
pub fn plan_with(on: &[&str], w: f64, h: f64, scale: f64, height: &dyn Fn(&str) -> f64) -> BTreeMap<&'static str, (f64, f64)> {
    let scale = scale.clamp(0.5, 2.0);
    let (ww, gap) = (WIDTH * scale, 8.0_f64.max(w * 0.004));
    let left = (w * 0.012).max(8.0);
    let top = h * 0.075;
    // Each column ends where the game's controls begin below it (the life orb, the
    // flasks; further right the experience bar).
    let room = |x: f64| free_below(x, ww, top, w, h) - gap;
    let half = w * 0.5 - gap;
    let mut out = BTreeMap::new();
    out.insert(KNOB, (left, top));
    // Columns: x and how far down they are filled.
    let mut cols: Vec<(f64, f64)> = Vec::new();
    let mut x = left;
    while x + ww <= half {
        cols.push((x, top));
        x += ww + gap;
    }
    if cols.is_empty() {
        cols.push((left, top));
    }
    // The first column starts below the knob.
    cols[0].1 = top + KNOB_SIZE * scale + gap;
    // A third column (or more) is the top beside the middle: its last one, right-aligned.
    let top_mid = cols.len() >= 3;
    if top_mid {
        let last = cols.len() - 1;
        cols[last].0 = half - ww;
    }
    let order: [(&'static str, &[usize]); 10] = [
        ("info", &[0, 1]),
        ("quest", &[0, 1]),
        ("boss", &[0, 1, 2]),
        ("times", &[9, 1, 0]),
        ("keys", &[9, 1, 0]),
        ("bar", &[9, 1, 0]),
        ("build", &[1, 2, 0]),
        ("map", &[1, 2, 0]),
        ("gear", &[2, 1, 0]),
        ("endgame", &[0, 1]),
    ];
    for (part, prefer) in order {
        if !on.contains(&part) {
            continue;
        }
        // The endgame shows where the quest is (never both: the campaign or the endgame).
        if part == "endgame" {
            if let Some(q) = out.get("quest").copied() {
                out.insert(part, q);
                continue;
            }
        }
        let tall = height(part);
        let last = cols.len() - 1;
        // Where it fits; else where the most room is left (its window gets shorter and scrolls).
        let pick = prefer
            .iter()
            .map(|&i| if i == 9 { if top_mid { last } else { usize::MAX } } else { i })
            .filter(|&i| i < cols.len())
            .find(|&i| cols[i].1 + tall <= room(cols[i].0))
            .unwrap_or_else(|| (0..cols.len()).max_by(|&a, &b| (room(cols[a].0) - cols[a].1).total_cmp(&(room(cols[b].0) - cols[b].1))).unwrap_or(0));
        let (cx, cy) = cols[pick];
        out.insert(part, (cx, cy));
        cols[pick].1 = cy + tall + gap;
    }
    out
}

/// Where a part starts (see `plan`), never off the screen.
pub fn home(part: &str, on: &[&str], w: f64, h: f64, scale: f64) -> (f64, f64) {
    let (x, y) = plan(on, w, h, scale).get(part).copied().unwrap_or((w * 0.012, h * 0.2));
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

/// The parts that are on (their windows), for the layout.
fn on_parts(lay: &Layout) -> Vec<&'static str> {
    PARTS.iter().copied().filter(|p| lay.is_on(p)).collect()
}

/// The screen the game is on (its window's middle), else the primary one.
fn game_monitor(w: &tauri::WebviewWindow) -> Option<tauri::Monitor> {
    let mons = w.available_monitors().unwrap_or_default();
    if let Some((gx, gy)) = crate::loyd::games::poe2_center() {
        if let Some(m) = mons.iter().find(|m| {
            let (p, s) = (m.position(), m.size());
            gx >= p.x && gx < p.x + s.width as i32 && gy >= p.y && gy < p.y + s.height as i32
        }) {
            return Some(m.clone());
        }
    }
    w.primary_monitor().ok().flatten().or_else(|| w.current_monitor().ok().flatten())
}

/// The home place in physical px on the game's screen (2.1.37b: laid out for
/// that screen's size and the parts that are on).
fn home_physical(w: &tauri::WebviewWindow, part: &str, lay: &Layout, scale: f64) -> (i32, i32) {
    match game_monitor(w) {
        Some(m) => {
            let f = m.scale_factor().max(0.5);
            let (lw, lh) = (m.size().width as f64 / f, m.size().height as f64 / f);
            let (x, y) = home(part, &on_parts(lay), lw, lh, scale);
            (m.position().x + (x * f) as i32, m.position().y + (y * f) as i32)
        }
        None => (40, 160),
    }
}

/// The window of `part`, built when first needed (like the card).
fn ensure(app: &tauri::AppHandle, port: u16, part: &str, lay: &Layout, scale: f64) -> Option<tauri::WebviewWindow> {
    let place = lay.places.get(part).copied();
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
            let at = place.filter(|p| reachable(*p, size, &screens(&w))).unwrap_or_else(|| home_physical(&w, part, lay, scale));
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
    let (lay, port, scale, in_menu) = {
        let s = state.lock();
        (s.x.layout.clone(), s.port, s.scale, s.x.in_menu)
    };
    let Some(port) = port else { return };
    // 2.1.37b: at the character selection only the knob shows.
    let parts_on = all && lay.windows() && !lay.collapsed && !in_menu;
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
                if let Some(w) = ensure(app, port, part, &lay, scale) {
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

/// 2.1.37b (TEST-29: the mini infos grew over the quest window – the old card
/// "shimmered through"): the windows at their home place laid out again with
/// their real heights, so none lies over another. Moved by hand: stays.
pub fn relayout(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>) {
    use tauri::Manager;
    // Never while a window is being dragged (it is not kept yet: it would jump back).
    if DRAGGING.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let (lay, scale) = { let s = state.lock(); (s.x.layout.clone(), s.scale) };
    if !lay.windows() {
        return;
    }
    let Some(any) = PARTS.iter().chain([KNOB].iter()).find_map(|p| app.get_webview_window(&label(p))) else { return };
    let Some(m) = game_monitor(&any) else { return };
    let f = m.scale_factor().max(0.5);
    let (lw, lh) = (m.size().width as f64 / f, m.size().height as f64 / f);
    let s = scale.clamp(0.5, 2.0);
    let heights: BTreeMap<&str, f64> = PARTS
        .iter()
        .map(|p| {
            let real = app.get_webview_window(&label(p)).and_then(|w| w.outer_size().ok()).map(|z| z.height as f64 / f).filter(|h| *h > 40.0);
            (*p, real.unwrap_or(usual_height(p) * s))
        })
        .collect();
    let plan = plan_with(&on_parts(&lay), lw, lh, scale, &|p| heights.get(p).copied().unwrap_or(usual_height(p) * s));
    // How tall each may be at its home place (down to the game's controls); moved by hand: the screen.
    let max: BTreeMap<String, f64> = plan
        .iter()
        .filter(|(p, _)| **p != KNOB && !lay.places.contains_key(**p))
        .map(|(p, (x, y))| (p.to_string(), (free_below(*x, WIDTH * s, *y, lw, lh) - y - 6.0).max(80.0)))
        .collect();
    {
        let mut st = state.lock();
        if st.x.part_max != max {
            st.x.part_max = max;
            st.dirty = true;
        }
    }
    for (part, (x, y)) in plan {
        if lay.places.contains_key(part) {
            continue;
        }
        let Some(w) = app.get_webview_window(&label(part)) else { continue };
        let at = (m.position().x + (x * f) as i32, m.position().y + (y * f) as i32);
        if let Ok(p) = w.outer_position() {
            if (p.x - at.0).abs() > 2 || (p.y - at.1).abs() > 2 {
                let _ = w.set_position(tauri::PhysicalPosition::new(at.0, at.1));
            }
        }
    }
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
    DRAGGING.store(true, std::sync::atomic::Ordering::SeqCst);
    std::thread::spawn(move || {
        super::drag_follow(&w, None);
        DRAGGING.store(false, std::sync::atomic::Ordering::SeqCst);
        if let Ok(p) = w.outer_position() {
            let mut s = state.lock();
            s.x.layout.places.insert(part, (p.x, p.y));
            let dir = s.dir_path().to_path_buf();
            s.x.layout.save(&dir);
        }
    });
}

/// 2.1.37b: a part window is being dragged now (no layout meanwhile).
static DRAGGING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Every window back where it starts ("Anordnung zurücksetzen").
pub fn reset(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>) {
    use tauri::Manager;
    let (lay, scale) = {
        let mut s = state.lock();
        s.x.layout.places.clear();
        let dir = s.dir_path().to_path_buf();
        s.x.layout.save(&dir);
        (s.x.layout.clone(), s.scale)
    };
    for part in PARTS.iter().chain([KNOB].iter()) {
        if let Some(w) = app.get_webview_window(&label(part)) {
            let at = home_physical(&w, part, &lay, scale);
            let _ = w.set_position(tauri::PhysicalPosition::new(at.0, at.1));
        }
    }
    // With their real heights at once (none over another).
    relayout(app, state);
    crate::loyd::diag::line("parts: places reset");
}

/// Windows off every screen now (a monitor removed, another resolution):
/// back to their home place. Every 2 seconds while they show.
pub fn rescue(app: &tauri::AppHandle, state: &Arc<Mutex<Poe2>>) {
    use tauri::Manager;
    let (lay, scale) = { let s = state.lock(); (s.x.layout.clone(), s.scale) };
    let mut moved = Vec::new();
    for part in PARTS.iter().chain([KNOB].iter()) {
        let Some(w) = app.get_webview_window(&label(part)) else { continue };
        if !w.is_visible().unwrap_or(false) {
            continue;
        }
        let (Ok(p), Ok(sz)) = (w.outer_position(), w.outer_size()) else { continue };
        let sc = screens(&w);
        if !sc.is_empty() && !reachable((p.x, p.y), (sz.width as i32, sz.height as i32), &sc) {
            let at = home_physical(&w, part, &lay, scale);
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
            let (x, y) = home(p, &PARTS, 1366.0, 768.0, 1.0);
            assert!(reachable((x as i32, y as i32), (326, 60), &[(0, 0, 1366, 768)]), "{p} starts in sight on a small screen");
        }
    }

    /// TEST-29: every part starts beside the game's controls – on the left edge and at
    /// the top left of the middle; the right half (inventory), both orbs, the flasks,
    /// the skill bar, the minimap and the quest tracker stay free. Full HD, WQHD,
    /// 4K (100 % and 150 % Windows scaling), 2048×1152 (WQHD at 125 %), 1920×1200; Einfach and Profi; zoom 1 and 1.2.
    #[test]
    fn the_layout_keeps_the_games_controls_free() {
        let simple: Vec<&str> = preset_parts("simple").iter().copied().filter(|p| PARTS.contains(p)).collect();
        let pro: Vec<&str> = preset_parts("pro").iter().copied().filter(|p| PARTS.contains(p)).collect();
        let everything: Vec<&str> = PARTS.to_vec();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (3840.0, 2160.0), (2048.0, 1152.0), (1920.0, 1200.0)] {
            // Zoom 1.2 (bigger text) from WQHD on: on Full HD the parts would not fit beside the controls.
            for scale in if h >= 1400.0 { vec![1.0, 1.2] } else { vec![1.0] } {
                for on in [&simple, &pro, &everything] {
                    let p = plan(on, w, h, scale);
                    let rects: Vec<(&str, f64, f64, f64, f64)> = p.iter().map(|(part, (x, y))| {
                        let (pw, ph) = if *part == KNOB { (KNOB_SIZE * scale, KNOB_SIZE * scale) } else { (WIDTH * scale, usual_height(part) * scale) };
                        (*part, *x, *y, pw, ph)
                    }).collect();
                    for (part, x, y, pw, ph) in &rects {
                        // A window gets no taller than the room down to the game's controls.
                        let full = *ph;
                        let ph = &(if *part == KNOB { *ph } else { ph.min(free_below(*x, *pw, *y, w, h) - y - 6.0) });
                        assert!(*ph >= full.min(80.0), "{part} keeps room on {w}×{h}");
                        let at = format!("{part} at {x:.0},{y:.0} on {w}×{h} zoom {scale}");
                        assert!(*x >= 0.0 && *y >= 0.0 && x + pw <= w && y + ph <= h, "on the screen: {at}");
                        for (zone, zx, zy, zw, zh) in GAME_ZONES {
                            let (zx, zy, zw, zh) = (zx * w, zy * h, zw * w, zh * h);
                            let hit = *x < zx + zw && x + pw > zx && *y < zy + zh && y + ph > zy;
                            // Smaller screens (1366, zoom 1.2 with every part): may run long, never right.
                            assert!(!hit, "{at} lies over {zone}");
                        }
                        for (other, ox, oy, ow, oh) in &rects {
                            if other == part || [*part, *other].iter().all(|p| ["quest", "endgame"].contains(p)) {
                                continue;
                            }
                            let hit = x < &(ox + ow) && x + pw > *ox && y < &(oy + oh) && y + ph > *oy;
                            assert!(!hit, "{at} lies over {other}");
                        }
                    }
                }
            }
        }
    }

    /// The real heights from the test instance (mini infos with notes, the times with
    /// their act list, a long build): on Full HD Profi does not fit whole – the last
    /// windows get shorter and scroll, none reaches over the game's controls or another.
    #[test]
    fn real_heights_on_full_hd_stay_beside_the_controls() {
        let real = |p: &str| match p {
            "info" => 219.0,
            "quest" => 199.0,
            "boss" => 242.0,
            "build" => 507.0,
            "times" => 292.0,
            "keys" => 88.0,
            "bar" => 119.0,
            "map" => 407.0,
            _ => usual_height(p),
        };
        let pro: Vec<&str> = preset_parts("pro").iter().copied().filter(|p| PARTS.contains(p)).collect();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0)] {
            let p = plan_with(&pro, w, h, 1.0, &real);
            let rects: Vec<(&str, f64, f64, f64)> = p
                .iter()
                .filter(|(k, _)| **k != KNOB && **k != "endgame")
                .map(|(k, (x, y))| (*k, *x, *y, real(k).min(free_below(*x, WIDTH, *y, w, h) - y - 6.0)))
                .collect();
            for (k, x, y, ph) in &rects {
                assert!(*ph >= real(k).min(80.0), "{k} keeps room on {w}×{h}: {ph}");
                for (zone, zx, zy, zw, zh) in GAME_ZONES {
                    assert!(!(*x < (zx + zw) * w && x + WIDTH > zx * w && *y < (zy + zh) * h && y + ph > zy * h), "{k} over {zone} on {w}×{h}");
                }
                for (o, ox, oy, oh) in &rects {
                    assert!(o == k || !(x < &(ox + WIDTH) && x + WIDTH > *ox && y < &(oy + oh) && y + ph > *oy), "{k} over {o} on {w}×{h}");
                }
            }
        }
    }

    /// For the pictures (design-2.1.37b): the layout at three screen sizes as JSON.
    /// `LOYD_PLAN_OUT=<folder> cargo test --lib write_the_layouts -- --ignored`
    #[test]
    #[ignore]
    fn write_the_layouts() {
        let Some(out) = std::env::var_os("LOYD_PLAN_OUT") else { return };
        let mut all = serde_json::Map::new();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (3840.0, 2160.0)] {
            for preset in ["simple", "pro"] {
                let on: Vec<&str> = preset_parts(preset).iter().copied().filter(|p| PARTS.contains(p)).collect();
                let p = plan(&on, w, h, 1.0);
                let v: serde_json::Map<String, serde_json::Value> = p.iter().map(|(k, (x, y))| {
                    let (pw, ph) = if *k == KNOB { (KNOB_SIZE, KNOB_SIZE) } else { (WIDTH, usual_height(k)) };
                    (k.to_string(), json!([x.round(), y.round(), pw, ph]))
                }).collect();
                all.insert(format!("{w}x{h}-{preset}"), serde_json::Value::Object(v));
            }
        }
        all.insert("zones".into(), json!(GAME_ZONES.iter().map(|(n, x, y, w, h)| json!([n, x, y, w, h])).collect::<Vec<_>>()));
        std::fs::write(std::path::Path::new(&out).join("plan.json"), serde_json::to_string_pretty(&all).unwrap()).unwrap();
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
