//! 2.1.53: Aion 2 Season 2 (start 16.12.2026, 08:00 MEZ) in the overlay – one window (panel mode
//! `aion-s2`): the start list to tick (per character), the combat power check for the Submerged Life
//! Temple, the Arcana for your own class (PvE/PvP).
//!
//! - Data from loyd.gg (`/data/aion/saison-2.json`, `/data/aion/saison-2-code.json`), kept in the app's
//!   folder; live data always before what the app carries (`GRENZEN`, the thresholds of loyd.gg's
//!   `js/s2check.js`, marked „vorläufig“).
//! - Your class and combat power from the A2Tools core (`DataStorage::local_profile`, the game's own
//!   packets). Not known (the app started mid-game, or the patch changed the packets): „wird nach dem
//!   nächsten Teleport erkannt“ and a field to enter it. Nothing here may fail when the packets change.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Season 2 starts after the maintenance on 16.12.2026, 08:00 MEZ (07:00 UTC).
pub const START_MS: i64 = 1_797_404_400_000;

pub const URL_S2: [&str; 1] = ["https://loyd.gg/data/aion/saison-2.json"];
pub const URL_CODE: [&str; 1] = ["https://loyd.gg/data/aion/saison-2-code.json"];
/// 2.1.53: loyd.gg's fixed data for the app (AION-SEASON2-APP-FORMAT.md): thresholds, the start list with ids.
pub const URL_APP: [&str; 1] = ["https://loyd.gg/data/aion/app-season2.json"];
const FILE_APP: &str = "aion-app-season2.json";
/// The pages behind „Mehr auf loyd.gg“.
pub const PAGE_BEREIT: &str = "https://loyd.gg/saison-2/bereit";
pub const PAGE_KK: &str = "https://loyd.gg/saison-2/kampfkraft";
pub const PAGE_ARCANA: &str = "https://loyd.gg/saison-2/arcana";

const FILE_S2: &str = "aion-saison-2.json";
const FILE_CODE: &str = "aion-saison-2-code.json";
const FILE_MINE: &str = "aion-saison-2-mine.json";

/// The Submerged Life Temple's thresholds the app carries (loyd.gg `js/s2check.js`, NC's preview of
/// 11.12.2026): (stage, combat power, later). Used only while loyd.gg's table cannot be read.
pub const GRENZEN: [(u32, i64, bool); 3] = [(1, 180_000, false), (2, 210_000, false), (3, 240_000, true)];

/// The A2Tools class (`JobClass`, as `{:?}`) → loyd.gg's class id (its Arcana sections) and the name in
/// DE/EN/FR. 2.1.53: all nine, „Elementalist“ is the Beschwörer (spiritmaster), „Fighter“ the
/// Faustkämpfer (brawler).
pub const CLASSES: [(&str, &str, [&str; 3]); 9] = [
    ("Gladiator", "gladiator", ["Gladiator", "Gladiator", "Gladiateur"]),
    ("Templar", "templar", ["Templer", "Templar", "Templier"]),
    ("Ranger", "ranger", ["Waldläufer", "Ranger", "Rôdeur"]),
    ("Assassin", "assassin", ["Assassine", "Assassin", "Assassin"]),
    ("Sorcerer", "sorcerer", ["Magier", "Sorcerer", "Sorcier"]),
    ("Cleric", "cleric", ["Kleriker", "Cleric", "Clerc"]),
    ("Elementalist", "spiritmaster", ["Beschwörer", "Spiritmaster", "Spiritualiste"]),
    ("Chanter", "chanter", ["Kantor", "Chanter", "Aède"]),
    ("Fighter", "brawler", ["Faustkämpfer", "Brawler", "Pugiliste"]),
];

/// loyd.gg's class id and its name in `lang` for an A2Tools class.
pub fn class_of(job: &str, lang: &str) -> Option<(&'static str, &'static str)> {
    let (_, id, n) = CLASSES.iter().find(|(j, _, _)| j.eq_ignore_ascii_case(job.trim()))?;
    Some((id, match lang { "en" => n[1], "fr" => n[2], _ => n[0] }))
}

/// You as the game said last (the A2Tools core), kept by the loyd thread each second.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Me {
    pub name: Option<String>,
    pub class: Option<String>,
    pub combat_power: Option<i64>,
}

static ME: Mutex<Option<Me>> = Mutex::new(None);

/// From the loyd thread: what `local_profile` says now. A value never read stays None (never 0).
pub fn note_me(name: Option<String>, class: Option<String>, combat_power: Option<i64>) {
    let me = Me { name: name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()), class, combat_power: combat_power.filter(|c| *c > 0) };
    *ME.lock() = Some(me);
}

pub fn me() -> Me {
    ME.lock().clone().unwrap_or_default()
}

/// What the player set here: ticks and a combat power entered by hand, per character.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Mine {
    pub ticks: BTreeMap<String, BTreeSet<String>>,
    pub cp: BTreeMap<String, i64>,
}

fn dir() -> Option<PathBuf> {
    DIR.lock().clone()
}

static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

fn read(dir: &Path, f: &str) -> Value {
    std::fs::read_to_string(dir.join(f)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

fn mine(dir: &Path) -> Mine {
    std::fs::read_to_string(dir.join(FILE_MINE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_mine(dir: &Path, m: &Mine) {
    if let Ok(t) = serde_json::to_string_pretty(m) {
        let _ = crate::atomic_file::write(&dir.join(FILE_MINE), t.as_bytes());
    }
}

/// Started with the app: loyd.gg's files now and every 3 hours (kept when they cannot be read).
pub fn start(dir: PathBuf) {
    *DIR.lock() = Some(dir.clone());
    std::thread::Builder::new()
        .name("loyd-aion-s2".into())
        .spawn(move || loop {
            for (urls, file, format) in [(&URL_S2[..], FILE_S2, "seiten"), (&URL_CODE[..], FILE_CODE, "code"), (&URL_APP[..], FILE_APP, "kampfkraft")] {
                let ok = |t: &str| serde_json::from_str::<Value>(t).ok().is_some_and(|v| v.get(format).is_some());
                match crate::loyd::poe2::route::fetch_first(urls, ok) {
                    Ok(text) => {
                        let _ = crate::atomic_file::write(&dir.join(file), text.as_bytes());
                    }
                    Err(e) => crate::loyd::diag::line(&format!("aion s2: {file} not read ({e})")),
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(3 * 3600));
        })
        .ok();
}

/// „180K“, „210.000“ → 180000.
fn parse_cp(s: &str) -> Option<i64> {
    let t = s.trim().to_lowercase().replace(['.', ' ', '\u{a0}'], "");
    if let Some(k) = t.strip_suffix('k') {
        return k.replace(',', ".").parse::<f64>().ok().map(|v| (v * 1000.0).round() as i64);
    }
    t.parse::<i64>().ok()
}

/// 2.1.53: loyd.gg's app data (`app-season2.json` `kampfkraft`): (combat power, its label, later, checked).
pub fn app_thresholds(app: &Value, lang: &str) -> Vec<(i64, String, bool, bool)> {
    app["kampfkraft"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|k| {
            let cp = k["cp"].as_i64().filter(|c| (50_000..2_000_000).contains(c))?;
            let label = text(&k["inhalt"], lang);
            let l = label.to_lowercase();
            Some((cp, label, l.contains("später") || l.contains("later") || l.contains("plus tard"), k["stand"] == "geprueft"))
        })
        .collect()
}

/// The temple's thresholds: loyd.gg's table (`saison-2-tempel`, section `kampfkraft`), else the app's.
/// (stage, combat power, later, from loyd.gg).
pub fn thresholds(s2: &Value) -> (Vec<(u32, i64, bool)>, bool) {
    let rows = s2["seiten"]["saison-2-tempel"]["abschnitte"].as_array().into_iter().flatten().find(|a| a["id"] == "kampfkraft").and_then(|a| a["tabelle"]["zeilen"].as_array()).cloned().unwrap_or_default();
    let live: Vec<(u32, i64, bool)> = rows
        .iter()
        .filter_map(|r| {
            let stage = r[0].as_str()?.split_whitespace().last()?.parse::<u32>().ok()?;
            let cp = parse_cp(r[1].as_str()?)?;
            let start = r[2].as_str().unwrap_or("").to_lowercase();
            Some((stage, cp, start.contains("später") || start.contains("later") || start.contains("plus tard")))
        })
        .filter(|(_, cp, _)| (50_000..2_000_000).contains(cp))
        .collect();
    if live.is_empty() { (GRENZEN.to_vec(), false) } else { (live, true) }
}

fn texts(v: &Value, lang: &str) -> Vec<String> {
    v.get(lang).or_else(|| v.get("de")).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}

fn text(v: &Value, lang: &str) -> String {
    v.get(lang).or_else(|| v.get("de")).and_then(Value::as_str).unwrap_or("").to_string()
}

/// 2.1.53: the start list from loyd.gg's app data (`bereit`, fixed ids): what expires (until its `bis`) and the
/// season-end checklist – not loyd.gg's own page explanations („vorbereitung“).
pub fn app_checklist(app: &Value, lang: &str, now: i64) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for art in ["verfall", "checkliste"] {
        for p in app["bereit"].as_array().into_iter().flatten().filter(|p| p["art"] == art) {
            let gone = p["bis"].as_str().and_then(|b| chrono::DateTime::parse_from_rfc3339(b).ok()).is_some_and(|b| now >= b.timestamp_millis());
            if let (Some(id), false) = (p["id"].as_str(), gone) {
                out.push((id.to_string(), text(&p["text"], lang)));
            }
        }
    }
    out
}

/// The start list: loyd.gg's „bereit“ points (what expires, the gift code), else „Vor dem 16.12.“.
pub fn checklist(s2: &Value, code: &Value, lang: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(c) = code["code"].as_str().filter(|c| !c.is_empty()) {
        let t = match lang { "en" => format!("🎁 Redeem the gift code {c}"), "fr" => format!("🎁 Utiliser le code cadeau {c}"), _ => format!("🎁 Geschenk-Code {c} einlösen") };
        out.push((format!("code-{c}"), t));
    }
    let bereit: Vec<(String, String)> = s2["seiten"]["saison-2-bereit"]["abschnitte"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["id"] == "verfall")
        .flat_map(|a| texts(&a["punkte"], lang).into_iter().enumerate().map(move |(i, t)| (format!("{}-{i}", a["id"].as_str().unwrap_or("p")), t)))
        .collect();
    if bereit.is_empty() {
        out.extend(texts(&code["vor"]["punkte"], lang).into_iter().enumerate().map(|(i, t)| (format!("vor-{i}"), t)));
    } else {
        out.extend(bereit);
    }
    out
}

/// The Arcana section for a class (loyd.gg's `saison-2-arcana`): its title, text, points, table; and the
/// „später“ section (what comes after the start).
pub fn arcana(s2: &Value, class_id: &str, lang: &str) -> Value {
    let list = s2["seiten"]["saison-2-arcana"]["abschnitte"].as_array().cloned().unwrap_or_default();
    let sec = list.iter().find(|a| a["id"] == class_id);
    let later = list.iter().find(|a| a["id"] == "spaeter");
    let sets: Vec<Value> = list
        .iter()
        .find(|a| a["id"] == "sets")
        .and_then(|a| a["tabelle"]["zeilen"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|r| Some(json!({ "set": r[0].as_str()?, "stand": r.get(3).and_then(Value::as_str).unwrap_or("") })))
        .collect();
    // At the start: the sets the class's table uses or official ones; the others later (Punishment …).
    let table = sec.map(|a| a["tabelle"]["zeilen"].to_string()).unwrap_or_default();
    let sets: Vec<Value> = sets
        .into_iter()
        .map(|mut s| {
            let name = s["set"].as_str().unwrap_or("").to_string();
            s["start"] = json!(table.contains(&name) || s["stand"].as_str().is_some_and(|t| t.starts_with("offiziell") || t.starts_with("official") || t.starts_with("officiel")));
            s
        })
        .collect();
    match sec {
        Some(a) => json!({
            "title": text(&a["titel"], lang),
            "text": text(&a["text"], lang),
            "points": texts(&a["punkte"], lang),
            "head": a["tabelle"]["kopf"],
            "rows": a["tabelle"]["zeilen"],
            "later": later.map(|l| texts(&l["punkte"], lang)).unwrap_or_default(),
            "sets": sets,
        }),
        None => Value::Null,
    }
}

/// The window's state.
pub fn state_json(lang: &str, now: i64) -> Value {
    let Some(dir) = dir() else { return json!({ "lang": lang }) };
    let (s2, code) = (read(&dir, FILE_S2), read(&dir, FILE_CODE));
    let mut v = state_with(&s2, &code, &mine(&dir), &me(), lang, now);
    with_app(&mut v, &read(&dir, FILE_APP), &code, &mine(&dir), &me(), lang, now);
    v
}

/// 2.1.53: loyd.gg's app data first, when it is there: its thresholds (with names and „vorläufig“/„geprüft“) and its
/// start list (fixed ids, what expires hidden after its time).
pub fn with_app(v: &mut Value, app: &Value, code: &Value, m: &Mine, me: &Me, lang: &str, now: i64) {
    let lim = app_thresholds(app, lang);
    if !lim.is_empty() {
        let cp = v["cp"].as_i64();
        v["limits"] = json!(lim
            .iter()
            .enumerate()
            .map(|(i, (need, label, later, checked))| json!({ "stage": i + 1, "label": label, "cp": need, "later": later, "checked": checked, "ok": cp.is_some_and(|c| c >= *need), "missing": cp.map(|c| (need - c).max(0)) }))
            .collect::<Vec<_>>());
        v["limitsLive"] = json!(true);
        v["limitsChecked"] = json!(lim.iter().all(|l| l.3));
    }
    let list = app_checklist(app, lang, now);
    if !list.is_empty() {
        let who = me.name.clone().unwrap_or_default();
        let ticks = m.ticks.get(&who).cloned().unwrap_or_default();
        let info = |t: &str| ["Bleibt:", "What stays:", "Ce qui reste"].iter().any(|p| t.starts_with(p));
        let mut all: Vec<(String, String)> = Vec::new();
        // The gift code first, unless loyd.gg's list has it.
        if let Some(c) = code["code"].as_str().filter(|c| !list.iter().any(|(_, t)| t.contains(*c))) {
            all.extend(checklist(&json!({}), &json!({ "code": c }), lang).into_iter().take(1));
        }
        all.extend(list);
        v["list"] = json!(all.into_iter().map(|(id, t)| json!({ "id": id, "info": info(&t), "done": ticks.contains(&id), "text": t })).collect::<Vec<_>>());
    }
}

pub fn state_with(s2: &Value, code: &Value, m: &Mine, me: &Me, lang: &str, now: i64) -> Value {
    let who = me.name.clone().unwrap_or_default();
    let class = me.class.as_deref().and_then(|c| class_of(c, lang));
    let manual = m.cp.get(&who).copied();
    let cp = me.combat_power.or(manual);
    let (limits, live) = thresholds(s2);
    let ticks = m.ticks.get(&who).cloned().unwrap_or_default();
    // „Bleibt: …“ (what stays) is a note, nothing to tick.
    let info = |t: &str| ["Bleibt:", "What stays:", "Ce qui reste"].iter().any(|p| t.starts_with(p));
    let list: Vec<Value> = checklist(s2, code, lang).into_iter().map(|(id, t)| json!({ "id": id, "info": info(&t), "done": ticks.contains(&id), "text": t })).collect();
    json!({
        "lang": lang,
        "live": now >= START_MS,
        "startIn": (START_MS - now).max(0),
        "name": me.name,
        "class": class.map(|(id, n)| json!({ "id": id, "name": n })),
        "cp": cp,
        "cpFrom": if me.combat_power.is_some() { "game" } else if manual.is_some() { "hand" } else { "none" },
        "limits": limits.iter().map(|(stage, need, later)| json!({ "stage": stage, "cp": need, "later": later, "ok": cp.is_some_and(|c| c >= *need), "missing": cp.map(|c| (need - c).max(0)) })).collect::<Vec<_>>(),
        "limitsLive": live,
        "list": list,
        "arcana": class.map(|(id, _)| arcana(s2, id, lang)).unwrap_or(Value::Null),
        "hasData": s2.get("seiten").is_some(),
        "pages": { "bereit": PAGE_BEREIT, "kk": PAGE_KK, "arcana": PAGE_ARCANA },
    })
}

/// A press in the window: "tick" (a point of the list, on/off), "cp" (combat power by hand; empty clears).
pub fn act(op: &str, arg: &str) {
    let Some(dir) = dir() else { return };
    let who = me().name.unwrap_or_default();
    let mut m = mine(&dir);
    match op {
        "tick" if !arg.is_empty() => {
            let t = m.ticks.entry(who).or_default();
            if !t.remove(arg) {
                t.insert(arg.to_string());
            }
        }
        "cp" => match parse_cp(arg).filter(|c| (1_000..10_000_000).contains(c)) {
            Some(c) => {
                m.cp.insert(who, c);
            }
            None => {
                m.cp.remove(&who);
            }
        },
        _ => return,
    }
    save_mine(&dir, &m);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> (Value, Value) {
        let s2 = json!({ "seiten": {
            "saison-2-bereit": { "abschnitte": [{ "id": "verfall", "punkte": { "de": ["Schwurmünzen ausgeben", "Pass-Belohnungen abholen"] } }, { "id": "wie", "punkte": { "de": ["x"] } }] },
            "saison-2-tempel": { "abschnitte": [{ "id": "kampfkraft", "tabelle": { "kopf": ["Stufe", "Kampfkraft", "Start", "Beute"], "zeilen": [["Stufe 1", "180K", "16.12.", "Arcana"], ["Stufe 2", "210K", "16.12.", "Arcana"], ["Stufe 3", "240K", "später (Termin offen)", "Arcana"], ["Stufe 4", "Daten folgen", "später", "?"]] } }] },
            "saison-2-arcana": { "abschnitte": [
                { "id": "sets", "tabelle": { "zeilen": [["Purity", "a", "b", "Korea – global vorläufig"], ["Lebenskraft des Urlichts", "a", "b", "offiziell (global)"]] } },
                { "id": "spiritmaster", "titel": { "de": "Beschwörer: Arcana für PvE und PvP" }, "punkte": { "de": ["Priorität 1: Scales"] }, "tabelle": { "kopf": ["Platz", "PvE", "PvP"], "zeilen": [["Heiliger Gral", "Lebenskraft · Zeit", "Frenzy · Zeit"]] } },
                { "id": "spaeter", "punkte": { "de": ["Punishment kommt später"] } } ] } } });
        let code = json!({ "code": "SEASON2CELEBRATION", "vor": { "punkte": { "de": ["Vorher ausgeben"] } } });
        (s2, code)
    }

    /// All nine classes of the A2Tools core have loyd.gg's id and a name in DE/EN/FR – the Elementalist is
    /// the Beschwörer (spiritmaster), the Fighter the Faustkämpfer (brawler).
    #[test]
    fn every_class_maps_to_loyd_gg() {
        use crate::entity::job_class::JobClass::*;
        for j in [Gladiator, Templar, Ranger, Assassin, Sorcerer, Cleric, Elementalist, Chanter, Fighter] {
            let k = format!("{j:?}");
            for lang in ["de", "en", "fr"] {
                assert!(class_of(&k, lang).is_some_and(|(id, n)| !id.is_empty() && !n.is_empty()), "{k} {lang}");
            }
        }
        assert_eq!(class_of("Elementalist", "de"), Some(("spiritmaster", "Beschwörer")));
        assert_eq!(class_of("Fighter", "de"), Some(("brawler", "Faustkämpfer")));
        assert!(class_of("Unbekannt", "de").is_none());
        // Every id has its Arcana section on loyd.gg (the real file when it is there, read only).
        if let Ok(t) = std::env::var("LOYD_AION_S2") {
            let v: Value = serde_json::from_str(&std::fs::read_to_string(t).unwrap()).unwrap();
            for (_, id, _) in CLASSES {
                assert!(!arcana(&v, id, "de").is_null(), "{id}");
            }
        }
    }

    #[test]
    fn the_temple_check_from_loyd_gg_else_the_apps_own() {
        let (s2, code) = data();
        let me = Me { name: Some("Loyd".into()), class: Some("Elementalist".into()), combat_power: Some(195_000) };
        let v = state_with(&s2, &code, &Mine::default(), &me, "de", START_MS - 3_600_000);
        assert_eq!(v["live"], false);
        assert_eq!(v["limitsLive"], true);
        let l = v["limits"].as_array().unwrap();
        assert_eq!(l.len(), 3, "„Daten folgen“ is no threshold");
        assert_eq!((l[0]["ok"].as_bool(), l[1]["ok"].as_bool(), l[1]["missing"].as_i64(), l[2]["later"].as_bool()), (Some(true), Some(false), Some(15_000), Some(true)));
        assert_eq!(v["class"]["id"], "spiritmaster");
        assert_eq!(v["arcana"]["rows"][0][0], "Heiliger Gral");
        assert_eq!(v["arcana"]["later"][0], "Punishment kommt später");
        let sets = v["arcana"]["sets"].as_array().unwrap();
        assert_eq!((sets[0]["set"].as_str(), sets[0]["start"].as_bool()), (Some("Purity"), Some(false)), "not in the class's table, not official: later");
        assert_eq!(sets[1]["start"], true, "official");
        // No table on loyd.gg: the app's own (vorläufig).
        let v = state_with(&json!({}), &code, &Mine::default(), &me, "de", START_MS);
        assert_eq!((v["live"].as_bool(), v["limitsLive"].as_bool(), v["limits"][0]["cp"].as_i64()), (Some(true), Some(false), Some(180_000)));
        assert!(v["arcana"].is_null() || v["arcana"]["rows"].is_null());
        assert_eq!(parse_cp("180K"), Some(180_000));
        assert_eq!(parse_cp("210.000"), Some(210_000));
        assert_eq!(parse_cp("Daten folgen"), None);
    }

    /// After the patch the packets may change: no combat power read – never 0, never a panic; the one
    /// entered by hand counts.
    #[test]
    fn combat_power_unknown_or_by_hand() {
        let (s2, code) = data();
        let me = Me { name: Some("Loyd".into()), class: None, combat_power: None };
        let v = state_with(&s2, &code, &Mine::default(), &me, "de", START_MS);
        assert!(v["cp"].is_null() && v["cpFrom"] == "none" && v["limits"][0]["ok"] == false && v["limits"][0]["missing"].is_null());
        let mut m = Mine::default();
        m.cp.insert("Loyd".into(), 215_000);
        let v = state_with(&s2, &code, &m, &me, "de", START_MS);
        assert_eq!((v["cp"].as_i64(), v["cpFrom"].as_str(), v["limits"][1]["ok"].as_bool()), (Some(215_000), Some("hand"), Some(true)));
        // The game's own value wins.
        let me = Me { combat_power: Some(190_000), ..me };
        assert_eq!(state_with(&s2, &code, &m, &me, "de", START_MS)["cpFrom"], "game");
        note_me(Some(" Loyd ".into()), None, Some(0));
        assert_eq!(super::me().combat_power, None, "0 is no value");
        assert_eq!(super::me().name.as_deref(), Some("Loyd"));
    }

    /// 2.1.53: loyd.gg's app data (app-season2.json, the real file when given) comes first.
    #[test]
    fn loyd_gg_app_data_first() {
        let (s2, code) = data();
        let app = json!({ "kampfkraft": [{ "id": "t1", "cp": 180000, "inhalt": { "de": "Submerged Life Temple Stufe 1" }, "stand": "vorlaeufig" }, { "id": "t3", "cp": 240000, "inhalt": { "de": "Submerged Life Temple Stufe 3 (kommt später)" }, "stand": "geprueft" }],
            "bereit": [{ "id": "verfall-1", "art": "verfall", "text": { "de": "Münzen ausgeben" }, "bis": "2026-12-16T07:00:00.000Z" }, { "id": "wie-1", "art": "vorbereitung", "text": { "de": "So funktioniert der Check" } }, { "id": "ende-code-s2", "art": "checkliste", "text": { "de": "Code SEASON2CELEBRATION einlösen" } }] });
        let me = Me { name: Some("Loyd".into()), class: Some("Elementalist".into()), combat_power: Some(200_000) };
        let mut v = state_with(&s2, &code, &Mine::default(), &me, "de", START_MS - 1);
        with_app(&mut v, &app, &code, &Mine::default(), &me, "de", START_MS - 1);
        assert_eq!((v["limits"][0]["label"].as_str(), v["limits"][0]["ok"].as_bool(), v["limits"][1]["later"].as_bool(), v["limits"][1]["checked"].as_bool()), (Some("Submerged Life Temple Stufe 1"), Some(true), Some(true), Some(true)));
        let ids: Vec<&str> = v["list"].as_array().unwrap().iter().filter_map(|p| p["id"].as_str()).collect();
        assert_eq!(ids, ["verfall-1", "ende-code-s2"], "no page explanation, the code not twice");
        // After the start: what expired is gone.
        let mut v = state_with(&s2, &code, &Mine::default(), &me, "de", START_MS);
        with_app(&mut v, &app, &code, &Mine::default(), &me, "de", START_MS);
        assert_eq!(v["list"][0]["id"], "ende-code-s2");
        // The real file (read only), when given: every class of the app maps as loyd.gg says.
        if let Ok(t) = std::env::var("LOYD_AION_APP") {
            let real: Value = serde_json::from_str(&std::fs::read_to_string(t).unwrap()).unwrap();
            for k in real["klassen"].as_array().unwrap() {
                let app_id = k["app"].as_str().unwrap();
                let (_, id, _) = CLASSES.iter().find(|(j, _, _)| j.eq_ignore_ascii_case(app_id)).unwrap_or_else(|| panic!("{app_id}"));
                assert_eq!(*id, k["loyd"].as_str().unwrap());
            }
            assert!(!app_thresholds(&real, "de").is_empty() && !app_checklist(&real, "de", 0).is_empty());
        }
    }

    #[test]
    fn the_start_list_per_character() {
        let (s2, code) = data();
        let me = Me { name: Some("Loyd".into()), ..Default::default() };
        let mut m = Mine::default();
        m.ticks.entry("Loyd".into()).or_default().insert("verfall-0".into());
        let v = state_with(&s2, &code, &m, &me, "de", 0);
        let list = v["list"].as_array().unwrap();
        assert_eq!(list[0]["text"], "🎁 Geschenk-Code SEASON2CELEBRATION einlösen");
        assert_eq!((list[1]["id"].as_str(), list[1]["done"].as_bool()), (Some("verfall-0"), Some(true)));
        assert_eq!(list.len(), 3, "the gift code and „verfall“ – not „wie“");
        assert_eq!(list[1]["info"], false);
        let mut s3 = s2.clone();
        s3["seiten"]["saison-2-bereit"]["abschnitte"][0]["punkte"]["de"].as_array_mut().unwrap().push(json!("Bleibt: Charaktere, Ausrüstung"));
        assert_eq!(state_with(&s3, &code, &m, &me, "de", 0)["list"][3]["info"], true, "a note, nothing to tick");
        // Another character: its own ticks.
        let other = Me { name: Some("Zweit".into()), ..Default::default() };
        assert_eq!(state_with(&s2, &code, &m, &other, "de", 0)["list"][1]["done"], false);
        // Without „bereit“: loyd.gg's „Vor dem 16.12.“.
        let v = state_with(&json!({}), &code, &m, &me, "de", 0);
        assert_eq!(v["list"][1]["id"], "vor-0");
    }
}
