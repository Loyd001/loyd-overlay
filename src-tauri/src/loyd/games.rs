//! Which game's overlay to show, without asking: the overlay looks every
//! half second which game runs. AION 2 runs → the DPS meter; Path of Exile 2
//! runs → the "Was jetzt?" card. Both run → the one in front. None runs → a
//! small start page with one tile per game; a tile opens that game's view by
//! hand (to set it up before playing). A game can be hidden in Settings
//! (`loyd.games.<id>.hidden`): no tile, never shown.
//!
//! Another game later: an entry in `GAMES` (how to find it, its tile's
//! texts) and its view asking `visible(id)`.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

pub const AION2: &str = "aion2";
pub const POE2: &str = "poe2";

/// A game the overlay knows.
pub struct Game {
    pub id: &'static str,
    pub name: &'static str,
    /// Running (its window exists).
    pub running: fn() -> bool,
    /// Its window in front.
    pub in_front: fn() -> bool,
    /// The tile's line: de, en, fr.
    pub line: [&'static str; 3],
}

pub const GAMES: &[Game] = &[
    Game {
        id: AION2,
        name: "AION 2",
        running: aion2_running,
        in_front: aion2_in_front,
        line: [
            // 2.1.54 (TEST-54, Loyd: the tile named only the meter): Season 2 too.
            "DPS-Meter (Schaden, DPS, Tode, Trainingspuppe) – neu: Season 2 mit Kampfkraft-Check und Arkana.",
            "DPS meter (damage, DPS, deaths, training dummy) – new: Season 2 with combat power check and Arcana.",
            "Compteur de DPS (dégâts, DPS, morts, mannequin) – nouveau : saison 2 avec check de puissance et Arcana.",
        ],
    },
    Game {
        id: POE2,
        name: "Path of Exile 2",
        running: poe2_running,
        in_front: poe2_in_front,
        line: [
            "Kampagnen-Begleiter: „Was jetzt?“, Boss-Tipps, Akt-Zeiten und Tode.",
            "Campaign companion: “What now?”, boss tips, act times and deaths.",
            "Compagnon de campagne : « Et maintenant ? », conseils de boss, temps des actes et morts.",
        ],
    },
];

#[derive(Debug, Default)]
struct Now {
    running: Vec<&'static str>,
    active: Option<&'static str>,
    /// Opened by hand from the start page.
    manual: Option<&'static str>,
    hidden: Vec<String>,
    /// The start page closed by the player: not again until a game ran.
    dismissed: bool,
    /// When the view was opened by hand (ms), to give it time to appear.
    manual_at: i64,
}

static NOW: Mutex<Now> = Mutex::new(Now { running: Vec::new(), active: None, manual: None, hidden: Vec::new(), dismissed: false, manual_at: 0 });

/// A view opened by hand is still open: its window is on screen, or it was
/// opened only just now (it takes a moment to appear). Closed another way
/// (✕, the taskbar, F7), the tile says "Öffnen" again (TEST-4).
pub fn still_open(opened_ms_ago: i64, window_visible: bool) -> bool {
    window_visible || opened_ms_ago < 2_500
}

/// The game to show: of those running and not hidden, the one in front;
/// none in front (the overlay itself, a browser): the one shown before, if
/// it still runs; else the first.
pub fn choose(
    games: &[(&'static str, bool, bool)],
    hidden: &[String],
    before: Option<&'static str>,
) -> Option<&'static str> {
    let candidates: Vec<(&'static str, bool)> = games
        .iter()
        .filter(|(id, running, _)| *running && !hidden.iter().any(|h| h == id))
        .map(|(id, _, front)| (*id, *front))
        .collect();
    if let Some((id, _)) = candidates.iter().find(|(_, front)| *front) {
        return Some(id);
    }
    if let Some(b) = before.filter(|b| candidates.iter().any(|(id, _)| id == b)) {
        return Some(b);
    }
    candidates.first().map(|(id, _)| *id)
}

/// The start page: while no game runs, unless closed by the player or every
/// game is hidden. A view opened from it leaves it open: its tile closes
/// that view again.
pub fn start_shown(active: Option<&str>, dismissed: bool, any_game: bool) -> bool {
    active.is_none() && !dismissed && any_game
}

/// One look at the games (`seen`: id, running, in front): what to show;
/// true when the start page shows.
fn step(n: &mut Now, seen: &[(&'static str, bool, bool)]) -> bool {
    let active = choose(seen, &n.hidden, n.active);
    n.active = active;
    n.running = seen.iter().filter(|(_, r, _)| *r).map(|(id, _, _)| *id).collect();
    if active.is_some() {
        // A game runs: it decides; the start page may come again after.
        n.manual = None;
        n.dismissed = false;
    }
    start_shown(n.active, n.dismissed, n.hidden.len() < GAMES.len())
}

fn shows(n: &Now, id: &str) -> bool {
    n.active == Some(id) || n.manual == Some(id)
}

/// This game's view is wanted now (automatic, or opened by hand).
pub fn visible(id: &str) -> bool {
    shows(&NOW.lock(), id)
}

/// Opened by hand from the start page.
pub fn manual(id: &str) -> bool {
    NOW.lock().manual == Some(id)
}

/// Any game running now (updates wait for none).
pub fn any_running() -> bool {
    !NOW.lock().running.is_empty()
}

/// This game runs now.
/// 2.1.36: the game running now, if any (the first start's question picks it).
pub fn running_now() -> Option<&'static str> {
    NOW.lock().active
}

pub fn running(id: &str) -> bool {
    NOW.lock().running.iter().any(|r| *r == id)
}

/// Hidden in Settings.
pub fn hidden(id: &str) -> bool {
    NOW.lock().hidden.iter().any(|h| h == id)
}

/// The game shown last (PoE2 until one was): "Was kann die App?" opens on it.
static LAST_GAME: parking_lot::Mutex<&'static str> = parking_lot::Mutex::new(POE2);

pub fn last_game() -> &'static str {
    NOW.lock().active.unwrap_or(*LAST_GAME.lock())
}

/// A setting's value as text ("" when not set).
fn setting_in(dir: &Path, key: &str) -> String {
    std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get(key).and_then(|x| x.as_str()).map(str::to_string))
        .unwrap_or_default()
}

fn hidden_in(dir: &Path) -> Vec<String> {
    let settings: serde_json::Value = std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    GAMES
        .iter()
        .filter(|g| settings.get(format!("loyd.games.{}.hidden", g.id)).and_then(|v| v.as_str()) == Some("true"))
        .map(|g| g.id.to_string())
        .collect()
}

/// For the start page: its tiles, in the app's language.
pub fn state_json(lang: &str) -> serde_json::Value {
    let n = NOW.lock();
    let i = match lang {
        "en" => 1,
        "fr" => 2,
        _ => 0,
    };
    serde_json::json!({
        "lang": lang,
        "active": n.active,
        "manual": n.manual,
        "games": GAMES.iter().filter(|g| !n.hidden.iter().any(|h| h == g.id)).map(|g| serde_json::json!({
            "id": g.id,
            "name": g.name,
            "line": g.line[i],
            "running": n.running.contains(&g.id),
            "open": n.manual == Some(g.id),
        })).collect::<Vec<_>>(),
    })
}

/// A tile clicked: open that game's view by hand, or close it again.
pub fn open(id: &str) {
    let Some(game) = GAMES.iter().find(|g| g.id == id) else { return };
    let opened = {
        let mut n = NOW.lock();
        n.manual = if n.manual == Some(game.id) { None } else { Some(game.id) };
        n.manual_at = crate::clock::now_ms();
        n.manual.is_some()
    };
    crate::loyd::diag::line(&format!("games: {} {} by hand", game.name, if opened { "opened" } else { "closed" }));
    if opened && game.id == AION2 {
        if let Some(show) = SHOW_METER.get() {
            show();
        }
    }
}

/// 2.1.37c (TEST-30: after the first start's questions the preview stayed over the
/// desktop): the view after the questions is a short preview – it closes with
/// "Alles klar" or when another program comes to the front; then only with the game.
static PREVIEW: Mutex<Option<(i64, Option<isize>)>> = Mutex::new(None);

pub fn preview(id: &str) {
    show(id);
    *PREVIEW.lock() = Some((crate::clock::now_ms(), None));
    crate::loyd::diag::line("games: short preview after the first start");
}

pub fn preview_on() -> bool {
    PREVIEW.lock().is_some()
}

/// "Alles klar", or another program in front: the preview ends (the view closes).
pub fn end_preview() {
    if PREVIEW.lock().take().is_some() {
        let mut n = NOW.lock();
        if n.manual == Some(POE2) {
            n.manual = None;
        }
        crate::loyd::diag::line("games: preview over");
    }
}

/// Whether the preview ends now: `front` is the window in front, `ours` whether it is
/// one of the overlay's own. Two seconds after it opened the window in front is noted
/// (closing the questions hands the front to some window); another one later ends it.
pub fn preview_step(now: i64, front: isize, ours: bool) -> bool {
    let mut p = PREVIEW.lock();
    let Some((since, seen)) = p.as_mut() else { return false };
    if now - *since < 2000 {
        return false;
    }
    match seen {
        None => {
            *seen = Some(front);
            false
        }
        Some(f) => !ours && *f != front,
    }
}

/// 2.1.36: a game's view open (after the first start's questions), not toggled.
pub fn show(id: &str) {
    let shown = NOW.lock().manual == Some(id);
    if !shown {
        open(id);
    }
}

const START_LABEL: &str = "loyd-start";

/// "Position zurücksetzen": the start page in the middle, the meter at the
/// top left (where it starts the first time).
pub fn reset_places(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window(START_LABEL) {
        let _ = w.center();
    }
    if let Some(dir) = crate::loyd::poe2::app_dir() {
        let _ = std::fs::remove_file(dir.join("start-window.json"));
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_position(tauri::PhysicalPosition::new(200, 150));
    }
}

/// The app's Settings window (its own window, also with the meter hidden):
/// from the gear on the PoE2 card and the start page (TEST-5: who plays
/// only PoE2 did not find Settings).
pub fn open_settings(app: &tauri::AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = crate::app::open_settings_window(app).await {
            crate::loyd::diag::line(&format!("settings not opened: {e}"));
        }
    });
}

/// "Öffnen" (the icon next to the clock): the view of the game shown now,
/// else the start page.
pub fn open_from_tray(app: &tauri::AppHandle) {
    let active = NOW.lock().active;
    match active {
        Some(AION2) => {
            if let Some(show) = SHOW_METER.get() {
                show();
            }
        }
        Some(POE2) => crate::loyd::poe2::show_card(),
        _ => {
            NOW.lock().dismissed = false;
            show_start_window(app, true);
        }
    }
}

/// The start page's own header: drag it, close it (set in `start`, window
/// code out of the tests).
static START_OPS: std::sync::OnceLock<Box<dyn Fn(&str) + Send + Sync>> = std::sync::OnceLock::new();

/// From the start page's header: "drag" or "close".
pub fn start_page_op(op: &str) {
    if let Some(f) = START_OPS.get() {
        f(op);
    }
}

/// Brings up the meter (set in `start`; window code stays out of the tests,
/// which reach `open` through the server).
static SHOW_METER: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> = std::sync::OnceLock::new();

/// Follow the games, every half second; the start page on `port`.
pub fn start(app: tauri::AppHandle, dir: PathBuf, port: Option<u16>) {
    // Started by Windows at sign-in: no window until a game starts or the
    // player opens one from the icon.
    if crate::loyd::tray::started_by_windows() {
        NOW.lock().dismissed = true;
    }
    let ops_app = app.clone();
    let _ = START_OPS.set(Box::new(move |op| {
        use tauri::Manager;
        let Some(w) = ops_app.get_webview_window(START_LABEL) else { return };
        match op {
            "drag" => {
                std::thread::spawn(move || crate::loyd::poe2::drag_follow(&w, Some("start-window.json")));
            }
            "settings" => open_settings(&ops_app),
            // As tall as its content (TEST-19: the tiles were cut off), within the screen.
            o if o.starts_with("size:") => {
                if let Ok(h) = o["size:".len()..].parse::<f64>() {
                    let _ = w.set_size(tauri::LogicalSize::new(560.0, h.clamp(240.0, crate::loyd::poe2::max_height(&w))));
                }
            }
            "close" => {
                NOW.lock().dismissed = true;
                let _ = w.hide();
                crate::loyd::tray::closed(&ops_app);
            }
            _ => {}
        }
    }));
    let meter_app = app.clone();
    let _ = SHOW_METER.set(Box::new(move || {
        // The meter out of sight: brought up now (A2Tools' toggle), not at
        // its next check.
        use tauri::Manager;
        let shown = meter_app
            .get_webview_window("main")
            .is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false));
        if !shown {
            crate::app::toggle_meter(&meter_app);
        }
    }));
    if let Some(port) = port {
        create_start_window(&app, port, &dir);
    }
    std::thread::Builder::new()
        .name("loyd-games".into())
        .spawn(move || {
            let mut last_settings = Instant::now() - Duration::from_secs(60);
            let mut shown_start = None;
            let mut last_meter: Option<bool> = None;
            let mut intro_asked: Vec<&'static str> = Vec::new();
            let mut intro_again: Option<String> = None;
            let mut open_features_seen: Option<String> = None;
            // 2.1.36: a new install's first start asks three questions first.
            let mut setup_asked = false;
            let mut was_running: Vec<&'static str> = Vec::new();
            loop {
                if !setup_asked && crate::loyd::guide::with(|g| g.setup_due()).unwrap_or(false) {
                    setup_asked = crate::loyd::guide::open_setup();
                }
                if last_settings.elapsed() >= Duration::from_secs(2) {
                    last_settings = Instant::now();
                    NOW.lock().hidden = hidden_in(&dir);
                    // Settings → "Einführung erneut zeigen" (a new value each press).
                    let again = setting_in(&dir, crate::loyd::guide::INTRO_AGAIN_KEY);
                    if intro_again.is_some() && intro_again != Some(again.clone()) {
                        crate::loyd::guide::with(|g| g.reset_intro());
                        intro_asked.clear();
                        let game = NOW.lock().active.unwrap_or(POE2);
                        intro_asked.push(game);
                        start_intro(game);
                    }
                    intro_again = Some(again);
                    // ✨ in the AION meter: "Was kann die App?" while playing.
                    let feat = setting_in(&dir, "loyd.openFeatures");
                    if open_features_seen.is_some() && open_features_seen != Some(feat.clone()) {
                        crate::loyd::guide::open_features(AION2);
                    }
                    open_features_seen = Some(feat);
                }
                let hidden = NOW.lock().hidden.clone();
                let seen: Vec<(&'static str, bool, bool)> = GAMES
                    .iter()
                    .map(|g| {
                        let running = !hidden.iter().any(|h| h == g.id) && (g.running)();
                        (g.id, running, running && (g.in_front)())
                    })
                    .collect();
                // 2.1.37b: a game started (the notes for new things count these).
                for (id, running, _) in &seen {
                    if *running && !was_running.contains(id) {
                        crate::loyd::guide::with(|g| g.game_started());
                    }
                }
                was_running = seen.iter().filter(|(_, r, _)| *r).map(|(id, _, _)| *id).collect();
                // 2.1.37c: the short preview ends when another program comes to the front.
                if preview_on() {
                    let (front, ours) = front_window();
                    if preview_step(crate::clock::now_ms(), front, ours) {
                        end_preview();
                    }
                }
                // A game seen for the first time with the app: its introduction.
                for (id, running, _) in &seen {
                    // While the first start's questions are open, they lead on to it.
                    let asking = crate::loyd::guide::with(|g| g.setup_due()).unwrap_or(false);
                    if *running && !asking && !intro_asked.contains(id) && crate::loyd::guide::with(|g| !g.intro_seen(id)).unwrap_or(false) {
                        intro_asked.push(id);
                        start_intro(id);
                    }
                }
                // The tile follows the window: closed another way, not open.
                let manual = { let n = NOW.lock(); n.manual.map(|m| (m, n.manual_at)) };
                if let Some((m, at)) = manual {
                    use tauri::Manager;
                    let label = if m == AION2 { "main" } else { crate::loyd::poe2::WINDOW_LABEL };
                    let shown = |l: &str| app.get_webview_window(l).is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false));
                    // 2.1.37: PoE2 as part windows – the knob shows whenever the overlay does.
                    let visible = shown(label) || (m != AION2 && shown(&crate::loyd::poe2::parts::label(crate::loyd::poe2::parts::KNOB)));
                    if !still_open(crate::clock::now_ms() - at, visible) {
                        let mut n = NOW.lock();
                        if n.manual == Some(m) {
                            n.manual = None;
                            crate::loyd::diag::line(&format!("games: {m} closed another way, tile reset"));
                        }
                    }
                }
                let (show_start, meter) = {
                    let mut n = NOW.lock();
                    let before = n.active;
                    let show = step(&mut n, &seen);
                    if n.active != before {
                        crate::loyd::diag::line(&format!("games: showing {:?}", n.active));
                        if let Some(a) = n.active {
                            *LAST_GAME.lock() = a;
                        }
                    }
                    (show, shows(&n, AION2))
                };
                // The meter out of sight while AION 2 is not the game to show.
                // A2Tools hides it once, as the rule changes; the page shows it
                // again as it loads (TEST-3 A, a cold start): kept hidden here.
                if !meter {
                    hide_meter(&app);
                } else if last_meter != Some(true) {
                    // AION 2 now (or at the start): up, whatever A2Tools' rule last
                    // did; the meter starts hidden (tauri.conf.json).
                    if let Some(show) = SHOW_METER.get() {
                        show();
                    }
                }
                last_meter = Some(meter);
                if shown_start != Some(show_start) {
                    crate::loyd::diag::line(&format!("games: start page {}", if show_start { "shown" } else { "hidden" }));
                    shown_start = Some(show_start);
                    show_start_window(&app, show_start);
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        })
        .ok();
}

fn hide_meter(app: &tauri::AppHandle) {
    use tauri::Manager;
    let Some(w) = app.get_webview_window("main") else { return };
    // Hidden for real (no taskbar entry), not minimised (TEST-3: it hung in
    // the taskbar and came up for a moment when clicked).
    if w.is_visible().unwrap_or(false) {
        crate::loyd::diag::line("games: meter hidden (AION 2 not the game to show)");
        crate::platform::window::hide_in_place(&w);
    }
}

fn create_start_window(app: &tauri::AppHandle, port: u16, dir: &Path) {
    let Ok(url) = format!("http://127.0.0.1:{port}/start").parse() else { return };
    crate::loyd::diag::line("start page: building");
    // With the flags every window has, or WebView2 refuses it (TEST-3: no
    // start page at all).
    let built = crate::platform::window::share_process(
        tauri::WebviewWindowBuilder::new(app, START_LABEL, tauri::WebviewUrl::External(url)),
        crate::platform::ProcessGroup::Plugins,
    )
        // Our own dark header (start.html), no white Windows title bar.
        .decorations(false)
        .title("loyd.gg Overlay – Start")
        .inner_size(560.0, 340.0)
        .resizable(false)
        .maximizable(false)
        .center()
        .visible(false)
        .build();
    match built {
        Ok(w) => {
            crate::loyd::diag::line("start page: built");
            // Where it was moved to, when that is on a screen now.
            let kept: Option<(i32, i32)> = std::fs::read_to_string(dir.join("start-window.json")).ok().and_then(|t| serde_json::from_str(&t).ok());
            if let Some(k) = kept {
                let screens: Vec<(i32, i32, i32, i32)> = w
                    .available_monitors()
                    .unwrap_or_default()
                    .iter()
                    .map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32))
                    .collect();
                if crate::loyd::poe2::place_on_screen(Some(k), &screens) == k {
                    let _ = w.set_position(tauri::PhysicalPosition::new(k.0, k.1));
                }
            }
            let win = w.clone();
            w.on_window_event(move |e| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                    // Closed: hidden until a game ran or it is opened from the
                    // icon next to the clock; the app keeps running.
                    api.prevent_close();
                    NOW.lock().dismissed = true;
                    let _ = win.hide();
                    use tauri::Manager;
                    crate::loyd::tray::closed(win.app_handle());
                }
            });
        }
        Err(e) => crate::loyd::diag::line(&format!("start page: not created: {e}")),
    }
}

fn show_start_window(app: &tauri::AppHandle, show: bool) {
    use tauri::Manager;
    let Some(w) = app.get_webview_window(START_LABEL) else { return };
    if show {
        // In front: no game runs, nothing to take the focus from.
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    } else {
        let _ = w.hide();
    }
}

fn aion2_running() -> bool {
    crate::platform::window_detector::find_aion2_window()
}

fn aion2_in_front() -> bool {
    crate::platform::window_detector::is_aion2_foreground()
}

fn poe2_running() -> bool {
    crate::loyd::poe2::game_running()
}

/// The running PoE2's own folder (its program's path, as Windows tells it;
/// nothing is read from the game), to find its Client.txt.
#[cfg(windows)]
pub fn poe2_exe_dir() -> Option<std::path::PathBuf> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};
    use windows::core::{PWSTR, w};
    unsafe {
        let h = FindWindowW(None, w!("Path of Exile 2")).ok().filter(|h| !h.0.is_null())?;
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(proc, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(proc);
        ok.then(|| std::path::PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]))).and_then(|p| p.parent().map(|d| d.to_path_buf()))
    }
}

#[cfg(not(windows))]
pub fn poe2_exe_dir() -> Option<std::path::PathBuf> {
    None
}

#[cfg(windows)]
pub fn poe2_in_front() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetForegroundWindow};
    use windows::core::w;
    let front = unsafe { GetForegroundWindow() };
    unsafe { FindWindowW(None, w!("Path of Exile 2")) }.is_ok_and(|h| !h.0.is_null() && h == front)
}

#[cfg(not(windows))]
fn poe2_in_front() -> bool {
    false
}

/// 2.1.37b: the middle of the game's window (screen px), to lay the overlay's
/// windows out on the screen it is on. Only where the window is – nothing of it is read.
#[cfg(windows)]
pub fn poe2_center() -> Option<(i32, i32)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect};
    use windows::core::w;
    let h = unsafe { FindWindowW(None, w!("Path of Exile 2")) }.ok().filter(|h| !h.0.is_null())?;
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r) }.ok()?;
    Some(((r.left + r.right) / 2, (r.top + r.bottom) / 2))
}

#[cfg(not(windows))]
pub fn poe2_center() -> Option<(i32, i32)> {
    None
}

/// 2.1.37c: the window in front and whether it is one of the overlay's own (its process).
#[cfg(windows)]
fn front_window() -> (isize, bool) {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let h = unsafe { GetForegroundWindow() };
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    (h.0 as isize, pid == std::process::id())
}

#[cfg(not(windows))]
fn front_window() -> (isize, bool) {
    (0, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TEST-30: the preview after the first start's questions ends with another
    /// program in front – not with the front handed over as the questions close.
    #[test]
    fn the_short_preview_ends_when_another_program_comes_to_the_front() {
        *PREVIEW.lock() = Some((1_000, None));
        assert!(!preview_step(1_500, 7, false), "the first two seconds: never");
        assert!(!preview_step(3_500, 7, false), "the window in front then is noted");
        assert!(!preview_step(5_000, 7, false), "still that one");
        assert!(!preview_step(6_000, 9, true), "one of ours (the overlay itself)");
        assert!(preview_step(7_000, 9, false), "another program: over");
        end_preview();
        assert!(!preview_on());
    }

    #[test]
    fn the_running_game_shows_by_itself() {
        let none: Vec<String> = Vec::new();
        assert_eq!(choose(&[(AION2, true, false), (POE2, false, false)], &none, None), Some(AION2));
        assert_eq!(choose(&[(AION2, false, false), (POE2, true, false)], &none, None), Some(POE2));
        assert_eq!(choose(&[(AION2, false, false), (POE2, false, false)], &none, Some(AION2)), None, "closed: nothing");
    }

    #[test]
    fn both_running_the_one_in_front_wins() {
        let none: Vec<String> = Vec::new();
        assert_eq!(choose(&[(AION2, true, false), (POE2, true, true)], &none, Some(AION2)), Some(POE2));
        assert_eq!(choose(&[(AION2, true, true), (POE2, true, false)], &none, Some(POE2)), Some(AION2));
        // The overlay or a browser in front: the one shown before stays.
        assert_eq!(choose(&[(AION2, true, false), (POE2, true, false)], &none, Some(POE2)), Some(POE2));
    }

    #[test]
    fn a_hidden_game_never_shows() {
        let hidden = vec![AION2.to_string()];
        assert_eq!(choose(&[(AION2, true, true), (POE2, false, false)], &hidden, None), None);
        assert_eq!(choose(&[(AION2, true, true), (POE2, true, false)], &hidden, None), Some(POE2));
    }

    #[test]
    fn the_start_page_only_without_a_game() {
        assert!(start_shown(None, false, true));
        assert!(!start_shown(Some(POE2), false, true), "a game runs");
        assert!(!start_shown(None, true, true), "closed by the player");
        assert!(!start_shown(None, false, false), "every game hidden");
    }

    /// TEST-3 A: started with no game running, the start page shows and
    /// neither the meter nor the PoE2 card does.
    #[test]
    fn a_fresh_start_without_a_game_shows_the_start_page() {
        let mut n = Now::default();
        let none = [(AION2, false, false), (POE2, false, false)];
        assert!(step(&mut n, &none), "start page shown");
        assert!(!shows(&n, AION2), "meter hidden");
        assert!(!shows(&n, POE2), "card hidden");
        // AION 2 starts: the meter, no start page; closed again: back.
        assert!(!step(&mut n, &[(AION2, true, true), (POE2, false, false)]));
        assert!(shows(&n, AION2));
        assert!(step(&mut n, &none));
        assert!(!shows(&n, AION2));
    }

    /// The windows get the flags every window has, or WebView2 refuses to
    /// make them (TEST-3 A: no start page, no PoE2 card).
    #[test]
    fn the_overlay_windows_share_the_meters_webview_flags() {
        for (file, text) in [("games.rs", include_str!("games.rs")), ("poe2/mod.rs", include_str!("poe2/mod.rs"))] {
            // Line ends as checked out (CRLF on a Windows runner): one kind.
            let text = text.replace("\r\n", "\n");
            let text = text.split("#[cfg(test)]\nmod tests").next().unwrap_or("");
            let builders = text.matches("WebviewWindowBuilder::new(").count();
            // Any indentation: share_process( right before the builder.
            let squeezed: String = text.split_whitespace().collect();
            let shared = squeezed.matches("share_process(tauri::WebviewWindowBuilder::new(").count();
            assert!(builders > 0 && builders == shared, "{file}: {builders} windows, {shared} with the flags");
        }
    }

    #[test]
    fn the_tile_follows_the_window() {
        assert!(still_open(500, false), "just opened, not on screen yet");
        assert!(still_open(60_000, true));
        assert!(!still_open(60_000, false), "closed with ✕ or the taskbar: the tile says Öffnen");
    }

    #[test]
    fn every_game_has_a_tile_in_three_languages() {
        for g in GAMES {
            assert!(g.line.iter().all(|l| !l.is_empty()), "{}", g.id);
        }
        let ids: Vec<_> = GAMES.iter().map(|g| g.id).collect();
        assert_eq!(ids, [AION2, POE2]);
    }
}

/// The first start with a game (or "Einführung erneut zeigen"): PoE2 gets
/// the three boxes on its card (2.1.32, "Erster Start in 20 Sekunden"),
/// AION 2 its introduction window.
pub fn start_intro(game: &str) {
    if game == POE2 {
        crate::loyd::guide::with(|g| {
            g.set_intro_seen(POE2);
            // 2.1.51b: the short tour after the first start's choice stays short.
            g.start_coach_first();
        });
    } else {
        crate::loyd::guide::open_intro(game);
    }
}
