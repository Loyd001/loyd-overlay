//! Which game's overlay to show, without asking: the overlay looks every
//! half second whether the game runs. Path of Exile 2 runs → the "Was jetzt?"
//! card. None runs → a small start page with a tile; the tile opens the view by
//! hand (to set it up before playing). 2.2.0: Path of Exile 2 only (AION 2 is gone). A game can be hidden in Settings
//! (`loyd.games.<id>.hidden`): no tile, never shown.
//!
//! Another game later: an entry in `GAMES` (how to find it, its tile's
//! texts) and its view asking `visible(id)`.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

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
    /// The start page closed by the player: not again until a game ended (Umbau 2: it stays open while one runs).
    dismissed: bool,
    /// Umbau 2: started by Windows at sign-in – the main window waits for the first game.
    wait_for_game: bool,
    /// When the view was opened by hand (ms), to give it time to appear.
    manual_at: i64,
}

static NOW: Mutex<Now> = Mutex::new(Now { running: Vec::new(), active: None, manual: None, hidden: Vec::new(), dismissed: false, wait_for_game: false, manual_at: 0 });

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

/// The start page (the main window): open from the app's start, unless closed by the player or every game is
/// hidden. Umbau 2 (Loyd, 19.12.: „wie bei der Vorlage schon beim Start offen – minimieren oder auf dem zweiten
/// Bildschirm lassen, auch während PoE2 läuft“): a game running no longer hides it; the overlays run apart from it.
pub fn start_shown(_active: Option<&str>, dismissed: bool, any_game: bool) -> bool {
    !dismissed && any_game
}

/// Umbau 2: the settings switch „Beim Spielstart minimieren“ (off unless set).
pub const MIN_ON_GAME_KEY: &str = "loyd.hub.minOnGame";

/// The start page waits while the first start's questions are open.
pub fn start_after_setup(show: bool, asking: bool) -> bool {
    show && !asking
}

/// One look at the games (`seen`: id, running, in front): what to show;
/// true when the start page shows.
fn step(n: &mut Now, seen: &[(&'static str, bool, bool)]) -> bool {
    let before = n.active;
    let active = choose(seen, &n.hidden, n.active);
    n.active = active;
    n.running = seen.iter().filter(|(_, r, _)| *r).map(|(id, _, _)| *id).collect();
    if active.is_some() {
        n.manual = None;
    }
    // Umbau 2: closed while a game runs – it stays closed until the game ends (then it comes back);
    // started by Windows: it waits for the first game.
    if (before.is_some() && active.is_none()) || (active.is_some() && std::mem::take(&mut n.wait_for_game)) {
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

pub const START_LABEL: &str = "loyd-start";

/// "Position zurücksetzen": the start page in the middle.
pub fn reset_places(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window(START_LABEL) {
        let _ = w.center();
    }
    if let Some(dir) = crate::loyd::poe2::app_dir() {
        let _ = std::fs::remove_file(dir.join("start-window.json"));
    }
}

/// The app's Settings window: from the gear on the PoE2 card and the start page
/// (TEST-5: who plays only PoE2 did not find Settings).
pub fn open_settings(app: &tauri::AppHandle) {
    crate::loyd::settings::open(app);
}

/// "Öffnen" and a click on the icon next to the clock, a second start of the exe: always the main window, in front –
/// minimized, closed, off the screens or with PoE2 running (Loyd's game test of 26.12.: with the game running only the
/// overlays were shown, the minimized main window never came). Overlays hidden with F7 come back too.
pub fn open_from_tray(app: &tauri::AppHandle) {
    if NOW.lock().active == Some(POE2) {
        crate::loyd::poe2::show_card();
    }
    open_main(app);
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

/// Follow the games, every half second; the start page on `port`.
pub fn start(app: tauri::AppHandle, dir: PathBuf, port: Option<u16>) {
    // Started by Windows at sign-in: no window until a game starts or the
    // player opens one from the icon.
    if crate::loyd::tray::started_by_windows() {
        let mut n = NOW.lock();
        n.dismissed = true;
        n.wait_for_game = true;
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
                let mut it = o["size:".len()..].split(':');
                let h = it.next().and_then(|h| h.parse::<f64>().ok());
                // Umbau: never wider than the screen (a small or high-scaled one).
                let screen_w = w.current_monitor().ok().flatten().map(|m| m.size().width as f64 / m.scale_factor().max(0.5) - 40.0).unwrap_or(1400.0);
                let width = it.next().and_then(|v| v.parse::<f64>().ok()).map_or(560.0, |v| v.clamp(480.0, 1400.0).min(screen_w.max(480.0)));
                if let Some(h) = h {
                    let _ = w.set_size(tauri::LogicalSize::new(width, h.clamp(240.0, crate::loyd::poe2::max_height(&w))));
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
    if let Some(port) = port {
        create_start_window(&app, port, &dir);
    }
    std::thread::Builder::new()
        .name("loyd-games".into())
        .spawn(move || {
            let mut last_settings = Instant::now() - Duration::from_secs(60);
            let mut shown_start = None;
            let mut active_was: Option<&'static str> = None;
            let mut intro_asked: Vec<&'static str> = Vec::new();
            let mut intro_again: Option<String> = None;
            // 2.1.36: a new install's first start asks three questions first.
            let mut setup_asked = false;
            let mut was_running: Vec<&'static str> = Vec::new();
            // Umbau (Loyd, 19.12.): PoE2 already running when the app starts – no main window, a short note instead.
            let mut first_look = true;
            loop {
                if !setup_asked && crate::loyd::guide::with(|g| g.setup_due()).unwrap_or(false) {
                    setup_asked = crate::loyd::guide::open_setup();
                }
                if last_settings.elapsed() >= Duration::from_secs(2) {
                    last_settings = Instant::now();
                    // Umbau 2: the game's screen, for the main window's overlay editor (no lock held here).
                    crate::loyd::poe2::parts::screen_now();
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
                if std::mem::take(&mut first_look) && seen.iter().any(|(_, r, _)| *r) {
                    crate::loyd::poe2::hello_note();
                }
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
                    let shown = |l: &str| app.get_webview_window(l).is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false));
                    // 2.1.37: PoE2 as part windows – the knob shows whenever the overlay does.
                    let visible = shown(crate::loyd::poe2::WINDOW_LABEL) || shown(&crate::loyd::poe2::parts::label(crate::loyd::poe2::parts::KNOB));
                    if !still_open(crate::clock::now_ms() - at, visible) {
                        let mut n = NOW.lock();
                        if n.manual == Some(m) {
                            n.manual = None;
                            crate::loyd::diag::line(&format!("games: {m} closed another way, tile reset"));
                        }
                    }
                }
                let show_start = {
                    let mut n = NOW.lock();
                    let before = n.active;
                    let show = step(&mut n, &seen);
                    if n.active != before {
                        crate::loyd::diag::line(&format!("games: showing {:?}", n.active));
                        if let Some(a) = n.active {
                            *LAST_GAME.lock() = a;
                        }
                    }
                    show
                };
                // 2.2.0b (Loyd: the welcome and the start page came up together): while the first start's questions
                // are open, only they show; the start page after them.
                let show_start = start_after_setup(show_start, crate::loyd::guide::with(|g| g.setup_due()).unwrap_or(false));
                if shown_start != Some(show_start) {
                    crate::loyd::diag::line(&format!("games: start page {}", if show_start { "shown" } else { "hidden" }));
                    shown_start = Some(show_start);
                    // Umbau 2: with a game running it comes without taking the game's focus.
                    show_start_window(&app, show_start, !poe2_running());
                }
                // Umbau 2: „Beim Spielstart minimieren“ (Settings, off unless set) – once, as a game starts.
                let active_now = NOW.lock().active;
                if active_was.is_none() && active_now.is_some() && setting_in(&dir, MIN_ON_GAME_KEY) == "true" {
                    use tauri::Manager;
                    if let Some(w) = app.get_webview_window(START_LABEL) {
                        let _ = w.minimize();
                    }
                }
                active_was = active_now;
                std::thread::sleep(Duration::from_millis(500));
            }
        })
        .ok();
}

/// Umbau: the hub's size at the start (logical px). Umbau 2 (Loyd: „normales Windows-Fenster“): resizable,
/// maximizable, never smaller than this minimum.
pub const HUB_SIZE: (f64, f64) = (1280.0, 800.0);
pub const HUB_MIN: (f64, f64) = (960.0, 600.0);

/// The main window in front, asked for by the player – „Hauptfenster öffnen“ in the overlay controls, the icon next to
/// the clock, a second start (also while PoE2 runs).
pub fn open_main(app: &tauri::AppHandle) {
    use tauri::Manager;
    NOW.lock().dismissed = false;
    crate::loyd::diag::line("games: main window asked for");
    // Never built (it failed at the start): now.
    if app.get_webview_window(START_LABEL).is_none() {
        if let Some((port, dir)) = MADE_WITH.get() {
            create_start_window(app, *port, dir);
        }
    }
    show_start_window(app, true, true);
}

/// What the main window is built with (the port, the app's folder).
static MADE_WITH: std::sync::OnceLock<(u16, PathBuf)> = std::sync::OnceLock::new();

/// The main window at `r` (px: x, y, w, h) can be grabbed: enough of its title bar lies on a screen.
pub fn title_bar_seen(r: (i32, i32, i32, i32), screens: &[(i32, i32, i32, i32)]) -> bool {
    let bar = (r.0, r.1, r.0 + r.2, r.1 + 40);
    screens.iter().any(|s| {
        let w = bar.2.min(s.0 + s.2) - bar.0.max(s.0);
        let h = bar.3.min(s.1 + s.3) - bar.1.max(s.1);
        w >= 160.min(r.2) && h >= 24
    })
}

fn create_start_window(app: &tauri::AppHandle, port: u16, dir: &Path) {
    let _ = MADE_WITH.set((port, dir.to_path_buf()));
    // Umbau: the hub (hub.html) – the main window at the app's start.
    let Ok(url) = format!("http://127.0.0.1:{port}/hub").parse() else { return };
    crate::loyd::diag::line("start page: building");
    // With the flags every window has, or WebView2 refuses it (TEST-3: no
    // start page at all).
    let built = crate::platform::window::share_process(
        tauri::WebviewWindowBuilder::new(app, START_LABEL, tauri::WebviewUrl::External(url)),
        crate::platform::ProcessGroup::Plugins,
    )
        // Umbau 2: a normal Windows window (minimize, maximize, close, any screen), the dark title bar.
        .decorations(true)
        .theme(Some(tauri::Theme::Dark))
        .title("loyd.gg Overlay")
        .inner_size(HUB_SIZE.0, HUB_SIZE.1)
        .min_inner_size(HUB_MIN.0, HUB_MIN.1)
        .resizable(true)
        .maximizable(true)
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
            let kept_file = dir.join("start-window.json");
            w.on_window_event(move |e| {
                // Umbau 2: moved with the Windows title bar – kept for the next start (not when maximized).
                if let tauri::WindowEvent::Moved(p) = e {
                    if !win.is_maximized().unwrap_or(false) && !win.is_minimized().unwrap_or(false) {
                        let _ = crate::atomic_file::write(&kept_file, format!("[{},{}]", p.x, p.y).as_bytes());
                    }
                }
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

fn show_start_window(app: &tauri::AppHandle, show: bool, focus: bool) {
    use tauri::Manager;
    let Some(w) = app.get_webview_window(START_LABEL) else { return };
    if show {
        // In front when asked for or no game runs; with a game running it only shows (the game keeps the focus).
        let _ = w.show();
        if focus {
            let _ = w.unminimize();
            // On a screen that is gone: into the middle of one that is there.
            let screens: Vec<(i32, i32, i32, i32)> = w.available_monitors().unwrap_or_default().iter().map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32)).collect();
            if let (Ok(p), Ok(s)) = (w.outer_position(), w.outer_size()) {
                if !screens.is_empty() && !title_bar_seen((p.x, p.y, s.width as i32, s.height as i32), &screens) {
                    let _ = w.center();
                    if w.outer_position().is_ok_and(|p| !title_bar_seen((p.x, p.y, s.width as i32, s.height as i32), &screens)) {
                        let _ = w.set_position(tauri::PhysicalPosition::new(screens[0].0 + 40, screens[0].1 + 40));
                    }
                }
            }
            // Over the game even when Windows does not give it the front (a second start): on top once, then normal again.
            let _ = w.set_always_on_top(true);
            let _ = w.set_always_on_top(false);
            let _ = w.set_focus();
        }
    } else {
        let _ = w.hide();
    }
}

fn poe2_running() -> bool {
    crate::loyd::poe2::game_running()
}

/// 2.3.3 (02.01.2027: a Windows folder called „Path of Exile 2“ was taken for the game – the overlay came, and the main
/// window when it was closed): programs whose windows can carry the game's name and are not it.
#[cfg(any(windows, test))]
fn not_the_game(exe: &str) -> bool {
    const NO: [&str; 14] = [
        "explorer.exe", "steam.exe", "steamwebhelper.exe", "epicgameslauncher.exe", "epicwebhelper.exe", "chrome.exe", "msedge.exe",
        "firefox.exe", "opera.exe", "brave.exe", "vivaldi.exe", "discord.exe", "notepad.exe", "obs64.exe",
    ];
    let name = exe.rsplit(['\\', '/']).next().unwrap_or(exe);
    NO.iter().any(|n| n.eq_ignore_ascii_case(name))
}

/// The path of a window's program (as Windows tells it; nothing of the program is read). None: not told.
#[cfg(windows)]
fn window_exe(h: windows::Win32::Foundation::HWND) -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    use windows::core::PWSTR;
    unsafe {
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
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// 2.3.3: the game's window – of all with its title the first that is no folder, browser or launcher. A window whose
/// program Windows does not tell counts as the game (as before), so the real game is never missed.
#[cfg(windows)]
pub fn poe2_window() -> Option<windows::Win32::Foundation::HWND> {
    use windows::Win32::UI::WindowsAndMessaging::FindWindowExW;
    use windows::core::w;
    let mut after = None;
    // At most this many windows of that name: never an endless loop while windows come and go.
    for _ in 0..32 {
        let h = unsafe { FindWindowExW(None, after, None, w!("Path of Exile 2")) }.ok().filter(|h| !h.0.is_null())?;
        if !window_exe(h).is_some_and(|e| not_the_game(&e)) {
            return Some(h);
        }
        after = Some(h);
    }
    None
}

/// The running PoE2's own folder (its program's path, as Windows tells it;
/// nothing is read from the game), to find its Client.txt.
#[cfg(windows)]
pub fn poe2_exe_dir() -> Option<std::path::PathBuf> {
    window_exe(poe2_window()?).and_then(|p| std::path::PathBuf::from(p).parent().map(|d| d.to_path_buf()))
}

#[cfg(not(windows))]
pub fn poe2_exe_dir() -> Option<std::path::PathBuf> {
    None
}

#[cfg(windows)]
pub fn poe2_in_front() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let front = unsafe { GetForegroundWindow() };
    poe2_window().is_some_and(|h| h == front)
}

#[cfg(not(windows))]
fn poe2_in_front() -> bool {
    false
}

/// 2.3.1: PoE2 runs as administrator and this app does not: Windows then hides the keys pressed in it. Only the
/// process' rights are asked, nothing of the game is read.
#[cfg(windows)]
pub fn poe2_keys_hidden() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    // None: not told (Windows refuses) – no guess.
    let raised = |proc: HANDLE| -> Option<bool> {
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(proc, TOKEN_QUERY, &mut token).ok()?;
            let mut e = TOKEN_ELEVATION::default();
            let mut len = 0u32;
            let ok = GetTokenInformation(token, TokenElevation, Some(&mut e as *mut _ as *mut _), std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut len).is_ok();
            let _ = CloseHandle(token);
            ok.then_some(e.TokenIsElevated != 0)
        }
    };
    unsafe {
        if raised(GetCurrentProcess()) != Some(false) {
            return false;
        }
        let Some(h) = poe2_window() else { return false };
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let Ok(proc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        // A program with more rights than ours does not let its token be opened: that is the answer too.
        let out = raised(proc).unwrap_or(true);
        let _ = CloseHandle(proc);
        out
    }
}

#[cfg(not(windows))]
pub fn poe2_keys_hidden() -> bool {
    false
}

/// 2.1.37b: the middle of the game's window (screen px), to lay the overlay's
/// windows out on the screen it is on. Only where the window is – nothing of it is read.
#[cfg(windows)]
pub fn poe2_center() -> Option<(i32, i32)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    let h = poe2_window()?;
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

    /// Another game for the tests of the choice (the app knows only PoE2 since 2.2.0).
    const OTHER: &str = "other";

    /// 2.3.3, on a real Windows (the build's tests run on one): a window with the game's name is found, also behind another
    /// one of that name, and gone when it closes. Its program is this test, no folder and no browser.
    #[cfg(windows)]
    #[test]
    fn a_window_with_the_games_name_is_found() {
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP};
        use windows::core::w;
        let open = || unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("Path of Exile 2"), WS_POPUP, 0, 0, 200, 200, None, None, None, None) }.expect("a window");
        let (a, b) = (open(), open());
        assert!(window_exe(a).is_some_and(|e| e.to_lowercase().ends_with(".exe") && !not_the_game(&e)), "{:?}", window_exe(a));
        assert!(poe2_window().is_some_and(|h| h == a || h == b), "the game's window is found");
        assert!(poe2_exe_dir().is_some_and(|d| d.is_dir()), "its folder is told");
        unsafe {
            let _ = DestroyWindow(a);
            let _ = DestroyWindow(b);
        }
        assert!(poe2_window().is_none(), "closed: no game");
    }

    /// 2.3.3: an Explorer window on the folder „Path of Exile 2“ brought the overlay, closing it the main window.
    #[test]
    fn a_folder_called_like_the_game_is_not_the_game() {
        for no in ["C:\\Windows\\explorer.exe", "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe", "C:\\Program Files (x86)\\Steam\\bin\\cef\\cef.win64\\steamwebhelper.exe", "EXPLORER.EXE"] {
            assert!(not_the_game(no), "{no}");
        }
        for yes in ["C:\\Program Files (x86)\\Steam\\steamapps\\common\\Path of Exile 2\\PathOfExileSteam.exe", "D:\\Grinding Gear Games\\Path of Exile 2\\PathOfExile.exe", "D:\\explorer.exe\\PathOfExile.exe", ""] {
            assert!(!not_the_game(yes), "{yes}");
        }
        // Every place that looks for the game asks `poe2_window` (only there by the title).
        for (f, src) in [("games.rs", include_str!("games.rs")), ("mod.rs", include_str!("poe2/mod.rs")), ("panes.rs", include_str!("poe2/panes.rs"))] {
            assert!(!src.contains(&["FindWindowW(None, w!(", "\"Path of Exile 2"].concat()), "{f} looks for the title alone");
        }
    }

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
        assert_eq!(choose(&[(OTHER, true, false), (POE2, false, false)], &none, None), Some(OTHER));
        assert_eq!(choose(&[(OTHER, false, false), (POE2, true, false)], &none, None), Some(POE2));
        assert_eq!(choose(&[(OTHER, false, false), (POE2, false, false)], &none, Some(OTHER)), None, "closed: nothing");
    }

    #[test]
    fn both_running_the_one_in_front_wins() {
        let none: Vec<String> = Vec::new();
        assert_eq!(choose(&[(OTHER, true, false), (POE2, true, true)], &none, Some(OTHER)), Some(POE2));
        assert_eq!(choose(&[(OTHER, true, true), (POE2, true, false)], &none, Some(POE2)), Some(OTHER));
        // The overlay or a browser in front: the one shown before stays.
        assert_eq!(choose(&[(OTHER, true, false), (POE2, true, false)], &none, Some(POE2)), Some(POE2));
    }

    #[test]
    fn a_hidden_game_never_shows() {
        let hidden = vec![OTHER.to_string()];
        assert_eq!(choose(&[(OTHER, true, true), (POE2, false, false)], &hidden, None), None);
        assert_eq!(choose(&[(OTHER, true, true), (POE2, true, false)], &hidden, None), Some(POE2));
    }

    /// Loyd's game test of 26.12.: minimized, the icon next to the clock brought nothing while PoE2 ran.
    #[test]
    fn the_main_window_always_opens() {
        let src = include_str!("games.rs");
        let f = |name: &str| {
            let t = &src[src.find(name).unwrap()..];
            t[..t.find("\n}\n").unwrap()].to_string()
        };
        assert!(f("pub fn open_from_tray(").ends_with("    open_main(app);"), "whatever game runs");
        let show = f("fn show_start_window(");
        let at = |s: &str| show.find(s).unwrap_or_else(|| panic!("{s}"));
        assert!(at("w.show()") < at("w.unminimize()") && at("w.unminimize()") < at("title_bar_seen") && at("set_always_on_top(false)") < at("w.set_focus()"));
        // The icon, „Öffnen“ and a second start of the exe: the same way.
        let tray = include_str!("tray.rs");
        assert!(tray.contains("open(tray.app_handle());") && tray.contains("\"loyd-open\" => open(app),") && tray.contains("crate::loyd::games::open_from_tray(app);"));
        assert!(include_str!("../app.rs").contains("crate::loyd::tray::open(app);"));
        let c = include_str!("control.html");
        for w in ["Hauptfenster öffnen", "Open main window", "Ouvrir la fenêtre"] {
            assert!(c.contains(&format!("app: \"{w}\"")), "{w}");
        }
        // Its place: on one of two screens, on one that is gone, minimized (Windows keeps it at -32000), only a corner left.
        let two = [(0, 0, 2560, 1440), (-1920, 200, 1920, 1080)];
        assert!(title_bar_seen((600, 300, 1280, 800), &two) && title_bar_seen((-1500, 400, 1280, 800), &two));
        assert!(!title_bar_seen((-1500, 400, 1280, 800), &two[..1]), "the second screen is gone");
        assert!(!title_bar_seen((-32000, -32000, 160, 28), &two));
        assert!(!title_bar_seen((2500, 300, 1280, 800), &two[..1]) && !title_bar_seen((600, -100, 1280, 800), &two[..1]), "nothing to grab it by");
        assert!(title_bar_seen((-8, -8, 2576, 1456), &two[..1]), "maximized");
    }

    /// 2.2.0b: first the welcome questions, the start page only after them.
    #[test]
    fn the_start_page_waits_for_the_welcome() {
        assert!(!start_after_setup(true, true), "questions open: no start page");
        assert!(start_after_setup(true, false), "answered or skipped: the start page");
        assert!(!start_after_setup(false, false));
    }

    #[test]
    fn the_start_page_also_with_a_game() {
        assert!(start_shown(None, false, true));
        // Umbau 2 (Loyd: the main window open from the start, also while PoE2 runs).
        assert!(start_shown(Some(POE2), false, true), "a game runs: it stays");
        assert!(!start_shown(None, true, true), "closed by the player");
        assert!(!start_shown(None, false, false), "every game hidden");
    }

    /// TEST-3 A: started with no game running, the start page shows and
    /// the PoE2 card does not.
    #[test]
    fn a_fresh_start_without_a_game_shows_the_start_page() {
        let mut n = Now::default();
        let none = [(OTHER, false, false), (POE2, false, false)];
        assert!(step(&mut n, &none), "start page shown");
        assert!(!shows(&n, OTHER));
        assert!(!shows(&n, POE2), "card hidden");
        // A game starts: its view, and the start page stays (Umbau 2); the game ends: its view goes.
        assert!(step(&mut n, &[(OTHER, true, true), (POE2, false, false)]));
        assert!(shows(&n, OTHER));
        assert!(step(&mut n, &none));
        assert!(!shows(&n, OTHER));
        // Closed while a game runs: it stays closed; the game ends: it comes back.
        let game = [(OTHER, false, false), (POE2, true, true)];
        assert!(step(&mut n, &game));
        n.dismissed = true;
        assert!(!step(&mut n, &game), "closed by the player");
        assert!(step(&mut n, &none), "the game ended: back");
        // Started by Windows at sign-in: none until the first game.
        let mut w = Now { dismissed: true, wait_for_game: true, ..Now::default() };
        assert!(!step(&mut w, &none));
        assert!(step(&mut w, &game), "the first game: it comes");
        assert!(src_has_min_switch());
    }

    fn src_has_min_switch() -> bool {
        let s = include_str!("settings.html");
        s.contains("[\"loyd.hub.minOnGame\", false,")
    }

    /// The windows get the flags every window has, or WebView2 refuses to
    /// make them (TEST-3 A: no start page, no PoE2 card).
    #[test]
    fn the_overlay_windows_share_the_webview_flags() {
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
        assert_eq!(ids, [POE2], "2.2.0: Path of Exile 2 only");
    }
}

/// The first start with a game (or "Einführung erneut zeigen"): PoE2 gets
/// the three boxes on its card (2.1.32, "Erster Start in 20 Sekunden").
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
