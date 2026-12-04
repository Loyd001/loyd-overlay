//! Game module Path of Exile 2: campaign splits and a death counter for
//! streamers, from the game's `Client.txt` only. No packet capture, no game
//! memory, nothing sent to the game, no automation (GGG's rules for
//! third-party tools). The AION 2 meter knows nothing of it.
//!
//! - `tail`: find `Client.txt`, follow it (read only)
//! - `parser`: line → event, templates from `src/data/poe2/patterns.json`
//! - `run`: act, splits, deaths, level; kept on disk
//! - `server`: the page for OBS and the overlay window, on 127.0.0.1
//!
//! Hotkeys (global, they only reach this app), set in Settings → Keybinds,
//! combinations only; default Ctrl+Shift+F9 start/pause, +F10 split, +F11
//! reset (press twice), +F12 show/hide the overlay window (`keys`).
//!
//! Log line shapes were learned from the player's own Client.txt and from the
//! open-source tools ExileCompass and Exile-UI (shapes only, no code).
//! Not affiliated with or endorsed by Grinding Gear Games.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

pub mod keys;
pub mod parser;
pub mod run;
pub mod server;
pub mod tail;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde_json::json;

use parser::Patterns;
use run::{Best, Run};

/// How much of the log written before the overlay started it reads to learn
/// who and where you are.
const HISTORY_BYTES: u64 = 4 * 1024 * 1024;
const WINDOW_LABEL: &str = "loyd-poe2";

pub struct Poe2 {
    pub run: Run,
    pub best: Best,
    pub patterns: Patterns,
    pub log_path: Option<PathBuf>,
    pub game_running: bool,
    /// The overlay window hidden by hotkey (until pressed again).
    pub window_hidden: bool,
    pub port: Option<u16>,
    pub reset_guard: keys::ResetGuard,
    /// The overlay page's buttons, in its window's pixels.
    pub buttons: Option<(i32, i32, i32, i32)>,
    dir: PathBuf,
    dirty: bool,
}

impl Poe2 {
    #[cfg(test)]
    pub fn for_test() -> Self {
        Self {
            run: Run::default(),
            best: Best::default(),
            patterns: Patterns::default_set(),
            log_path: None,
            game_running: false,
            window_hidden: false,
            port: None,
            reset_guard: keys::ResetGuard::default(),
            buttons: None,
            dir: std::env::temp_dir(),
            dirty: false,
        }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// What the page shows.
    pub fn state_json(&self, now: i64) -> serde_json::Value {
        json!({
            "lang": language(&self.dir),
            "run": self.run,
            "elapsed": self.run.elapsed(now),
            "running": self.run.running(),
            "best": self.best.splits,
            "logFound": self.log_path.is_some(),
            "gameRunning": self.game_running,
            "resetArmed": self.reset_guard.armed(now),
            "keys": keys::labels(&self.dir).into_iter().map(|(a, l)| (a.key().trim_start_matches("loyd.poe2.key.").to_string(), l)).collect::<std::collections::BTreeMap<_, _>>(),
        })
    }

    fn save(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        if let Ok(text) = serde_json::to_string_pretty(&self.run) {
            let _ = crate::atomic_file::write(&self.file("poe2-run.json"), text.as_bytes());
        }
        if let Ok(text) = serde_json::to_string_pretty(&self.best) {
            let _ = crate::atomic_file::write(&self.file("poe2-best.json"), text.as_bytes());
        }
    }

    fn changed(&mut self) {
        if self.best.note(&self.run) {
            tracing::info!("loyd poe2: new best split");
        }
        self.dirty = true;
    }
}

/// Whose log it is, from the log written before the overlay started: the
/// name that levelled up most there (party members level up in it too).
pub fn own_name(events: &[parser::Event]) -> Option<String> {
    let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for e in events {
        if let parser::Event::LevelUp { name, .. } = e {
            *counts.entry(name.as_str()).or_default() += 1;
        }
    }
    counts.into_iter().max_by_key(|(n, c)| (*c, std::cmp::Reverse(*n))).map(|(n, _)| n.to_string())
}

/// The app's language (Settings), for the page: de, en or fr.
fn language(dir: &Path) -> String {
    let lang = std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("dpsMeter.language").and_then(|x| x.as_str()).map(str::to_string))
        .unwrap_or_else(|| "de".into());
    if ["de", "en", "fr"].contains(&lang.as_str()) { lang } else { "de".into() }
}

fn read_json<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// The patterns: a copy in the app's folder (`poe2-patterns.json`) replaces
/// the shipped ones, so a changed log can be followed without a new build.
fn load_patterns(dir: &Path) -> Patterns {
    let custom = dir.join("poe2-patterns.json");
    if let Ok(text) = std::fs::read_to_string(&custom) {
        match Patterns::parse(&text) {
            Ok(p) => return p,
            Err(e) => tracing::warn!("loyd poe2: {} unreadable, shipped patterns used: {e}", custom.display()),
        }
    }
    Patterns::default_set()
}

/// A path to `Client.txt` set by hand (`poe2-settings.json`, `clientTxt`).
fn override_path(dir: &Path) -> Option<PathBuf> {
    let v: serde_json::Value = read_json::<Option<serde_json::Value>>(&dir.join("poe2-settings.json"))?;
    v.get("clientTxt").and_then(|x| x.as_str()).map(PathBuf::from)
}

/// Start the module: state, the page server, the log follower, hotkeys and
/// the overlay window (shown while the game runs).
pub fn start(app: tauri::AppHandle, dir: PathBuf) {
    let state = Arc::new(Mutex::new(Poe2 {
        run: read_json(&dir.join("poe2-run.json")),
        best: read_json(&dir.join("poe2-best.json")),
        patterns: load_patterns(&dir),
        log_path: None,
        game_running: false,
        window_hidden: false,
        port: None,
        reset_guard: keys::ResetGuard::default(),
        buttons: None,
        dir: dir.clone(),
        dirty: false,
    }));
    let port = server::start(state.clone());
    state.lock().port = port;
    if let Some(port) = port {
        create_window(&app, port);
    }
    let labels = keys::labels(&dir);
    hotkeys(&app, state.clone(), &labels);
    {
        let (app, state) = (app.clone(), state.clone());
        std::thread::Builder::new().name("loyd-poe2-hover".into()).spawn(move || hover(app, state)).ok();
    }
    std::thread::Builder::new()
        .name("loyd-poe2".into())
        .spawn(move || follow(app, state, dir))
        .ok();
}

/// Clicks pass through the overlay to the game, except on its buttons: while
/// the pointer is over them the window takes clicks.
#[cfg(windows)]
fn hover(app: tauri::AppHandle, state: Arc<Mutex<Poe2>>) {
    use tauri::Manager;
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut taking = false;
    loop {
        std::thread::sleep(Duration::from_millis(60));
        let Some(w) = app.get_webview_window(WINDOW_LABEL) else { continue };
        let rect = state.lock().buttons;
        let mut over = false;
        if let (Some((x, y, bw, bh)), true, Ok(pos)) = (rect, w.is_visible().unwrap_or(false), w.inner_position()) {
            let mut p = POINT::default();
            if unsafe { GetCursorPos(&mut p) }.is_ok() {
                let (cx, cy) = (p.x - pos.x, p.y - pos.y);
                over = cx >= x && cx < x + bw && cy >= y && cy < y + bh;
            }
        }
        if over != taking {
            taking = over;
            let _ = w.set_ignore_cursor_events(!over);
        }
    }
}

#[cfg(not(windows))]
fn hover(_app: tauri::AppHandle, _state: Arc<Mutex<Poe2>>) {}

/// The follower: find the log, read what is new, keep the run, show the
/// window while the game runs.
fn follow(app: tauri::AppHandle, state: Arc<Mutex<Poe2>>, dir: PathBuf) {
    let mut tail: Option<tail::Tail> = None;
    let mut last_search = Instant::now() - Duration::from_secs(60);
    let mut last_slow = Instant::now() - Duration::from_secs(60);
    let mut patterns_stamp = None;
    let mut key_labels = keys::labels(&dir);
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let slow = last_slow.elapsed() >= Duration::from_secs(2);
        if tail.is_none() && last_search.elapsed() >= Duration::from_secs(30) {
            last_search = Instant::now();
            if let Some(path) = tail::find(override_path(&dir).as_deref()) {
                if let Ok(t) = tail::Tail::at_end(path.clone()) {
                    tracing::info!("loyd poe2: following {}", path.display());
                    let mut s = state.lock();
                    let patterns = s.patterns.clone();
                    let now = crate::clock::now_ms();
                    let events: Vec<parser::Event> =
                        t.history(HISTORY_BYTES).iter().filter_map(|l| parser::parse_line(&patterns, l)).collect();
                    if s.run.character.is_none() {
                        s.run.character = own_name(&events);
                    }
                    for e in &events {
                        s.run.apply(&patterns, e, now, false);
                    }
                    s.log_path = Some(path);
                    s.changed();
                    tail = Some(t);
                }
            }
        }
        if let Some(t) = tail.as_mut() {
            match t.read_new() {
                Ok(lines) if !lines.is_empty() => {
                    let mut s = state.lock();
                    let patterns = s.patterns.clone();
                    let now = crate::clock::now_ms();
                    let mut any = false;
                    for line in &lines {
                        if let Some(e) = parser::parse_line(&patterns, line) {
                            any |= s.run.apply(&patterns, &e, now, true);
                        }
                    }
                    if any {
                        s.changed();
                    }
                }
                Ok(_) => {}
                Err(e) => {
                    tracing::warn!("loyd poe2: {} unreadable ({e}), looking again", t.path.display());
                    tail = None;
                    state.lock().log_path = None;
                }
            }
        }
        if slow {
            last_slow = Instant::now();
            // The patterns file, changed by hand: read again.
            let stamp = std::fs::metadata(dir.join("poe2-patterns.json")).and_then(|m| m.modified()).ok();
            if stamp != patterns_stamp {
                patterns_stamp = stamp;
                state.lock().patterns = load_patterns(&dir);
            }
            // Hotkeys changed in Settings: register them anew.
            let labels = keys::labels(&dir);
            if labels != key_labels {
                tracing::info!("loyd poe2: hotkeys changed: {labels:?}");
                hotkeys(&app, state.clone(), &labels);
                key_labels = labels;
            }
            let running = game_running();
            let (show, hidden) = {
                let mut s = state.lock();
                if s.game_running != running {
                    s.game_running = running;
                }
                s.save();
                (running && s.log_path.is_some(), s.window_hidden)
            };
            show_window(&app, show && !hidden);
        }
    }
}

#[cfg(windows)]
fn game_running() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    use windows::core::w;
    unsafe { FindWindowW(None, w!("Path of Exile 2")) }.is_ok_and(|h| !h.0.is_null())
}

#[cfg(not(windows))]
fn game_running() -> bool {
    false
}

/// The overlay window: the page, see-through, on top, clicks pass through to
/// the game. Hidden until the game runs. No rights in the app (its label is
/// in no capability), it only shows the page.
fn create_window(app: &tauri::AppHandle, port: u16) {
    let Ok(url) = format!("http://127.0.0.1:{port}/poe2?view=overlay").parse() else { return };
    let built = tauri::WebviewWindowBuilder::new(app, WINDOW_LABEL, tauri::WebviewUrl::External(url))
        .title("loyd.gg Overlay — Path of Exile 2")
        .inner_size(316.0, 370.0)
        .position(24.0, 140.0)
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
            let _ = w.set_ignore_cursor_events(true);
        }
        Err(e) => tracing::warn!("loyd poe2: overlay window not created: {e}"),
    }
}

fn show_window(app: &tauri::AppHandle, show: bool) {
    use tauri::Manager;
    let Some(w) = app.get_webview_window(WINDOW_LABEL) else { return };
    let visible = w.is_visible().unwrap_or(false);
    if show && !visible {
        let _ = w.show();
        let _ = w.set_ignore_cursor_events(true);
    } else if !show && visible {
        let _ = w.hide();
    }
}

/// Register the keys as set in Settings (`keys::labels`), and again whenever
/// they change there (`follow` checks): keyboard keys through Windows, mouse
/// side buttons through a hook that only watches.
#[cfg(windows)]
fn hotkeys(app: &tauri::AppHandle, state: Arc<Mutex<Poe2>>, labels: &[(keys::Action, String)]) {
    use crate::platform::hotkeys::{Binding, HotkeyManager};
    let mut bindings = Vec::new();
    let mut mouse: Vec<(u16, keys::Action)> = Vec::new();
    for (action, label) in labels {
        match keys::parse(label) {
            Some(keys::Key::Keyboard { mods, vk }) => {
                let (state, app, action) = (state.clone(), app.clone(), *action);
                bindings.push(Binding {
                    name: format!("poe2:{}", action.key()),
                    description: None,
                    mods,
                    vk,
                    on_fire: Box::new(move || press(&app, &state, action)),
                });
            }
            Some(keys::Key::Mouse(b)) => mouse.push((b, *action)),
            None => {}
        }
    }
    static MANAGER: std::sync::OnceLock<HotkeyManager> = std::sync::OnceLock::new();
    let manager = MANAGER.get_or_init(HotkeyManager::new);
    manager.stop();
    manager.start(bindings, |name, status, _| {
        if status != "ok" {
            tracing::warn!("loyd poe2: key {name} is taken by another program");
        }
    });
    static MOUSE_MAP: parking_lot::Mutex<Vec<(u16, keys::Action)>> = parking_lot::Mutex::new(Vec::new());
    *MOUSE_MAP.lock() = mouse.clone();
    let (app, state) = (app.clone(), state.clone());
    keys::mouse::watch(mouse.iter().map(|(b, _)| *b).collect(), move |button| {
        let action = MOUSE_MAP.lock().iter().find(|(b, _)| *b == button).map(|(_, a)| *a);
        if let Some(a) = action {
            press(&app, &state, a);
        }
    });
}

#[cfg(not(windows))]
fn hotkeys(_app: &tauri::AppHandle, _state: Arc<Mutex<Poe2>>, _labels: &[(keys::Action, String)]) {}

/// Pause, split or reset, from a key or an overlay button. False for an
/// action that needs the window (`Window`) or a reset still waiting for its
/// second press.
pub fn act(state: &Mutex<Poe2>, action: keys::Action) -> bool {
    let now = crate::clock::now_ms();
    let mut s = state.lock();
    match action {
        keys::Action::StartPause => s.run.start_or_pause(now),
        keys::Action::Split => s.run.split_now(now),
        keys::Action::Reset => {
            if !s.reset_guard.press(now) {
                tracing::info!("loyd poe2: reset armed, press again to reset");
                return false;
            }
            s.run.reset();
        }
        keys::Action::Window => return false,
    }
    s.changed();
    true
}

/// What a key does.
fn press(app: &tauri::AppHandle, state: &Mutex<Poe2>, action: keys::Action) {
    if action != keys::Action::Window {
        act(state, action);
        return;
    }
    let show = {
        let mut s = state.lock();
        s.window_hidden = !s.window_hidden;
        s.game_running && s.log_path.is_some() && !s.window_hidden
    };
    show_window(app, show);
}
