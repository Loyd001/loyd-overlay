//! 2.1.47: the app's sign of life for loyd.gg (APP-LEBENSZEICHEN.md of the loyd.gg project): while the
//! app runs, every 5 minutes a small POST to `https://loyd.gg/api/v1/lebenszeichen` – the app's
//! version, how it was installed (Store / GitHub), which game runs. Nothing else: no id, no random
//! number, no name, no path. Once after a new install ("install") and once after an update ("update"),
//! known from the last version started (kept in our own settings, never sent).
//! 2.1.48 (Loyd: how many use the app per day): the first sign of life of a calendar day (the PC's
//! own date) carries `"ersterHeute": true` – the day of the last one that arrived is kept in our own
//! settings (`DAY_KEY`, never sent). Still no id, no IP kept; loyd.gg counts "today at least once".
//! Format note for loyd.gg: LEBENSZEICHEN-ERSTER-HEUTE.md (planning folder).
//! 2.1.50 ("Weniger ist mehr" – how many use which view): with PoE2 running, the sign of life
//! carries `"modus": "einfach" | "profi" | "karte"` – the overlay's view as set (poe2-layout.json).
//! Still no id; loyd.gg only counts the sum per view. Note: LEBENSZEICHEN-MODUS.md (planning folder).
//!
//! Never blocks, never retries, never shows an error; a missed beat (the PC asleep) is not made up.
//! Off with Settings → "Anonymes Lebenszeichen an loyd.gg" (`KEY` = "false"), or from loyd.gg
//! (app-config "aus": "lebenszeichen").
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

pub const URL: &str = "https://loyd.gg/api/v1/lebenszeichen";
/// Settings: on unless "false".
pub const KEY: &str = "loyd.heartbeat";
/// The version started last (ours, never sent).
pub const LAST_KEY: &str = "loyd.lastVersion";
/// 2.1.48: the day (YYYY-MM-DD, the PC's date) of the last sign of life that arrived (ours, never sent).
pub const DAY_KEY: &str = "loyd.heartbeat.day";
pub const EVERY_SECS: u64 = 300;
/// loyd.gg's emergency switch name (remote.rs).
pub const OFF: &str = "lebenszeichen";

/// How the app was installed: the Store package, else the setup from GitHub/loyd.gg.
pub fn source() -> &'static str {
    if crate::loyd::store::is_store() { "store" } else { "github" }
}

/// The game running now: "poe2", "aion2", else "keins".
pub fn game_now() -> &'static str {
    match crate::loyd::games::running_now() {
        Some(g) if g == crate::loyd::games::POE2 => "poe2",
        Some(g) if g == crate::loyd::games::AION2 => "aion2",
        _ => "keins",
    }
}

/// The body, exactly as loyd.gg's format wants it (no further fields); 2.1.48: `"ersterHeute": true`
/// on the first sign of life of the day (left out otherwise).
pub fn body(version: &str, source: &str, game: &str, event: &str, first_today: bool) -> Value {
    let mut b = json!({ "format": "loyd-app-lebenszeichen", "version": 1, "app": version, "quelle": source, "spiel": game, "ereignis": event });
    if first_today && event == "lebenszeichen" {
        b["ersterHeute"] = json!(true);
    }
    b
}

/// 2.1.50: the PoE2 overlay's view – "einfach" (Einfach, also the lean one of a new install),
/// "profi" or "karte" (all in one card); None without a layout yet.
pub fn mode_of(dir: &Path) -> Option<&'static str> {
    let text = std::fs::read_to_string(dir.join(crate::loyd::poe2::parts::FILE)).ok()?;
    mode_name(serde_json::from_str::<Value>(&text).ok()?.get("preset")?.as_str()?)
}

pub fn mode_name(preset: &str) -> Option<&'static str> {
    match preset {
        "simple" => Some("einfach"),
        "pro" => Some("profi"),
        "card" => Some("karte"),
        _ => None,
    }
}

/// 2.1.50: the view only on the sign of life while PoE2 runs (never on install/update).
pub fn with_mode(mut b: Value, mode: Option<&str>) -> Value {
    if let Some(m) = mode.filter(|_| b["spiel"] == "poe2" && b["ereignis"] == "lebenszeichen") {
        b["modus"] = json!(m);
    }
    b
}

/// 2.1.48: the first sign of life today? (The day of the last one that arrived, and today.)
pub fn first_today(last_day: Option<&str>, today: &str) -> bool {
    last_day != Some(today)
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// "install", "update" or none, from the version started last; `others`: the app has settings already
/// (an install from before 2.1.47 counts as an update).
pub fn event_of(last: Option<&str>, me: &str, others: bool) -> Option<&'static str> {
    match last {
        None if others => Some("update"),
        None => Some("install"),
        Some(l) if crate::loyd::remote::older(l, me) => Some("update"),
        _ => None,
    }
}

fn setting(dir: &Path, key: &str) -> Option<String> {
    std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get(key).and_then(Value::as_str).map(str::to_string))
}

fn on(dir: &Path) -> bool {
    setting(dir, KEY).as_deref() != Some("false") && !crate::loyd::remote::off(OFF)
}

/// Before anything writes into the folder (loyd::start, before guide::init): an install from before –
/// the guide's file or a played run there (settings.json alone is written by every first start).
pub fn existing_install(dir: &Path) -> bool {
    [crate::loyd::guide::FILE, "poe2-run.json", "poe2-progress.json", "personal_bests.json", "character_sheets.json"].iter().any(|f| dir.join(f).exists())
}

/// Started once (loyd::start): the first beat soon after the start, then every 5 minutes.
pub fn start(app: tauri::AppHandle, dir: PathBuf, existing: bool) {
    // A test build (its folder ends in ".test") or a measuring build never counts.
    if dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(".test")) || std::env::var_os("LOYD_NO_DOWNLOAD").is_some() {
        return;
    }
    let me = app.package_info().version.to_string();
    std::thread::Builder::new()
        .name("loyd-heartbeat".into())
        .spawn(move || {
            // A moment after the start: the settings are there, the game known.
            std::thread::sleep(std::time::Duration::from_secs(15));
            // install / update: once, from the version started last.
            let event = event_of(setting(&dir, LAST_KEY).as_deref(), &me, existing);
            if setting(&dir, LAST_KEY).as_deref() != Some(me.as_str()) {
                set_last(&app, &me);
            }
            if on(&dir) {
                if let Some(e) = event {
                    send(&body(&me, source(), game_now(), e, false), &me);
                }
            }
            let mut next = std::time::Instant::now();
            loop {
                if std::time::Instant::now() >= next {
                    if on(&dir) {
                        // 2.1.48: the first of the day says so; the day is kept only once it arrived.
                        let day = today();
                        let first = first_today(setting(&dir, DAY_KEY).as_deref(), &day);
                        let b = with_mode(body(&me, source(), game_now(), "lebenszeichen", first), mode_of(&dir));
                        if send(&b, &me) && first {
                            set_setting(&app, DAY_KEY, &day);
                        }
                    }
                    // A fixed beat; after sleep the next one is simply the next, nothing made up.
                    next = std::time::Instant::now() + std::time::Duration::from_secs(EVERY_SECS);
                }
                std::thread::sleep(std::time::Duration::from_secs(5));
            }
        })
        .ok();
}

fn set_last(app: &tauri::AppHandle, me: &str) {
    set_setting(app, LAST_KEY, me);
}

fn set_setting(app: &tauri::AppHandle, key: &str, value: &str) {
    use tauri::Manager;
    if let Some(state) = app.try_state::<crate::app::AppState>() {
        state.settings.set(key, value);
    }
}

/// True when loyd.gg took it (2xx).
#[cfg(feature = "loyd-net")]
fn send(body: &Value, me: &str) -> bool {
    let ua = format!("loyd-overlay/{me}");
    let text = body.to_string();
    if text.len() > 1000 {
        return false;
    }
    let r: Result<u16, String> = tauri::async_runtime::block_on(async {
        let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(10)).user_agent(ua).build().map_err(|e| e.to_string())?;
        let resp = client.post(URL).header("Content-Type", "application/json").body(text).send().await.map_err(|e| e.without_url().to_string())?;
        Ok(resp.status().as_u16())
    });
    if let Ok(s) = r.as_ref() {
        if *s != 204 {
            crate::loyd::diag::line(&format!("heartbeat: {s}"));
        }
    }
    r.is_ok_and(|s| (200..300).contains(&s))
}

#[cfg(not(feature = "loyd-net"))]
fn send(_body: &Value, _me: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_is_exactly_loyd_ggs_format() {
        let b = body("2.1.47", "github", "poe2", "lebenszeichen", false);
        let keys: Vec<&String> = b.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["app", "ereignis", "format", "quelle", "spiel", "version"], "no further fields – no id, no name");
        assert_eq!((b["format"].as_str(), b["version"].as_u64()), (Some("loyd-app-lebenszeichen"), Some(1)));
        assert!(b.to_string().len() < 1000);
        assert!(["store", "github"].contains(&source()));
        assert!(["poe2", "aion2", "keins"].contains(&game_now()));
        // 2.1.48: the first of the day – one field more, nothing else.
        let f = body("2.1.48", "store", "keins", "lebenszeichen", true);
        let keys: Vec<&String> = f.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["app", "ereignis", "ersterHeute", "format", "quelle", "spiel", "version"]);
        assert_eq!(f["ersterHeute"], json!(true));
        assert!(body("2.1.48", "store", "keins", "install", true).get("ersterHeute").is_none(), "only on the sign of life, never on install/update");
        // 2.1.50: the view, only with PoE2 and only on the sign of life; still no id.
        let m = with_mode(body("2.1.50", "github", "poe2", "lebenszeichen", false), mode_name("simple"));
        let mut keys: Vec<&str> = m.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort();
        assert_eq!(keys, ["app", "ereignis", "format", "modus", "quelle", "spiel", "version"]);
        assert_eq!((mode_name("simple"), mode_name("pro"), mode_name("card"), mode_name("x")), (Some("einfach"), Some("profi"), Some("karte"), None));
        assert!(with_mode(body("2.1.50", "github", "aion2", "lebenszeichen", false), Some("profi")).get("modus").is_none(), "not with AION 2");
        assert!(with_mode(body("2.1.50", "github", "poe2", "update", false), Some("profi")).get("modus").is_none(), "not on an update");
        assert!(with_mode(body("2.1.50", "github", "poe2", "lebenszeichen", false), None).get("modus").is_none());
    }

    #[test]
    fn the_first_of_a_day_once() {
        assert!(first_today(None, "2026-12-13"), "never sent before: first");
        assert!(!first_today(Some("2026-12-13"), "2026-12-13"), "sent today already");
        assert!(first_today(Some("2026-12-12"), "2026-12-13"), "a new day");
        assert_eq!(today().len(), 10);
        // The day is kept only after loyd.gg took it (a missed one is carried by the next).
        let src = include_str!("heartbeat.rs");
        assert!(src.contains("let b = with_mode(body(&me, source(), game_now(), \"lebenszeichen\", first), mode_of(&dir));") && src.contains("if send(&b, &me) && first {"));
    }

    #[test]
    fn install_and_update_once() {
        assert_eq!(event_of(None, "2.1.47", false), Some("install"), "a new install");
        assert_eq!(event_of(None, "2.1.47", true), Some("update"), "2.1.46 or older had no entry, but settings");
        assert_eq!(event_of(Some("2.1.46"), "2.1.47", true), Some("update"));
        assert_eq!(event_of(Some("2.1.47"), "2.1.47", true), None, "the same version: nothing");
        assert_eq!(event_of(Some("2.1.48"), "2.1.47", true), None, "older again: nothing");
    }
}
