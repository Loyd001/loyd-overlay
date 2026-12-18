//! Automatic updates (feature `loyd-net`): Tauri's updater, with updates
//! signed by loyd.gg's update key (public half in tauri.conf.json; the
//! private half never in the repository).
//!
//! - Checks at the start and every `CHECK_EVERY`; Settings → "Jetzt nach
//!   Updates suchen" checks at once (`CHECK_NOW_KEY`).
//! - Downloads in the background; installs only while no game runs (else
//!   it waits, at the latest the next start). The installer (NSIS, for the
//!   current user: no Windows prompt) restarts the overlay.
//! - After it: once a note "Update auf 2.1.x installiert – Was ist neu?",
//!   from the release notes (`notes` in latest.json: a text, or
//!   `{"de": …, "en": …, "fr": …}`).
//! - No internet, no server: nothing is shown, it tries again later.
//! - 2.2.0 (update bridge): asks loyd.gg first, GitHub after it (`ENDPOINTS`), each with its own
//!   check: a source that does not answer, answers with no manifest (an HTML page, a 404) or whose
//!   download fails or is not signed by our key is skipped and the next one asked. A source that
//!   answers "nothing newer" is believed. Every download is checked against the same key as before
//!   (the plugin verifies before it installs); a wrong or missing signature is never installed and
//!   Settings says so ("unsafe"). So the repository can go private later: loyd.gg keeps serving.
//! - Off with Settings → "Automatisch aktualisieren" (`AUTO_KEY`).
//! - 2.1.48 (Loyd): while a game runs, it looks every 10 minutes (`check_every`); an update found
//!   then waits for the game to close – and the overlay says so once over the game, in a safe
//!   moment: "⬆️ Update X ist da – [Jetzt] [Später]" (poe2/attention.rs, `announce`). The Store
//!   package asks the Microsoft Store itself (store.rs, `store::update_version`) and its note opens
//!   the Store page.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::time::{Duration, Instant};

/// "Automatisch aktualisieren": on unless "false".
pub const AUTO_KEY: &str = "loyd.autoUpdate";
/// "Jetzt nach Updates suchen": a new value each press.
pub const CHECK_NOW_KEY: &str = "loyd.updateCheckNow";
/// What the last check came to, for Settings: "latest:<this version>", "found:<v>",
/// "installing:<v>", "waiting:<v>" (a game runs), "offline".
pub const STATUS_KEY: &str = "loyd.updateStatus";
/// The update about to be installed: version and notes, for the note after.
pub const PENDING_KEY: &str = "loyd.updatePending";

/// 2.2.0: where to look for updates, in this order (tauri.conf.json lists the same).
pub const ENDPOINTS: [&str; 2] = [
    "https://loyd.gg/app/update/latest.json",
    "https://github.com/Loyd001/loyd-overlay/releases/latest/download/latest.json",
];

/// The addresses to ask: `ENDPOINTS`, or for a test build `LOYD_UPDATE_URL` (one address, or
/// several separated by commas, in order).
pub fn endpoints(env: Option<&str>) -> Vec<String> {
    let own: Vec<String> = env.unwrap_or("").split(',').map(str::trim).filter(|u| !u.is_empty()).map(str::to_string).collect();
    if own.is_empty() { ENDPOINTS.iter().map(|u| u.to_string()).collect() } else { own }
}

/// What a source came to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fail {
    /// Not reachable, no manifest, download broken: ask the next one.
    Offline,
    /// The download is not signed by our key: never installed.
    Unsafe,
}

/// The status after every source failed: "unsafe" if one of them offered a badly signed
/// download (the player should know), else "offline".
pub fn fail_status(fails: &[Fail]) -> &'static str {
    if fails.contains(&Fail::Unsafe) { "unsafe" } else { "offline" }
}

pub const CHECK_EVERY: Duration = Duration::from_secs(4 * 3600);
/// 2.1.48: while a game runs (Loyd: "alle 10 Minuten").
pub const CHECK_PLAYING: Duration = Duration::from_secs(10 * 60);

/// 2.1.48: how often to look for an update – every 10 minutes while a game runs, else as before.
pub fn check_every(playing: bool) -> Duration {
    if playing { CHECK_PLAYING } else { CHECK_EVERY }
}

/// 2.1.48: the Store has an update for the Store package (its version).
static STORE_FOUND: parking_lot::Mutex<Option<String>> = parking_lot::Mutex::new(None);

/// 2.1.48: an update to tell about over the game: (version, through the Store). The downloaded one
/// waiting for the game to close, or the Store's.
pub fn announce() -> Option<(String, bool)> {
    if let Some(v) = STORE_FOUND.lock().clone() {
        return Some((v, true));
    }
    ready().map(|v| (v, false))
}
/// "Jetzt installieren" in the settings: a new value each press.
pub const INSTALL_NOW_KEY: &str = "loyd.updateInstallNow";

/// The update downloaded and waiting (a game runs): its version, for the
/// note "Update bereit" on the start page, the PoE2 card and the meter.
static READY: parking_lot::Mutex<Option<String>> = parking_lot::Mutex::new(None);
static INSTALL_NOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn ready() -> Option<String> {
    READY.lock().clone()
}

/// 2.1.47 (a player still on 2.1.38): an update that waits for the game to close, kept over restarts –
/// "{"v": version, "since": unix ms, "starts": app starts seen}". Waiting long (a day, or a second start):
/// the card says it plainly and offers "Jetzt installieren" (the overlay restarts, the game keeps running).
pub const WAIT_KEY: &str = "loyd.updateWaiting";
static LONG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The waiting update has waited long.
pub fn ready_long() -> bool {
    ready().is_some() && LONG.load(std::sync::atomic::Ordering::SeqCst)
}

/// Long: more than a day, or seen at a second start.
pub fn long_wait(since: i64, starts: u64, now: i64) -> bool {
    starts >= 2 || now - since > 24 * 3600 * 1000
}

/// The kept wait for `version`, counted on: (since, starts).
pub fn wait_entry(kept: Option<&str>, version: &str, now: i64, new_start: bool) -> (i64, u64) {
    let v: serde_json::Value = kept.and_then(|k| serde_json::from_str(k).ok()).unwrap_or_default();
    if v["v"].as_str() == Some(version) {
        (v["since"].as_i64().unwrap_or(now), v["starts"].as_u64().unwrap_or(1) + u64::from(new_start))
    } else {
        (now, 1)
    }
}

/// A check or download running (a second press is answered "busy").
static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What a press of "Jetzt nach Updates suchen" does (TEST-11: a second
/// press waited for ever while an update waited for the game to close).
#[derive(Debug, PartialEq)]
pub enum Press {
    /// Answer at once with this status.
    Answer(String),
    /// Look for an update.
    Check,
}

pub fn on_press(ready: Option<&str>, busy: bool) -> Press {
    match (ready, busy) {
        (Some(v), _) => Press::Answer(format!("ready:{v}")),
        (None, true) => Press::Answer("busy".into()),
        (None, false) => Press::Check,
    }
}

/// Settings: "true" in the Store package (updates through the Store).
pub const STORE_KEY: &str = "loyd.storeBuild";

/// "Jetzt installieren": install the waiting update now (the overlay
/// restarts; a running game is not touched).
pub fn install_now() {
    INSTALL_NOW.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// The release notes in `lang`: `notes` is a text, or JSON with de/en/fr.
pub fn notes_in(notes: &str, lang: &str) -> String {
    match serde_json::from_str::<serde_json::Value>(notes) {
        Ok(v) if v.is_object() => [lang, "de", "en", "fr"]
            .iter()
            .find_map(|l| v.get(*l).and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()))
            .unwrap_or("")
            .to_string(),
        _ => notes.trim().to_string(),
    }
}

/// The note after an update, in `lang`.
pub fn installed_note(version: &str, notes: &str, lang: &str) -> (String, String) {
    let (title, what) = match lang {
        "en" => (format!("Updated to {version}"), "What's new?"),
        "fr" => (format!("Mise à jour {version} installée"), "Quoi de neuf ?"),
        _ => (format!("Update auf {version} installiert"), "Was ist neu?"),
    };
    let body = notes_in(notes, lang);
    let text = if body.is_empty() { title.clone() } else { format!("{what}\n\n{body}") };
    (title, text)
}

/// Install now? Only with no game running (never mid-play).
pub fn may_install(game_running: bool) -> bool {
    !game_running
}

#[cfg(feature = "loyd-net")]
pub fn start(app: tauri::AppHandle) {
    use tauri::Manager;
    let Some(state) = app.try_state::<crate::app::AppState>() else { return };
    // 2.1.34: the Store package updates through the Store – our updater stays
    // off there; Settings says where updates come from.
    state.settings.set(STORE_KEY, if crate::loyd::store::is_store() { "true" } else { "false" });
    if crate::loyd::store::is_store() {
        // 2.1.48: the Store package asks the Store (no installer of ours) – only to tell about it.
        std::thread::Builder::new()
            .name("loyd-store-update".into())
            .spawn(|| {
                std::thread::sleep(Duration::from_secs(30));
                loop {
                    if let Some(v) = crate::loyd::store::update_version() {
                        if STORE_FOUND.lock().as_deref() != Some(v.as_str()) {
                            crate::loyd::diag::line(&format!("update: {v} in the Store"));
                        }
                        *STORE_FOUND.lock() = Some(v);
                    }
                    std::thread::sleep(check_every(crate::loyd::games::any_running()));
                }
            })
            .ok();
        return;
    }
    // An update just installed: say so once.
    if let Some(pending) = state.settings.get(PENDING_KEY).filter(|p| !p.is_empty()) {
        let v: serde_json::Value = serde_json::from_str(&pending).unwrap_or_default();
        let version = v.get("version").and_then(|x| x.as_str()).unwrap_or("");
        if version == app.package_info().version.to_string() {
            let lang = state.settings.get("dpsMeter.language").unwrap_or_else(|| "de".into());
            let (title, text) = installed_note(version, v.get("notes").and_then(|x| x.as_str()).unwrap_or(""), &lang);
            crate::loyd::diag::line(&format!("update: {version} installed"));
            crate::loyd::guide::show_note(title, text);
        }
        state.settings.set(PENDING_KEY, "");
    }
    tauri::async_runtime::spawn(async move {
        // The automatic check a moment after the start, not in its way; a
        // press of "Jetzt nach Updates suchen" is answered at once.
        let started = Instant::now();
        let mut last_check: Option<Instant> = None;
        // 2.1.47: an update waited at the last start too – one more start counted.
        if let Some(k) = setting(&app, WAIT_KEY).filter(|k| !k.is_empty()) {
            if let Some(v) = serde_json::from_str::<serde_json::Value>(&k).ok().and_then(|v| v["v"].as_str().map(str::to_string)) {
                let (since, starts) = wait_entry(Some(&k), &v, crate::clock::now_ms(), true);
                if let Some(state) = app.try_state::<crate::app::AppState>() {
                    state.settings.set(WAIT_KEY, &serde_json::json!({ "v": v, "since": since, "starts": starts }).to_string());
                }
            }
        }
        let mut now_seen = setting(&app, CHECK_NOW_KEY);
        loop {
            let asked = setting(&app, CHECK_NOW_KEY);
            let pressed = asked != now_seen;
            now_seen = asked;
            let auto = setting(&app, AUTO_KEY).as_deref() != Some("false");
            // 2.1.47: soon after the start (5 s, was 20 s) – mostly before a game runs, so it installs at once.
            // 2.1.48: every 10 minutes while a game runs.
            let due = started.elapsed() >= Duration::from_secs(5) && last_check.is_none_or(|t| t.elapsed() >= check_every(crate::loyd::games::any_running()));
            if pressed || (auto && due) {
                last_check = Some(Instant::now());
                match on_press(ready().as_deref(), BUSY.load(std::sync::atomic::Ordering::SeqCst)) {
                    Press::Answer(s) => {
                        if pressed {
                            status(&app, &s);
                        }
                    }
                    // Apart from this loop: waiting for the game to close
                    // never keeps a press from being answered.
                    Press::Check => {
                        BUSY.store(true, std::sync::atomic::Ordering::SeqCst);
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move {
                            check_and_install(&app).await;
                            BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
                        });
                    }
                }
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
}

#[cfg(feature = "loyd-net")]
fn setting(app: &tauri::AppHandle, key: &str) -> Option<String> {
    use tauri::Manager;
    app.try_state::<crate::app::AppState>()?.settings.get(key)
}

#[cfg(feature = "loyd-net")]
fn status(app: &tauri::AppHandle, value: &str) {
    use tauri::{Emitter, Manager};
    if let Some(state) = app.try_state::<crate::app::AppState>() {
        state.settings.set(STATUS_KEY, value);
    }
    let _ = app.emit("setting-changed", serde_json::json!({ "key": STATUS_KEY, "value": value }));
}

#[cfg(feature = "loyd-net")]
async fn check_and_install(app: &tauri::AppHandle) {
    use tauri::Manager;
    use tauri_plugin_updater::UpdaterExt;
    // 2.2.0: loyd.gg first, GitHub after it; a test build may point elsewhere (LOYD_UPDATE_URL).
    let mut fails = Vec::new();
    let mut got = None;
    for (n, url) in endpoints(std::env::var("LOYD_UPDATE_URL").ok().as_deref()).into_iter().enumerate() {
        let source = format!("source {}", n + 1);
        let updater = url
            .parse::<tauri::Url>()
            .map_err(|e| e.to_string())
            .and_then(|u| app.updater_builder().endpoints(vec![u]).map_err(|e| e.to_string()))
            .and_then(|b| b.timeout(Duration::from_secs(120)).build().map_err(|e| e.to_string()));
        let updater = match updater {
            Ok(u) => u,
            Err(e) => {
                crate::loyd::diag::line(&format!("update check ({source}): {e}"));
                fails.push(Fail::Offline);
                continue;
            }
        };
        let update = match updater.check().await {
            Ok(Some(u)) => u,
            Ok(None) => {
                // The source answered: nothing newer.
                status(app, &format!("latest:{}", app.package_info().version));
                return;
            }
            Err(e) => {
                // No internet, no server, no manifest there: the next source, else quietly later.
                crate::loyd::diag::line(&format!("update check ({source}): {e}"));
                fails.push(Fail::Offline);
                continue;
            }
        };
        let version = update.version.clone();
        crate::loyd::diag::line(&format!("update: {version} found ({source}), downloading"));
        status(app, &format!("found:{version}"));
        // download() checks the signature against our key before it hands the bytes over.
        match update.download(|_, _| {}, || {}).await {
            Ok(bytes) => {
                got = Some((update, bytes));
                break;
            }
            Err(e) => {
                let fail = if is_signature_error(&e) { Fail::Unsafe } else { Fail::Offline };
                crate::loyd::diag::line(&format!("update download ({source}{}): {e}", if fail == Fail::Unsafe { ", NOT SIGNED BY OUR KEY" } else { "" }));
                fails.push(fail);
            }
        }
    }
    let Some((update, bytes)) = got else {
        status(app, fail_status(&fails));
        return;
    };
    let version = update.version.clone();
    // Never while a game runs: wait for none (checked every few seconds).
    let mut told = false;
    let meter_asked = setting(app, INSTALL_NOW_KEY);
    INSTALL_NOW.store(false, std::sync::atomic::Ordering::SeqCst);
    while !may_install(crate::loyd::games::any_running())
        && !INSTALL_NOW.swap(false, std::sync::atomic::Ordering::SeqCst)
        && setting(app, INSTALL_NOW_KEY) == meter_asked
    {
        *READY.lock() = Some(version.clone());
        if !told {
            let now = crate::clock::now_ms();
            let (since, starts) = wait_entry(setting(app, WAIT_KEY).as_deref(), &version, now, false);
            LONG.store(long_wait(since, starts, now), std::sync::atomic::Ordering::SeqCst);
            if let Some(state) = app.try_state::<crate::app::AppState>() {
                state.settings.set(WAIT_KEY, &serde_json::json!({ "v": version, "since": since, "starts": starts }).to_string());
            }
            crate::loyd::diag::line(&format!("update: {version} waits until no game runs"));
            status(app, &format!("waiting:{version}"));
            told = true;
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
    *READY.lock() = None;
    LONG.store(false, std::sync::atomic::Ordering::SeqCst);
    status(app, &format!("installing:{version}"));
    if let Some(state) = app.try_state::<crate::app::AppState>() {
        state.settings.set(WAIT_KEY, "");
    }
    if let Some(state) = app.try_state::<crate::app::AppState>() {
        let pending = serde_json::json!({ "version": version, "notes": update.body.clone().unwrap_or_default() });
        state.settings.set(PENDING_KEY, &pending.to_string());
        let _ = state.settings.flush();
    }
    // A safety copy of the player's data first (Dokumente\loyd.gg\Sicherung).
    crate::loyd::backup::before_update();
    crate::loyd::diag::line(&format!("update: installing {version}"));
    // The installer ends the app at once: the tray icon away first (no ghost icon).
    crate::loyd::tray::remove_icon(app);
    if let Err(e) = update.install(bytes) {
        crate::loyd::diag::line(&format!("update install: {e}"));
        status(app, "offline");
    }
}

/// A download whose signature does not fit our key (or has none, or a wrong one).
#[cfg(feature = "loyd-net")]
fn is_signature_error(e: &tauri_plugin_updater::Error) -> bool {
    use tauri_plugin_updater::Error as E;
    matches!(e, E::Minisign(_) | E::Base64(_) | E::SignatureUtf8(_) | E::SignedVersionMismatch { .. } | E::MissingSignedVersion)
}

#[cfg(not(feature = "loyd-net"))]
pub fn start(_app: tauri::AppHandle) {}

/// Tauri's updater plugin (its address and key: tauri.conf.json).
#[cfg(feature = "loyd-net")]
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry, tauri_plugin_updater::Config> {
    tauri_plugin_updater::Builder::new().build()
}

#[cfg(not(feature = "loyd-net"))]
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("loyd-no-updater").build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_is_always_answered() {
        assert_eq!(on_press(Some("2.1.20"), false), Press::Answer("ready:2.1.20".into()), "ready: say so, no new search");
        assert_eq!(on_press(Some("2.1.20"), true), Press::Answer("ready:2.1.20".into()));
        assert_eq!(on_press(None, true), Press::Answer("busy".into()), "a search runs: say so");
        assert_eq!(on_press(None, false), Press::Check);
    }

    #[test]
    fn loyd_gg_first_then_github() {
        assert_eq!(endpoints(None), vec![ENDPOINTS[0].to_string(), ENDPOINTS[1].to_string()]);
        assert!(ENDPOINTS[0].starts_with("https://loyd.gg/") && ENDPOINTS[1].starts_with("https://github.com/Loyd001/"));
        assert_eq!(endpoints(Some("")), endpoints(None), "empty: the real addresses");
        assert_eq!(endpoints(Some(" http://127.0.0.1:1/a.json , http://127.0.0.1:2/b.json ")), vec!["http://127.0.0.1:1/a.json", "http://127.0.0.1:2/b.json"]);
        // tauri.conf.json says the same, in the same order.
        let conf: serde_json::Value = serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        let listed: Vec<&str> = conf["plugins"]["updater"]["endpoints"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert_eq!(listed, ENDPOINTS.to_vec());
        assert!(conf["plugins"]["updater"]["pubkey"].as_str().is_some_and(|k| k.len() > 40), "the key stays");
        assert!(conf["plugins"]["updater"].get("dangerousInsecureTransportProtocol").is_none(), "https only in releases");
        assert_eq!(fail_status(&[]), "offline");
        assert_eq!(fail_status(&[Fail::Offline, Fail::Offline]), "offline", "both away: quietly later");
        assert_eq!(fail_status(&[Fail::Unsafe, Fail::Offline]), "unsafe", "a bad signature is told");
    }

    #[test]
    fn notes_in_each_language_and_never_while_playing() {
        let n = r#"{"de":"Teilen ist immer da.","en":"Share is always there.","fr":"Partager est toujours là."}"#;
        assert_eq!(notes_in(n, "fr"), "Partager est toujours là.");
        assert_eq!(notes_in(n, "xx"), "Teilen ist immer da.", "German by default");
        assert_eq!(notes_in("Nur Text", "en"), "Nur Text");
        let (title, text) = installed_note("2.1.14", n, "de");
        assert_eq!(title, "Update auf 2.1.14 installiert");
        assert!(text.starts_with("Was ist neu?") && text.contains("Teilen"));
        assert!(!may_install(true), "a game runs: wait");
        // 2.1.47: waiting long – a day, or a second start – is said plainly.
        let day = 24 * 3600 * 1000;
        assert!(!long_wait(0, 1, day - 1) && long_wait(0, 1, day + 1) && long_wait(0, 2, 10));
        let k = r#"{"v":"2.1.47","since":5,"starts":1}"#;
        assert_eq!(wait_entry(Some(k), "2.1.47", 99, true), (5, 2), "the same update at the next start");
        assert_eq!(wait_entry(Some(k), "2.1.48", 99, false), (99, 1), "a newer one starts anew");
        assert_eq!(wait_entry(None, "2.1.47", 99, false), (99, 1));
        assert!(may_install(false));
        // 2.1.48: every 10 minutes while a game runs, else every 4 hours.
        assert_eq!(check_every(true), Duration::from_secs(600));
        assert_eq!(check_every(false), CHECK_EVERY);
        assert_eq!(announce(), None, "nothing found: nothing to tell");
        *READY.lock() = Some("2.1.99".into());
        assert_eq!(announce(), Some(("2.1.99".to_string(), false)));
        *STORE_FOUND.lock() = Some("2.1.98".into());
        assert_eq!(announce(), Some(("2.1.98".to_string(), true)), "the Store package: the Store's");
        *STORE_FOUND.lock() = None;
        *READY.lock() = None;
    }
}
