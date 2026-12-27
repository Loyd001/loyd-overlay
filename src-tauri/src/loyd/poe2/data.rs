//! Daten-Update ohne App-Update (for the launch day): route, builds, bosses,
//! terms and dodge notes from loyd.gg's /data/poe2/, checked at the start, every
//! 30 minutes while PoE2 runs, and on "Daten jetzt prüfen" (Settings → Über).
//!
//! - Only JSON data, never code. Each file is read as its module reads it
//!   (fields, types) and must be plausible (not far fewer areas or builds than
//!   the copy in use); else it is dropped and the copy in use stays. The
//!   built-in data is always the last fallback; no net, no harm.
//! - Asked with If-None-Match / If-Modified-Since (the answer "unchanged" is
//!   cheap) until loyd.gg has an index of its files (LOYDGG-WUENSCHE.md).
//! - The player's progress is kept by step and node ids: new steps (act 5/6)
//!   simply come in, ticked ones stay ticked.
//! - Pictures the new builds name and the app does not carry: fetched once
//!   into the app's folder (poe2-img), only small webp files; else a shape.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use parking_lot::Mutex;
use serde_json::{Value, json};

use super::{Poe2, bosses, builds, callouts, endgame, glossary, route, sketches};

/// Settings → Über → "Daten jetzt prüfen": its value changes with each press.
pub const CHECK_KEY: &str = "loyd.poe2.dataCheck";

/// Umbau 3 (Setup-Größe, 19.12.: trade-stats.json was in the program twice – the item price and the waystone check each had
/// their own copy): the trade site's data built in once, for every part that reads it. A `static`, not a `const`: a const
/// is copied into every place that uses it.
pub static TRADE_STATS: &str = include_str!("../../../../src/data/poe2/trade-stats.json");
pub static TRADE_STATIC: &str = include_str!("../../../../src/data/poe2/trade-static.json");
/// What Settings → Über shows ("Daten-Stand …"), written after each check.
pub const STAND_KEY: &str = "loyd.poe2.dataStand";
pub const EVERY_MS: i64 = 30 * 60_000;
const TAGS: &str = "poe2-data-tags.json";
pub const IMG_DIR: &str = "poe2-img";
const IMG_MAX: usize = 512 * 1024;
const IMG_PER_CHECK: usize = 120;

/// A new copy of a list may not be much smaller than the one in use
/// (a half-written file on the site would else empty the card).
pub fn plausible(new_len: usize, old_len: usize, min: usize) -> bool {
    new_len >= min && new_len * 10 >= old_len * 6
}

/// One file: (url, ETag or Last-Modified kept). Ok(None): unchanged (304).
#[cfg(feature = "loyd-net")]
fn fetch(url: &str, tag: Option<&str>) -> Result<Option<(String, Option<String>)>, String> {
    tauri::async_runtime::block_on(async {
        let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(15)).user_agent("loyd-overlay").build().map_err(|e| e.to_string())?;
        let mut req = client.get(url);
        if let Some(t) = tag {
            req = if t.starts_with('"') || t.starts_with("W/") { req.header("If-None-Match", t) } else { req.header("If-Modified-Since", t) };
        }
        let resp = req.send().await.map_err(|e| e.to_string())?;
        if resp.status().as_u16() == 304 {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let h = |n: &str| resp.headers().get(n).and_then(|v| v.to_str().ok()).map(str::to_string);
        let tag = h("etag").or_else(|| h("last-modified"));
        let text = resp.text().await.map_err(|e| e.to_string())?;
        Ok(Some((text, tag)))
    })
}

#[cfg(not(feature = "loyd-net"))]
fn fetch(_url: &str, _tag: Option<&str>) -> Result<Option<(String, Option<String>)>, String> {
    Err("built without loyd-net".into())
}

#[cfg(feature = "loyd-net")]
fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
    tauri::async_runtime::block_on(async {
        let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(15)).user_agent("loyd-overlay").build().map_err(|e| e.to_string())?;
        let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        Ok(resp.bytes().await.map_err(|e| e.to_string())?.to_vec())
    })
}

#[cfg(not(feature = "loyd-net"))]
fn fetch_bytes(_url: &str) -> Result<Vec<u8>, String> {
    Err("built without loyd-net".into())
}

/// The first url that answers with a file `ok` takes (or "unchanged").
fn first(urls: &[&str], tags: &mut BTreeMap<String, String>, ok: impl Fn(&str) -> bool) -> Result<Option<String>, String> {
    let mut errors = Vec::new();
    for url in urls {
        match fetch(url, tags.get(*url).map(String::as_str)) {
            Ok(None) => return Ok(None),
            Ok(Some((text, tag))) if ok(&text) => {
                match tag {
                    Some(t) => tags.insert(url.to_string(), t),
                    None => tags.remove(*url),
                };
                return Ok(Some(text));
            }
            Ok(Some(_)) => errors.push(format!("{url}: not the expected format or too small")),
            Err(e) => errors.push(format!("{url}: {e}")),
        }
    }
    Err(errors.join("; "))
}

/// A picture path as builds.json names it, made safe: "knoten/x.webp".
pub fn img_path(icon: &str) -> Option<String> {
    let p = icon.strip_prefix("/img/poe2/")?;
    let (folder, file) = p.split_once('/')?;
    let ok = |s: &str, dot: bool| !s.is_empty() && s.len() < 80 && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_' || (dot && c == '.'));
    (ok(folder, false) && ok(file, true) && file.ends_with(".webp") && !file.contains("..")).then(|| format!("{folder}/{file}"))
}

/// A picture kept in the app's folder (fetched for new data).
pub fn cached_img(dir: &Path, path: &str) -> Option<Vec<u8>> {
    let safe = img_path(&format!("/img/poe2/{path}"))?;
    std::fs::read(dir.join(IMG_DIR).join(safe)).ok()
}

/// Pictures the builds name that the app neither carries nor kept yet.
fn fetch_pictures(dir: &Path, text: &str) -> usize {
    let mut icons = std::collections::BTreeSet::new();
    let _ = serde_json::from_str::<Value>(text).map(|v| collect_icons(&v, &mut icons));
    let mut got = 0;
    for icon in icons.into_iter().filter(|i| !super::img::has(i)).take(IMG_PER_CHECK) {
        let Some(path) = img_path(&icon) else { continue };
        let file = dir.join(IMG_DIR).join(&path);
        if file.exists() {
            continue;
        }
        if let Ok(bytes) = fetch_bytes(&format!("https://loyd.gg{icon}")) {
            if bytes.len() <= IMG_MAX && bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
                let _ = std::fs::create_dir_all(file.parent().unwrap_or(dir));
                if crate::atomic_file::write(&file, &bytes).is_ok() {
                    got += 1;
                }
            }
        }
    }
    got
}

fn collect_icons(v: &Value, out: &mut std::collections::BTreeSet<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                match (k.as_str(), x) {
                    ("icon", Value::String(s)) => {
                        out.insert(s.clone());
                    }
                    _ => collect_icons(x, out),
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|x| collect_icons(x, out)),
        _ => {}
    }
}

/// Check loyd.gg's data now: what came new, for the log and Settings.
pub fn refresh(state: &Arc<Mutex<Poe2>>, dir: &Path) -> Value {
    // First loyd.gg's switch (app-config.json): it may say "no data now".
    crate::loyd::remote::refresh();
    if crate::loyd::remote::off("daten") {
        crate::loyd::diag::line("poe2 data: switched off by loyd.gg");
        return json!({ "off": true });
    }
    let mut tags: BTreeMap<String, String> = super::read_json(&dir.join(TAGS));
    let mut new: Vec<&str> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    // Route: as route.rs reads it, and not far fewer areas than now.
    let (fields, areas_now) = {
        let s = state.lock();
        (s.fields.clone(), s.route.areas.len())
    };
    match first(&route::ROUTE_URLS, &mut tags, |t| route::Route::from_json(t, &fields).is_some_and(|r| plausible(r.areas.len(), areas_now, 10))) {
        Ok(Some(text)) => {
            if route::keep(dir, "poe2-route.json", &text).unwrap_or(false) {
                let (r, src) = route::Route::load(dir, &fields);
                state.lock().set_route(r, src);
                new.push("route");
            }
        }
        Ok(None) => {}
        Err(e) => errors.push(format!("route: {e}")),
    }
    // Builds (and their new pictures).
    let bf = builds::Fields::load(dir);
    let builds_now = state.lock().builds.builds.iter().filter(|b| !super::ownbuild::is_own(&b.slug)).count();
    match first(&builds::URLS, &mut tags, |t| builds::Builds::parse(t, &bf).is_some_and(|b| plausible(b.builds.len(), builds_now, 1))) {
        Ok(Some(text)) => {
            let pics = fetch_pictures(dir, &text);
            if route::keep(dir, "poe2-builds.json", &text).unwrap_or(false) || pics > 0 {
                let mut s = state.lock();
                // 2.3.1: the ticks know their steps before the new data comes (keep.rs), then move along.
                s.settle_picks();
                s.builds = builds::Builds::load(dir, &bf);
                // 2.4.0: the player's own builds behind them again.
                s.attach_own();
                // 2.1.51c: loyd.gg's `nachfolger` – a kept old build moves to its successor.
                s.migrate_picks(crate::clock::now_ms());
                drop(s);
                new.push("builds");
            }
        }
        Ok(None) => {}
        Err(e) => errors.push(format!("builds: {e}")),
    }
    // Terms, dodge notes, bosses.
    let terms_now = state.lock().glossary.terms.len();
    match first(&glossary::URLS, &mut tags, |t| glossary::Glossary::parse(t).is_some_and(|g| plausible(g.terms.len(), terms_now, 1))) {
        Ok(Some(text)) => {
            if route::keep(dir, "poe2-glossary.json", &text).unwrap_or(false) {
                state.lock().glossary = glossary::Glossary::load(dir);
                new.push("glossary");
            }
        }
        Ok(None) => {}
        Err(e) => errors.push(format!("glossary: {e}")),
    }
    match first(&callouts::URLS, &mut tags, |t| callouts::Callouts::parse(t).is_some()) {
        Ok(Some(text)) => {
            if route::keep(dir, "poe2-callouts.json", &text).unwrap_or(false) {
                state.lock().callouts = callouts::Callouts::load(dir);
                new.push("callouts");
            }
        }
        Ok(None) => {}
        Err(e) => errors.push(format!("callouts: {e}")),
    }
    // The endgame plan (2.1.31): loyd.gg's steps, else the ones built in.
    match first(&endgame::URLS, &mut tags, |t| endgame::Plan::parse(t).is_some()) {
        Ok(Some(text)) => {
            if route::keep(dir, endgame::KEPT, &text).unwrap_or(false) {
                state.lock().x.endgame = endgame::Plan::load(dir);
                new.push("endgame");
            }
        }
        Ok(None) => {}
        Err(e) => errors.push(format!("endgame: {e}")),
    }
    // 2.1.37 Gebietskarte ("loyd-poe2-karten"): new or changed areas on the launch
    // day without an app update; never far fewer areas than the copy in use.
    let sketches_now = state.lock().x.sketches.areas.len();
    match first(&sketches::URLS, &mut tags, |t| sketches::Sketches::parse(t).is_some_and(|s| plausible(s.areas.len(), sketches_now, 10))) {
        Ok(Some(text)) => {
            if route::keep(dir, sketches::KEPT, &text).unwrap_or(false) {
                state.lock().x.sketches = sketches::Sketches::load(dir);
                new.push("gebietskarten");
            }
        }
        Ok(None) => {}
        Err(e) => errors.push(format!("gebietskarten: {e}")),
    }
    // 2.1.43 (launch day): the log's line shapes (mod.rs load_patterns) – a changed Client.txt
    // followed without an app update; only a file that can follow the game is kept.
    match first(&super::PATTERNS_URLS, &mut tags, |t| super::parser::Patterns::parse(t).ok().is_some_and(|p| super::patterns_usable(&p))) {
        Ok(Some(text)) => {
            if route::keep(dir, super::PATTERNS_LOYDGG, &text).unwrap_or(false) {
                state.lock().patterns = super::load_patterns(dir);
                new.push("patterns");
            }
        }
        Ok(None) => {}
        Err(e) => errors.push(format!("patterns: {e}")),
    }
    let bf = bosses::Fields::load(dir);
    match bosses::download(dir, &bf) {
        Ok(true) => {
            state.lock().bosses = bosses::Bosses::load(dir, &bf);
            new.push("bosses");
        }
        Ok(false) => {}
        Err(e) => errors.push(format!("bosses: {e}")),
    }
    let _ = crate::atomic_file::write(&dir.join(TAGS), serde_json::to_string_pretty(&tags).unwrap_or_default().as_bytes());
    let now = crate::clock::now_ms();
    let report = json!({ "checked": now, "new": new, "errors": errors });
    crate::loyd::diag::line(&format!("poe2 data: {report}"));
    let stand = stand_line(dir, state, now);
    super::set_setting(STAND_KEY, &stand);
    report
}

/// "05.12.2026 09:15 · geprüft 09:40 · Route v2 · Builds 0.5.5": when the data
/// last changed (the newest kept file), when checked, the versions.
pub fn stand_line(dir: &Path, state: &Arc<Mutex<Poe2>>, checked: i64) -> String {
    use chrono::{Local, TimeZone};
    let newest = ["poe2-route.json", "poe2-builds.json", "poe2-bosses.json", "poe2-glossary.json", "poe2-callouts.json"]
        .iter()
        .filter_map(|f| std::fs::metadata(dir.join(f)).and_then(|m| m.modified()).ok())
        .max()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64);
    let fmt = |ms: i64, f: &str| Local.timestamp_millis_opt(ms).single().map(|t| t.format(f).to_string()).unwrap_or_default();
    let (route_v, builds_v) = {
        let s = state.lock();
        (s.route.version, builds_version(dir))
    };
    let mut parts = vec![newest.map(|n| fmt(n, "%d.%m.%Y %H:%M")).unwrap_or_else(|| "–".into())];
    parts.push(format!("✓ {}", fmt(checked, "%H:%M")));
    parts.push(format!("Route v{route_v}"));
    if let Some(v) = builds_version_text(builds_v) {
        parts.push(format!("Builds {v}"));
    }
    parts.join(" · ")
}

fn builds_version(dir: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(dir.join("poe2-builds.json")).ok().unwrap_or_else(|| builds::BUILT_IN.to_string());
    serde_json::from_str::<Value>(&text).ok().and_then(|v| v.get("version").cloned())
}

fn builds_version_text(v: Option<Value>) -> Option<String> {
    v.map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))
}

/// Where the kept pictures are (the server reads from there too).
pub fn img_dir(dir: &Path) -> PathBuf {
    dir.join(IMG_DIR)
}

/// 2.4.0: does a page answer, and how? Err(true): not in time, Err(false): not reached. Nothing of it is kept.
#[cfg(feature = "loyd-net")]
pub fn answers(url: &str) -> Result<u16, bool> {
    tauri::async_runtime::block_on(async {
        let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(8)).user_agent("loyd-overlay").build().map_err(|_| false)?;
        client.get(url).send().await.map(|r| r.status().as_u16()).map_err(|e| e.is_timeout())
    })
}

#[cfg(not(feature = "loyd-net"))]
pub fn answers(_url: &str) -> Result<u16, bool> {
    Err(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plausible_files_and_safe_pictures() {
        assert!(plausible(60, 60, 10) && plausible(80, 60, 10), "same or more");
        assert!(!plausible(20, 60, 10), "a third of the areas: dropped");
        assert!(!plausible(5, 0, 10), "too few at all");
        assert_eq!(img_path("/img/poe2/knoten/fire-1.webp").as_deref(), Some("knoten/fire-1.webp"));
        assert!(img_path("/img/poe2/../secrets.webp").is_none());
        assert!(img_path("/img/poe2/knoten/x.js").is_none());
        assert!(img_path("https://evil/img/poe2/a/b.webp").is_none());
        let mut set = std::collections::BTreeSet::new();
        collect_icons(&json!({ "builds": [{ "icon": { "klasse": "/img/poe2/klassen/witch.webp" }, "nodes": [{ "icon": "/img/poe2/knoten/a.webp" }] }] }), &mut set);
        assert!(set.contains("/img/poe2/knoten/a.webp"));
    }

    /// Old data, then data with a further act: the ticks stay, the new steps
    /// come in; a broken file changes nothing.
    #[test]
    fn new_data_keeps_the_progress() {
        let mut p = Poe2::for_test();
        let fields = p.fields.clone();
        let old = route::Route::from_json(route::BUILT_IN_ROUTE, &fields).unwrap();
        let step = old.areas.iter().flat_map(|a| a.steps.iter()).next().unwrap().id.clone();
        p.set_route(old.clone(), "built-in");
        p.progress.set("Me", &step, true);
        let before = p.progress.count("Me", &p.route);
        // Act 6 gets the areas of act 4 under new ids.
        let mut v: Value = serde_json::from_str(route::BUILT_IN_ROUTE).unwrap();
        let acts = v["acts"].as_array_mut().unwrap();
        let mut more = acts.iter().find(|a| a["nr"] == 4).unwrap()["areas"].clone();
        for a in more.as_array_mut().unwrap() {
            a["id"] = json!(format!("{}-a6", a["id"].as_str().unwrap_or("x")));
            for s in a["steps"].as_array_mut().into_iter().flatten() {
                s["id"] = json!(format!("{}-a6", s["id"].as_str().unwrap_or("y")));
            }
        }
        acts.iter_mut().find(|a| a["nr"] == 6).unwrap()["areas"] = more;
        let newer = route::Route::from_json(&v.to_string(), &fields).unwrap();
        assert!(newer.areas.len() > old.areas.len() && plausible(newer.areas.len(), old.areas.len(), 10));
        p.set_route(newer, "loyd.gg");
        let after = p.progress.count("Me", &p.route);
        assert!(p.progress.done("Me", &step), "still ticked");
        assert_eq!(after.0, before.0, "the same done");
        assert!(after.1 > before.1, "more steps to do: {before:?} → {after:?}");
        // A broken or empty file is no route.
        assert!(route::Route::from_json("{\"acts\": 5}", &fields).is_none());
        assert!(route::Route::from_json("<html>", &fields).is_none());
    }
}
