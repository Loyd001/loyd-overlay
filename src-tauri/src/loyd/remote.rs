//! The emergency switch from loyd.gg (launch day): a small file,
//! `https://loyd.gg/data/app-config.json`, read at the start and with every
//! data check. It can switch single functions off and show a short note on
//! the card and the start page, without an app update; with `minVersion`
//! an older app says "Bitte aktualisieren". Missing or broken: all on, as
//! always. Only data, never code; the app ignores what it does not know.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use parking_lot::Mutex;
use serde_json::{Value, json};

pub const URL: &str = "https://loyd.gg/data/app-config.json";

/// What loyd.gg can switch off ("aus").
pub const FUNCTIONS: [&str; 10] = ["preischeck", "handel", "rennen", "live", "filter", "itemcheck", "daten", "discord", "meldung", "lebenszeichen"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Config {
    pub off: Vec<String>,
    /// The note per language, until when (unix ms; 0: no end).
    pub note: std::collections::BTreeMap<String, String>,
    pub note_until: i64,
    pub min_version: Option<String>,
    /// 2.1.40: the 1.0 note at the build's way ("poe2_build_hinweis": true/false); None: by the time.
    pub build_note: Option<bool>,
    /// 2.1.40, plan B: the simple loot filter ("poe2_filter_einfach": true).
    pub filter_simple: bool,
    /// 2.1.40: the Twitch Drops note ("drops_hinweis": true/false); None: by the time.
    pub drops_note: Option<bool>,
    /// 2.1.47: the note only for the Store package ("store") or the loyd.gg/GitHub one ("github")
    /// ("hinweisFuer"; missing or "alle": everyone).
    pub note_for: Option<String>,
    /// 2.1.47: the note only up to this version ("hinweisBisVersion": "2.1.45" – 2.1.46 does not see it).
    pub note_upto: Option<String>,
}

static NOW: Mutex<Option<Config>> = Mutex::new(None);

/// The file read: only what fits the format; None for anything else.
pub fn read(text: &str) -> Option<Config> {
    let v: Value = serde_json::from_str(text).ok()?;
    if v.get("format").and_then(Value::as_str) != Some("loyd-app-config") {
        return None;
    }
    let off = v.get("aus").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).filter(|f| FUNCTIONS.contains(f)).map(str::to_string).collect()).unwrap_or_default();
    let note = v.get("hinweis").and_then(Value::as_object).map(|m| {
        m.iter().filter(|(k, _)| ["de", "en", "fr"].contains(&k.as_str())).filter_map(|(k, x)| x.as_str().map(|t| (k.clone(), t.chars().take(200).collect::<String>()))).filter(|(_, t)| !t.trim().is_empty()).collect()
    }).unwrap_or_default();
    let note_until = v.get("hinweisBis").and_then(Value::as_str).and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok()).map(|t| t.timestamp_millis()).unwrap_or(0);
    let min_version = v.get("minVersion").and_then(Value::as_str).filter(|m| parse_version(m).is_some()).map(str::to_string);
    let build_note = v.get("poe2_build_hinweis").and_then(Value::as_bool);
    let filter_simple = v.get("poe2_filter_einfach").and_then(Value::as_bool).unwrap_or(false);
    let drops_note = v.get("drops_hinweis").and_then(Value::as_bool);
    let note_for = v.get("hinweisFuer").and_then(Value::as_str).filter(|f| ["store", "github"].contains(f)).map(str::to_string);
    let note_upto = v.get("hinweisBisVersion").and_then(Value::as_str).filter(|m| parse_version(m).is_some()).map(str::to_string);
    Some(Config { off, note, note_until, min_version, build_note, filter_simple, drops_note, note_for, note_upto })
}

fn parse_version(v: &str) -> Option<(u32, u32, u32)> {
    let mut p = v.trim().trim_start_matches('v').split('.').map(|x| x.parse::<u32>().ok());
    Some((p.next()??, p.next()??, p.next().flatten().unwrap_or(0)))
}

/// `have` older than `need`.
pub fn older(have: &str, need: &str) -> bool {
    matches!((parse_version(have), parse_version(need)), (Some(a), Some(b)) if a < b)
}

pub fn set(c: Option<Config>) {
    *NOW.lock() = c;
}

/// Switched off from loyd.gg.
pub fn off(function: &str) -> bool {
    NOW.lock().as_ref().is_some_and(|c| c.off.iter().any(|f| f == function))
}

/// 2.1.40 (PoE2 1.0, the passive tree reworked): the note at the build's way and "Im Spiel
/// anzeigen" ("Der Weg wird gerade auf 1.0 aktualisiert …"). loyd.gg decides with
/// "poe2_build_hinweis" (true: show, false: hide – the ways are updated); without it, or without
/// the file: shown from the launch (Fri 11.12.2026 19:00 UTC, `live::LAUNCH_AT`).
/// 2.1.41: with the 1.0 tree built in (the ways are on 1.0) not by the time any more – only
/// builds with a replaced point get a short note of their own (builds.rs `v10`); loyd.gg's
/// switch still decides when set.
pub fn build_note(now: i64) -> bool {
    build_note_of(NOW.lock().as_ref(), now, crate::loyd::poe2::baum::get().is_1_0())
}

fn build_note_of(c: Option<&Config>, now: i64, tree_1_0: bool) -> bool {
    match c.and_then(|c| c.build_note) {
        Some(on) => on,
        None => !tree_1_0 && crate::loyd::live::LAUNCH_AT.is_some_and(|at| now >= at),
    }
}

/// 2.1.40: "🎁 Twitch Drops aktiv" on the card – loyd.gg decides with "drops_hinweis" (false: off,
/// true: on until the Drops end); without it: from the launch to 26.12. (`live::drops_time`).
pub fn drops_on(now: i64) -> bool {
    drops_on_of(NOW.lock().as_ref(), now)
}

fn drops_on_of(c: Option<&Config>, now: i64) -> bool {
    match c.and_then(|c| c.drops_note) {
        Some(on) => on && now < crate::loyd::live::DROPS_END,
        None => crate::loyd::live::drops_time(now),
    }
}

/// 2.1.40, plan B: loyd.gg asks for the simple loot filter (filter.rs `simple_text`).
pub fn filter_simple() -> bool {
    NOW.lock().as_ref().is_some_and(|c| c.filter_simple)
}

/// For the card and the start page: the note, and "Bitte aktualisieren".
pub fn json(lang: &str, version: &str, now: i64) -> Value {
    json_of(NOW.lock().as_ref(), lang, version, now, crate::loyd::store::is_store())
}

fn json_of(c: Option<&Config>, lang: &str, version: &str, now: i64, store: bool) -> Value {
    let Some(c) = c else { return Value::Null };
    // 2.1.47: only for whom it is meant (Store or loyd.gg/GitHub, up to a version).
    let meant = match c.note_for.as_deref() {
        Some("store") => store,
        Some("github") => !store,
        _ => true,
    } && c.note_upto.as_deref().is_none_or(|m| !older(m, version));
    let note = (meant && (c.note_until == 0 || now < c.note_until)).then(|| c.note.get(lang).or_else(|| c.note.get("de")).cloned()).flatten();
    let update = c.min_version.as_deref().is_some_and(|m| older(version, m));
    if note.is_none() && !update {
        return Value::Null;
    }
    // 2.1.47: the Store package updates through the Store – its button opens the Store page.
    json!({ "note": note, "update": update, "minVersion": c.min_version, "store": store })
}

/// Read loyd.gg's file now (start, data check). Not there or broken: all on.
pub fn refresh() {
    let got = crate::loyd::poe2::route::fetch_first(&[URL], |t| read(t).is_some()).ok().and_then(|t| read(&t));
    if got.as_ref().is_some_and(|c| !c.off.is_empty() || !c.note.is_empty()) {
        crate::loyd::diag::line(&format!("app-config: off {:?}, note {}", got.as_ref().map(|c| &c.off), got.as_ref().is_some_and(|c| !c.note.is_empty())));
    }
    set(got);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_reads_only_what_fits() {
        let c = read(r#"{"format":"loyd-app-config","version":1,"aus":["preischeck","handel","unbekannt"],"hinweis":{"de":"Handelsseite hakt – Preis-Check kurz aus.","en":"Trade site trouble – price check off for now."},"minVersion":"2.1.29"}"#).unwrap();
        assert_eq!(c.off, vec!["preischeck".to_string(), "handel".to_string()], "unknown names ignored");
        assert_eq!(c.min_version.as_deref(), Some("2.1.29"));
        assert!(read("{}").is_none() && read("<html>404</html>").is_none() && read(r#"{"format":"x"}"#).is_none());
        assert!(older("2.1.28", "2.1.29") && !older("2.1.30", "2.1.29") && !older("2.1.29", "2.1.29") && older("2.0.99", "2.1.0"));
        // (The global switch is not set here: other tests run at the same time.)
        let j = json_of(Some(&c), "en", "2.1.28", 0, false);
        assert_eq!((j["note"].as_str().is_some(), j["update"].as_bool()), (true, Some(true)));
        assert_eq!(json_of(Some(&c), "fr", "2.1.30", 0, false)["note"].as_str().map(|n| n.starts_with("Handelsseite")), Some(true), "no FR note: the German one");
        // An expired note and a current version: nothing to show.
        let old = read(r#"{"format":"loyd-app-config","hinweis":{"de":"alt"},"hinweisBis":"2020-01-01T00:00:00Z","minVersion":"2.1.0"}"#);
        assert!(json_of(old.as_ref(), "de", "2.1.30", 1_800_000_000_000, false).is_null());
        assert!(json_of(None, "de", "2.1.30", 0, false).is_null() && !off("unbekannt"), "no file: all on");
        // 2.1.47: a note only for the Store package, only up to 2.1.45.
        let c = read(r#"{"format":"loyd-app-config","hinweis":{"de":"Update kommt über den Store"},"hinweisFuer":"store","hinweisBisVersion":"2.1.45"}"#).unwrap();
        assert!(json_of(Some(&c), "de", "2.1.40", 0, true)["note"].is_string(), "Store 2.1.40: shown");
        assert!(json_of(Some(&c), "de", "2.1.40", 0, false).is_null(), "GitHub: not for it");
        assert!(json_of(Some(&c), "de", "2.1.46", 0, true).is_null(), "2.1.46: newer than meant");
        assert!(json_of(Some(&c), "de", "2.1.45", 0, true)["note"].is_string(), "up to and with 2.1.45");
        let g = read(r#"{"format":"loyd-app-config","hinweis":{"de":"x"},"hinweisFuer":"github"}"#).unwrap();
        assert!(json_of(Some(&g), "de", "2.1.40", 0, false)["note"].is_string() && json_of(Some(&g), "de", "2.1.40", 0, true).is_null());
        let all = read(r#"{"format":"loyd-app-config","hinweis":{"de":"x"},"hinweisFuer":"alle","hinweisBisVersion":"kaputt"}"#).unwrap();
        assert!(json_of(Some(&all), "de", "9.9.9", 0, true)["note"].is_string(), "unknown values: for everyone");
        assert_eq!(json_of(Some(&read(r#"{"format":"loyd-app-config","minVersion":"2.1.47"}"#).unwrap()), "de", "2.1.40", 0, true)["store"], true);
        // 2.1.40: the 1.0 note at the build's way – by the time, unless loyd.gg says otherwise.
        let launch = crate::loyd::live::LAUNCH_AT.unwrap();
        assert!(!build_note_of(None, launch - 1, false) && build_note_of(None, launch, false), "no file: from 11.12. 19:00 UTC");
        // 2.1.41: the tree built in is 1.0: no note by the time, loyd.gg's switch still decides.
        assert!(!build_note_of(None, launch + 3_600_000, true), "1.0 tree: not by the time");
        let on = read(r#"{"format":"loyd-app-config","poe2_build_hinweis":true}"#).unwrap();
        assert!(build_note_of(Some(&on), launch + 3_600_000, true), "1.0 tree: switched on from loyd.gg");
        assert_eq!(c.build_note, None, "an older file without the field");
        let off_now = read(r#"{"format":"loyd-app-config","poe2_build_hinweis":false}"#).unwrap();
        assert!(!build_note_of(Some(&off_now), launch + 3_600_000, false), "switched off from loyd.gg");
        let on_early = read(r#"{"format":"loyd-app-config","poe2_build_hinweis":true}"#).unwrap();
        assert!(build_note_of(Some(&on_early), launch - 3_600_000, false), "switched on early from loyd.gg");
        let other = read(r#"{"format":"loyd-app-config","poe2_build_hinweis":"ja"}"#).unwrap();
        assert_eq!(other.build_note, None, "not true/false: by the time");
        assert!(build_note_of(Some(&other), launch, false));
        assert!(!drops_on_of(None, launch - 1) && drops_on_of(None, launch) && drops_on_of(Some(&c), launch), "by the time");
        let drops_off = read(r#"{"format":"loyd-app-config","drops_hinweis":false}"#).unwrap();
        assert!(!drops_on_of(Some(&drops_off), launch + 3_600_000), "switched off from loyd.gg");
        assert!(!c.filter_simple && read(r#"{"format":"loyd-app-config","poe2_filter_einfach":true}"#).unwrap().filter_simple);
    }
}
