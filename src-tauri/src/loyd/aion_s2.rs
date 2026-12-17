//! 2.1.53: Aion 2 Season 2 (start 16.12.2026, 08:00 MEZ) in the overlay – one window (panel mode
//! `aion-s2`): the start list to tick (per character), the combat power check for the Submerged Life
//! Temple, the Arcana for your own class (PvE/PvP).
//!
//! - Data from loyd.gg (`/data/aion/saison-2.json`, `/data/aion/saison-2-code.json`), kept in the app's
//!   folder; live data always before what the app carries (2.1.54: a copy of loyd.gg's
//!   `app-season2.json` in `src/data/aion/`, no thresholds or Arcana sets in the code).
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

/// 2.1.54: no thresholds in the code. While loyd.gg cannot be read, the app takes its copy of loyd.gg's
/// `app-season2.json` (only `klassen` and `kampfkraft`; Arcana and the start list come live only).
const BUILT_IN_APP: &str = include_str!("../../../src/data/aion/app-season2.json");

fn built_in_app() -> Value {
    serde_json::from_str(BUILT_IN_APP).unwrap_or(Value::Null)
}

/// The season's start: loyd.gg's `start` (app-season2.json), else 16.12.2026 07:00 UTC.
pub fn start_ms(app: &Value) -> i64 {
    app["start"].as_str().and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()).map(|d| d.timestamp_millis()).unwrap_or(START_MS)
}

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

/// The temple's thresholds from loyd.gg's page table (`saison-2-tempel`, section `kampfkraft`); empty when
/// it is not there (then the app data, live or the app's copy, decides). (stage, combat power, later).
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
    let ok = !live.is_empty();
    (live, ok)
}

/// 2.1.54: a set's name from loyd.gg: `arcana.sets` of the app data (`{id, name}`), else the page's set table
/// (`saison-2-arcana` → `sets`, the English row gives the id: „Primal Vigor“ → `primal-vigor`), else the id
/// itself. No set name lives in the code.
pub fn set_name(app: &Value, s2: &Value, id: &str, lang: &str) -> String {
    if let Some(s) = app["arcana"]["sets"].as_array().into_iter().flatten().find(|s| s["id"] == id) {
        let n = text(&s["name"], lang);
        if !n.is_empty() {
            return n;
        }
    }
    let slug = |n: &str| n.trim().to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-");
    let sets = s2["seiten"]["saison-2-arcana"]["abschnitte"].as_array().into_iter().flatten().find(|a| a["id"] == "sets").map(|a| &a["tabelle"]);
    if let Some(t) = sets {
        let en = t["en"]["zeilen"].as_array().cloned().unwrap_or_default();
        if let Some(i) = en.iter().position(|r| r[0].as_str().is_some_and(|n| slug(n) == id)) {
            let rows = match lang { "en" => &t["en"]["zeilen"], "fr" => &t["fr"]["zeilen"], _ => &t["zeilen"] };
            if let Some(n) = rows[i][0].as_str().or_else(|| en[i][0].as_str()) {
                return n.to_string();
            }
        }
    }
    id.split('-').map(|w| { let mut c = w.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }).collect::<Vec<_>>().join(" ")
}

/// 2.1.54: the Arcana for a class from loyd.gg's app data (`arcana.klassen.<id>`): per mode (PvE, PvP) the goal
/// („4 … + 2 …“) and per place the set, the main stats and the skills; which sets the class uses now, which
/// come later (the page's set table, or `arcana.sets[].spaeter`). Null when loyd.gg has none for the class.
pub fn arcana_app(app: &Value, s2: &Value, class_id: &str, lang: &str) -> Value {
    let k = &app["arcana"]["klassen"][class_id];
    if !k.is_object() {
        return Value::Null;
    }
    let slot = |id: &str| app["arcana"]["plaetze"].as_array().into_iter().flatten().find(|p| p["id"] == id).map(|p| text(&p["name"], lang)).filter(|n| !n.is_empty()).unwrap_or_else(|| id.to_string());
    let stat = |id: &str| app["arcana"]["werte"][id].get(lang).or_else(|| app["arcana"]["werte"][id].get("de")).and_then(Value::as_str).map(str::to_string);
    let mut used: Vec<String> = Vec::new();
    let modes: Vec<Value> = ["pve", "pvp"]
        .iter()
        .filter_map(|m| {
            let rows: Vec<Value> = k[*m]
                .as_array()?
                .iter()
                .filter_map(|p| {
                    let set = p["set"].as_str()?;
                    if !used.iter().any(|u| u == set) {
                        used.push(set.to_string());
                    }
                    let skills: Vec<String> = p["skills"].as_array().into_iter().flatten().map(|s| text(&s["name"], lang)).filter(|n| !n.is_empty()).collect();
                    Some(json!({ "slot": slot(p["slot"].as_str().unwrap_or("")), "set": set_name(app, s2, set, lang),
                        "stats": p["werte"].as_array().into_iter().flatten().filter_map(Value::as_str).filter_map(stat).collect::<Vec<_>>(), "skills": skills }))
                })
                .collect();
            (!rows.is_empty()).then(|| json!({ "mode": m, "goal": text(&k["ziel"][*m], lang), "rows": rows }))
        })
        .collect();
    // All sets loyd.gg names: used by the class = now; the others later (or as `spaeter` says).
    let mut all: Vec<(String, bool)> = app["arcana"]["sets"].as_array().into_iter().flatten().filter_map(|s| Some((s["id"].as_str()?.to_string(), s["spaeter"].as_bool() == Some(true)))).collect();
    if all.is_empty() {
        let slug = |n: &str| n.trim().to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-");
        all = s2["seiten"]["saison-2-arcana"]["abschnitte"].as_array().into_iter().flatten().find(|a| a["id"] == "sets").and_then(|a| a["tabelle"]["en"]["zeilen"].as_array()).into_iter().flatten().filter_map(|r| Some((slug(r[0].as_str()?), false))).collect();
    }
    let sets: Vec<Value> = used
        .iter()
        .map(|id| json!({ "set": set_name(app, s2, id, lang), "start": true }))
        .chain(all.iter().filter(|(id, _)| !used.contains(id)).map(|(id, _)| json!({ "set": set_name(app, s2, id, lang), "start": false })))
        .collect();
    json!({ "modes": modes, "sets": sets, "later": s2["seiten"]["saison-2-arcana"]["abschnitte"].as_array().into_iter().flatten().find(|a| a["id"] == "spaeter").map(|l| texts(&l["punkte"], lang)).unwrap_or_default(),
        "checked": app["arcana"]["stand"] == "geprueft" })
}

/// 2.1.54: the class name as loyd.gg writes it (`klassen[].name`), else the app's.
fn class_name(app: &Value, class_id: &str, lang: &str, own: &'static str) -> String {
    app["klassen"].as_array().into_iter().flatten().find(|k| k["loyd"] == class_id).map(|k| text(&k["name"], lang)).filter(|n| !n.is_empty()).unwrap_or_else(|| own.to_string())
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
    state_from(&s2, &code, &read(&dir, FILE_APP), &mine(&dir), &me(), lang, now)
}

/// 2.1.54: the whole state from loyd.gg's three files. Thresholds: the live app data, else the page table, else the
/// app's copy of loyd.gg's app data (never numbers in the code). Arcana: the live app data's structure, else the page.
pub fn state_from(s2: &Value, code: &Value, app: &Value, m: &Mine, me: &Me, lang: &str, now: i64) -> Value {
    let live_app = !app_thresholds(app, lang).is_empty();
    let built_in = built_in_app();
    let start = start_ms(if app.get("start").is_some() { app } else { &built_in });
    let mut v = state_with(s2, code, m, me, lang, now);
    v["live"] = json!(now >= start);
    v["startIn"] = json!((start - now).max(0));
    with_app(&mut v, app, code, m, me, lang, now, live_app);
    if !live_app && v["limitsLive"] != true {
        with_app(&mut v, &built_in, code, m, me, lang, now, false);
    }
    let src = if app.get("klassen").is_some() { app } else { &built_in };
    if let Some((id, own)) = me.class.as_deref().and_then(|c| class_of(c, lang)) {
        v["class"] = json!({ "id": id, "name": class_name(src, id, lang, own) });
        let a = arcana_app(app, s2, id, lang);
        if !a.is_null() {
            v["arcana"] = a;
            v["hasData"] = json!(true);
        }
    }
    v["next"] = next_goal(&v);
    v
}

/// 2.1.54: the first threshold you have not reached yet (not „later“): „Für … fehlen dir noch …“.
pub fn next_goal(v: &Value) -> Value {
    v["limits"].as_array().into_iter().flatten().find(|l| l["ok"] == false && l["later"] != true && l["missing"].as_i64().is_some_and(|x| x > 0)).cloned().unwrap_or(Value::Null)
}

/// 2.1.53: loyd.gg's app data first, when it is there: its thresholds (with names and „vorläufig“/„geprüft“) and its
/// start list (fixed ids, what expires hidden after its time). 2.1.54: `live` false = the app's copy (or a file
/// without thresholds) – the window then says „eingebaute Werte“.
#[allow(clippy::too_many_arguments)]
pub fn with_app(v: &mut Value, app: &Value, code: &Value, m: &Mine, me: &Me, lang: &str, now: i64, live: bool) {
    let lim = app_thresholds(app, lang);
    if !lim.is_empty() {
        let cp = v["cp"].as_i64();
        v["limits"] = json!(lim
            .iter()
            .enumerate()
            .map(|(i, (need, label, later, checked))| json!({ "stage": i + 1, "label": label, "cp": need, "later": later, "checked": checked, "ok": cp.is_some_and(|c| c >= *need), "missing": cp.map(|c| (need - c).max(0)) }))
            .collect::<Vec<_>>());
        v["limitsLive"] = json!(live);
        v["limitsChecked"] = json!(live && lim.iter().all(|l| l.3));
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
        // No table on loyd.gg: the app's copy of loyd.gg's app data (vorläufig) – no number from the code.
        let v = state_from(&json!({}), &code, &Value::Null, &Mine::default(), &me, "de", START_MS);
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
        with_app(&mut v, &app, &code, &Mine::default(), &me, "de", START_MS - 1, true);
        assert_eq!((v["limits"][0]["label"].as_str(), v["limits"][0]["ok"].as_bool(), v["limits"][1]["later"].as_bool(), v["limits"][1]["checked"].as_bool()), (Some("Submerged Life Temple Stufe 1"), Some(true), Some(true), Some(true)));
        let ids: Vec<&str> = v["list"].as_array().unwrap().iter().filter_map(|p| p["id"].as_str()).collect();
        assert_eq!(ids, ["verfall-1", "ende-code-s2"], "no page explanation, the code not twice");
        // After the start: what expired is gone.
        let mut v = state_with(&s2, &code, &Mine::default(), &me, "de", START_MS);
        with_app(&mut v, &app, &code, &Mine::default(), &me, "de", START_MS, true);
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

    /// 2.1.54 (B1): Arcana only from loyd.gg's data. The new sets (Bestrafende Ouvertüre, Geschützte Seele,
    /// Unbeugsame Hingabe) appear by their names in DE/EN/FR; a set loyd.gg no longer names does not appear; the
    /// Gladiator buff „Raserei“ in a skill name stays as the game names it.
    #[test]
    fn arcana_only_from_loyd_gg_data() {
        let app = json!({ "start": "2026-12-16T07:00:00.000Z",
            "klassen": [{ "loyd": "brawler", "app": "fighter", "name": { "de": "Faustkämpfer", "en": "Brawler", "fr": "Pugiliste" } }],
            "arcana": { "stand": "vorlaeufig",
                "plaetze": [{ "id": "gral", "name": { "de": "Heiliger Gral", "en": "Chalice", "fr": "Calice" } }, { "id": "kompass", "name": { "de": "Kompass", "en": "Compass", "fr": "Boussole" } }],
                "werte": { "time": { "de": "Zeit", "en": "Time", "fr": "Temps" } },
                "sets": [
                    { "id": "punishing-overture", "name": { "de": "Bestrafende Ouvertüre", "en": "Punishing Overture", "fr": "Ouverture punitive" } },
                    { "id": "protected-soul", "name": { "de": "Geschützte Seele", "en": "Protected Soul", "fr": "Âme protégée" } },
                    { "id": "unyielding-devotion", "name": { "de": "Unbeugsame Hingabe", "en": "Unyielding Devotion", "fr": "Dévotion inflexible" }, "spaeter": true } ],
                "klassen": { "brawler": {
                    "ziel": { "pve": { "de": "4 Bestrafende Ouvertüre + 2 Geschützte Seele" }, "pvp": { "de": "4 Geschützte Seele" } },
                    "pve": [{ "slot": "gral", "set": "punishing-overture", "werte": ["time"], "skills": [{ "name": { "de": "Raserei", "en": "Frenzy" } }] },
                            { "slot": "kompass", "set": "protected-soul", "werte": ["death"], "skills": [] }],
                    "pvp": [{ "slot": "kompass", "set": "protected-soul", "werte": [], "skills": [] }] } } } });
        for (lang, ouv, soul, later, slot) in [("de", "Bestrafende Ouvertüre", "Geschützte Seele", "Unbeugsame Hingabe", "Heiliger Gral"), ("en", "Punishing Overture", "Protected Soul", "Unyielding Devotion", "Chalice"), ("fr", "Ouverture punitive", "Âme protégée", "Dévotion inflexible", "Calice")] {
            let a = arcana_app(&app, &json!({}), "brawler", lang);
            assert_eq!(a["modes"][0]["mode"], "pve");
            assert_eq!((a["modes"][0]["rows"][0]["set"].as_str(), a["modes"][0]["rows"][0]["slot"].as_str()), (Some(ouv), Some(slot)), "{lang}");
            assert_eq!(a["modes"][0]["rows"][1]["set"], soul);
            let sets: Vec<(&str, bool)> = a["sets"].as_array().unwrap().iter().map(|s| (s["set"].as_str().unwrap(), s["start"].as_bool().unwrap())).collect();
            assert_eq!(sets, [(ouv, true), (soul, true), (later, false)], "{lang}");
            let all = a.to_string();
            assert!(!all.contains("Purity") && !all.contains("Reinheit"), "no set from the code");
        }
        let a = arcana_app(&app, &json!({}), "brawler", "de");
        assert_eq!(a["modes"][0]["goal"], "4 Bestrafende Ouvertüre + 2 Geschützte Seele");
        assert_eq!(a["modes"][0]["rows"][0]["stats"][0], "Zeit");
        assert_eq!(a["modes"][0]["rows"][1]["stats"].as_array().unwrap().len(), 0, "a stat loyd.gg does not name is left out");
        assert_eq!(a["modes"][0]["rows"][0]["skills"][0], "Raserei", "the Gladiator/Brawler skill keeps its name");
        assert!(arcana_app(&app, &json!({}), "gladiator", "de").is_null(), "no data for the class: nothing invented");
        // Without `arcana.sets`: the page's set table names them (English row = id), else the id itself.
        let s2 = json!({ "seiten": { "saison-2-arcana": { "abschnitte": [{ "id": "sets", "tabelle": { "zeilen": [["Bestrafende Ouvertüre"]], "en": { "zeilen": [["Punishing Overture"]] }, "fr": { "zeilen": [["Ouverture punitive"]] } } }] } } });
        assert_eq!(set_name(&json!({}), &s2, "punishing-overture", "de"), "Bestrafende Ouvertüre");
        assert_eq!(set_name(&json!({}), &s2, "punishing-overture", "fr"), "Ouverture punitive");
        assert_eq!(set_name(&json!({}), &s2, "new-set", "de"), "New Set");
        // The Brawler (Faustkämpfer) as the ninth class, with loyd.gg's name and its Arcana.
        let me = Me { name: Some("Loyd".into()), class: Some("Fighter".into()), combat_power: Some(202_000) };
        let v = state_from(&s2, &json!({}), &app, &Mine::default(), &me, "de", START_MS + 1);
        assert_eq!((v["class"]["id"].as_str(), v["class"]["name"].as_str(), v["live"].as_bool()), (Some("brawler"), Some("Faustkämpfer"), Some(true)));
        assert_eq!(v["arcana"]["modes"][1]["mode"], "pvp");
    }

    /// 2.1.54 (B1): the combat power check names the content and how much is missing – „Für Wiege des Nichts
    /// (Schwer) fehlen dir noch 18.000“ – from loyd.gg's thresholds; the app's copy has loyd.gg's numbers (Normal
    /// 180.000, Schwer 220.000, temple 180.000), none in the code.
    #[test]
    fn combat_power_check_says_what_is_missing() {
        let app = json!({ "kampfkraft": [
            { "id": "cradle-normal", "cp": 180000, "inhalt": { "de": "Wiege des Nichts (Normal) · Lebenstempel Stufe 1" }, "stand": "geprueft" },
            { "id": "cradle-schwer", "cp": 220000, "inhalt": { "de": "Wiege des Nichts (Schwer)" }, "stand": "geprueft" },
            { "id": "tempel-3", "cp": 240000, "inhalt": { "de": "Lebenstempel Stufe 3 (kommt später)" }, "stand": "vorlaeufig" } ] });
        let me = Me { name: Some("Loyd".into()), class: None, combat_power: Some(202_000) };
        let v = state_from(&json!({}), &json!({}), &app, &Mine::default(), &me, "de", START_MS);
        assert_eq!((v["next"]["label"].as_str(), v["next"]["missing"].as_i64()), (Some("Wiege des Nichts (Schwer)"), Some(18_000)));
        assert_eq!((v["limits"][0]["ok"].as_bool(), v["limitsLive"].as_bool(), v["limitsChecked"].as_bool()), (Some(true), Some(true), Some(false)));
        // Strong enough for everything but what comes later: no next goal.
        let strong = Me { combat_power: Some(230_000), ..me.clone() };
        assert!(state_from(&json!({}), &json!({}), &app, &Mine::default(), &strong, "de", START_MS)["next"].is_null());
        // The app's copy of loyd.gg's file (src/data/aion/app-season2.json) has loyd.gg's numbers.
        let own: Vec<i64> = app_thresholds(&built_in_app(), "de").iter().map(|t| t.0).collect();
        assert!(own.contains(&180_000) && own.contains(&220_000), "{own:?}");
        assert_eq!(start_ms(&built_in_app()), START_MS);
        // No combat power known: no sentence, nothing guessed.
        let none = Me { combat_power: None, ..me };
        assert!(state_from(&json!({}), &json!({}), &app, &Mine::default(), &none, "de", START_MS)["next"].is_null());
    }
}
