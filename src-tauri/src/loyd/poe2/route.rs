//! The campaign route ("Was jetzt?"): per area the steps to do, their
//! rewards, where to go next and boss tips, from loyd.gg's `route.json`.
//!
//! - Loaded from loyd.gg at start (`download`, feature `loyd-net`), kept as
//!   `poe2-route.json` in the app's folder; the copy built into the app
//!   (`src/data/poe2/route.json`) when neither is there. Works offline.
//! - The field names come from `route-fields.json` (built in, or a copy in
//!   the app's folder), so a renamed format needs no code.
//! - Progress: per character, the steps ticked (`poe2-progress.json`).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const BUILT_IN_ROUTE: &str = include_str!("../../../../src/data/poe2/route.json");
pub const BUILT_IN_FIELDS: &str = include_str!("../../../../src/data/poe2/route-fields.json");
/// Where the route is fetched from, in order: loyd.gg, then the loyd.gg
/// project's preview (until the file is live on loyd.gg).
pub const ROUTE_URLS: [&str; 2] = [
    "https://loyd.gg/data/poe2/route.json",
    "https://poe2-hub.loyd-gg.pages.dev/data/poe2/route.json",
];

/// The names of the fields in `route.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fields {
    pub acts: String,
    pub act: String,
    pub areas: String,
    pub area_id: String,
    pub name: String,
    pub level: String,
    pub boss: String,
    pub steps: String,
    pub step_id: String,
    pub text: String,
    pub reward: String,
    pub reward_kind: String,
    pub permanent: String,
    pub reward_text: String,
    pub optional: String,
    pub next: String,
    pub boss_tips: String,
    pub version: String,
    /// The area's rewards list (each: id, kind, text, permanent).
    #[serde(default = "d_rewards")]
    pub area_rewards: String,
    #[serde(default = "d_id")]
    pub reward_id: String,
    /// A step's type, and the type that makes an area a boss area.
    #[serde(default = "d_type")]
    pub step_type: String,
    #[serde(default = "d_boss")]
    pub boss_step_type: String,
    /// Whether the area id is the game's (else a placeholder: by name).
    #[serde(default = "d_id_sure")]
    pub id_sure: String,
    /// A town (no steps to rush).
    #[serde(default = "d_town")]
    pub town: String,
    /// The ids an area (or step, reward) had before (placeholder x… ids):
    /// progress ticked under them is kept (`Progress::carry_over`).
    #[serde(default = "d_earlier")]
    pub earlier: String,
    /// A step with the act's (story) boss: highlighted.
    #[serde(default = "d_act_boss")]
    pub act_boss: String,
    /// 2.1.51: a step or reward loyd.gg still checks (`pruefen`) – a small label „wird geprüft“, never a text.
    #[serde(default = "d_checking")]
    pub checking: String,
    /// The names the game's log gives the area, per language (lists).
    #[serde(default = "d_client_names")]
    pub client_names: String,
    /// `next` as an object: the next area's id, or the next act.
    #[serde(default = "d_next_area")]
    pub next_area: String,
    #[serde(default = "d_next_act")]
    pub next_act: String,
    /// How "x of y" counts (`Counting`).
    #[serde(default)]
    pub counting: Counting,
    /// A short way tip for the area ("Folge dem Fluss nach Norden"), per
    /// language (2.1.31; LOYDGG-WUENSCHE.md). Missing: no line.
    #[serde(default = "d_way")]
    pub way: String,
}

/// What "x of y" on the card counts; the loyd.gg page counts the same way.
/// Set in route-fields.json (`counting`), no code needed when the rule changes.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Counting {
    pub steps: bool,
    pub optional_steps: bool,
    pub town_steps: bool,
    pub rewards: bool,
}

impl Default for Counting {
    fn default() -> Self {
        Counting { steps: true, optional_steps: true, town_steps: true, rewards: true }
    }
}

fn d_town() -> String { "town".into() }
fn d_way() -> String { "weg".into() }

/// The card's way tip (2.1.32): the first sentence, at most `WAY_MAX`
/// characters, else cut at a word with "…" (the whole text is the Mini-Info).
pub const WAY_MAX: usize = 60;
pub fn short_way(text: &str) -> String {
    let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    // The first sentence: up to ". ", "! " or "? " (not after a one- or two-letter abbreviation).
    let mut first = t.as_str();
    let b = t.as_bytes();
    for (i, c) in t.char_indices() {
        if matches!(c, '.' | '!' | '?') && b.get(i + 1) == Some(&b' ') {
            let word = t[..i].rsplit(' ').next().unwrap_or("");
            if c != '.' || word.chars().count() > 2 {
                first = &t[..=i];
                break;
            }
        }
    }
    if first.chars().count() <= WAY_MAX {
        return first.to_string();
    }
    let cut: String = first.chars().take(WAY_MAX - 1).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(a, _)| a).trim_end_matches([',', ';', ':', ' ', '–', '-']);
    format!("{cut}…")
}
fn d_earlier() -> String { "frueher".into() }
fn d_act_boss() -> String { "aktBoss".into() }
fn d_checking() -> String { "pruefen".into() }
fn d_client_names() -> String { "clientNames".into() }
fn d_next_area() -> String { "area".into() }
fn d_next_act() -> String { "act".into() }

/// A field by its name, or the first of several written "a|b" (a renamed
/// field read under its new and its old name).
fn pick<'a>(v: &'a Value, names: &str) -> Option<&'a Value> {
    names.split('|').map(str::trim).filter(|n| !n.is_empty()).find_map(|n| v.get(n).filter(|x| !x.is_null()))
}

/// A list of ids, or one: `"x1"` or `["x1", "x2"]`.
fn ids(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::String(s)) if !s.is_empty() => vec![s.clone()],
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str()).map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

fn d_rewards() -> String { "rewards".into() }
fn d_id() -> String { "id".into() }
fn d_type() -> String { "type".into() }
fn d_boss() -> String { "boss".into() }
fn d_id_sure() -> String { "idSure".into() }

impl Fields {
    pub fn load(dir: &Path) -> Self {
        let custom = std::fs::read_to_string(dir.join("poe2-route-fields.json")).ok();
        custom
            .as_deref()
            .and_then(|t| serde_json::from_str(t).ok())
            .unwrap_or_else(|| serde_json::from_str(BUILT_IN_FIELDS).expect("built-in field names"))
    }
}

/// A text in several languages; a plain string counts as German.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Text(pub BTreeMap<String, String>);

impl Text {
    pub fn from(v: Option<&Value>) -> Self {
        match v {
            Some(Value::String(s)) => Text(BTreeMap::from([("de".into(), s.clone())])),
            Some(Value::Object(m)) => Text(
                m.iter().filter_map(|(k, v)| v.as_str().filter(|s| !s.is_empty()).map(|s| (k.clone(), s.to_string()))).collect(),
            ),
            _ => Text::default(),
        }
    }

    /// In `lang`, else German, else English, else any.
    pub fn get(&self, lang: &str) -> Option<&str> {
        self.0.get(lang).or_else(|| self.0.get("de")).or_else(|| self.0.get("en")).or_else(|| self.0.values().next()).map(String::as_str)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reward {
    /// Set for an area's own rewards (ticked by it).
    pub id: String,
    /// Ids it had before.
    pub earlier: Vec<String>,
    pub kind: String,
    pub permanent: bool,
    pub text: Text,
    /// 2.1.51: loyd.gg still checks it (`pruefen`).
    pub checking: bool,
    /// 2.1.51b: how many (`amount`: „2 Passivpunkte“); 1 when not said.
    pub amount: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Step {
    pub id: String,
    pub text: Text,
    pub reward: Option<Reward>,
    pub optional: bool,
    /// A boss step (the step type `boss`).
    pub boss: bool,
    /// The act's story boss (`aktBoss`).
    pub act_boss: bool,
    /// Ids it had before.
    pub earlier: Vec<String>,
    /// 2.1.46: a boss the Ascendancy needs (its drop opens a trial) – never "optional".
    pub asc: bool,
    /// 2.1.51: loyd.gg still checks it (`pruefen`): „wird geprüft“.
    pub checking: bool,
}

/// 2.1.46 (Loyd live: "Balbala, die Verräterin (optional)" – only she drops Balbala's Barya for the first
/// Trial of the Sekhemas; loyd.gg's trials: "mit Balbalas Barya, Beute von Balbala, die Verräterin"): bosses
/// whose drop a trial needs, by their English name. Only what the trials' data says.
pub const FOR_ASCENDANCY: [&str; 1] = ["Balbala"];

pub fn for_ascendancy(en: &str) -> bool {
    FOR_ASCENDANCY.iter().any(|b| en.contains(b))
}

/// 2.1.46: quests PoE2 1.0 brought (the league's Varric, the Sanguar acolyte) – the game's German words.
pub const EXTRA_1_0: &str = include_str!("../../../../src/data/poe2/route-1-0-zusatz.json");

/// 2.4.0: boss steps the game's own area descriptions (1.0.1) call optional, while the route has no word on it yet.
pub fn known_optional() -> Vec<String> {
    let v: Value = serde_json::from_str(EXTRA_1_0).unwrap_or_default();
    v["optionaleBosse"]["schritte"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}

/// Our extra steps into the areas they belong to, after the route's own; a step the route has (same id) stays theirs.
pub fn add_extra(areas: &mut [Area], text: &str) {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return };
    // 2.1.47: our corrections of a step's or reward's words (Loyd live: "Relic Altar", where the relics drop).
    for e in v["ersetzen"].as_array().into_iter().flatten() {
        let Some(id) = e["schritt"].as_str() else { continue };
        let t = Text::from(e.get("text"));
        for a in areas.iter_mut() {
            for s in a.steps.iter_mut().filter(|s| s.id == id) {
                s.text = t.clone();
            }
            for w in a.rewards.iter_mut().filter(|w| w.id == id) {
                w.text = t.clone();
            }
        }
    }
    // 2.1.51: quests loyd.gg now has itself (its own step): ours is left out, its tick goes over (`earlier`).
    let mut replaced: Vec<String> = Vec::new();
    for r in v["abgeloest"].as_array().into_iter().flatten() {
        let (Some(old), Some(new)) = (r["alt"].as_str(), r["neu"].as_str()) else { continue };
        if let Some(s) = areas.iter_mut().flat_map(|a| a.steps.iter_mut()).find(|s| s.id == new) {
            if !s.earlier.iter().any(|e| e == old) {
                s.earlier.push(old.to_string());
            }
            replaced.push(old.to_string());
        }
    }
    for s in v["schritte"].as_array().into_iter().flatten() {
        let (Some(at), Some(id)) = (s["gebiet"].as_str(), s["id"].as_str()) else { continue };
        if replaced.iter().any(|r| r == id) {
            continue;
        }
        // 2.1.51: loyd.gg gave the areas the game's ids (the old ones in `frueher`) – found by either.
        if let Some(a) = areas.iter_mut().find(|a| a.id == at || a.earlier.iter().any(|e| e == at)) {
            if !a.steps.iter().any(|x| x.id == id) {
                a.steps.push(Step { id: id.to_string(), text: Text::from(s.get("text")), optional: true, ..Default::default() });
            }
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Area {
    pub id: String,
    pub act: u32,
    pub name: Text,
    pub level: Option<u32>,
    pub boss: bool,
    pub steps: Vec<Step>,
    pub next: Text,
    pub boss_tips: Vec<Text>,
    /// The area's rewards (permanent ones: "don't miss").
    pub rewards: Vec<Reward>,
    /// The id is the game's, not a placeholder.
    pub id_sure: bool,
    pub town: bool,
    /// The act's story boss is here (a step marked `aktBoss`).
    pub act_boss: bool,
    /// Ids it had before (`frueher`).
    pub earlier: Vec<String>,
    /// The names the log gives it, all languages.
    pub client_names: Vec<String>,
    /// `next` naming an area (its id) or an act (its number).
    pub next_area: Option<String>,
    pub next_act: Option<u32>,
    /// The way tip (`weg`), if loyd.gg has one.
    pub way: Text,
}

/// The route, areas in campaign order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Route {
    pub version: i64,
    pub areas: Vec<Area>,
    /// How "x of y" counts.
    pub counting: Counting,
    /// The total the route itself states (`zaehlung.gesamt`), to compare.
    pub stated_total: Option<u64>,
}

/// 2.1.40 (PoE2 1.0, patch notes 1.0.0: Acts 5 and 6 added, Interludes removed): the campaign's
/// last act, even while the route has no areas for acts 5–6 yet.
pub const LAST_ACT: u32 = 6;

impl Route {
    /// The campaign's last act: 6, or a later one the route knows.
    pub fn last_act(&self) -> u32 {
        self.areas.iter().map(|a| a.act).max().unwrap_or(0).max(LAST_ACT)
    }

    pub fn from_json(text: &str, f: &Fields) -> Option<Self> {
        let v: Value = super::names::fill_text(text)?; // 2.1.37b: the game's German and French names
        let mut areas = Vec::new();
        let known = known_optional();
        for act in pick(&v, &f.acts)?.as_array()? {
            let n = pick(act, &f.act).and_then(Value::as_u64).unwrap_or(0) as u32;
            for a in pick(act, &f.areas).and_then(Value::as_array).into_iter().flatten() {
                let Some(id) = pick(a, &f.area_id).and_then(Value::as_str) else { continue };
                let steps: Vec<Step> = pick(a, &f.steps)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|s| {
                        let text = Text::from(pick(s, &f.text));
                        // Optional: the field (true or false); only without it, the text ("(optional)") or our list (2.4.0).
                        let sid = pick(s, &f.step_id).and_then(Value::as_str).unwrap_or("");
                        let optional = match pick(s, &f.optional).and_then(Value::as_bool) {
                            Some(o) => o,
                            None => {
                                known.iter().any(|k| k == sid)
                                    || text.0.values().any(|t| {
                                        let t = t.to_lowercase();
                                        t.contains("(optional)") || t.contains("(facultatif)")
                                    })
                            }
                        };
                        let is_boss = pick(s, &f.step_type).and_then(Value::as_str) == Some(f.boss_step_type.as_str());
                        let asc = is_boss && for_ascendancy(text.get("en").unwrap_or(""));
                        let optional = optional && !asc;
                        Some(Step {
                            id: pick(s, &f.step_id)?.as_str()?.to_string(),
                            text,
                            reward: pick(s, &f.reward).filter(|r| r.is_object()).map(|r| Reward {
                                id: String::new(),
                                earlier: Vec::new(),
                                kind: pick(r, &f.reward_kind).and_then(Value::as_str).unwrap_or("none").to_string(),
                                permanent: pick(r, &f.permanent).and_then(Value::as_bool).unwrap_or(false),
                                text: Text::from(pick(r, &f.reward_text)),
                                checking: pick(r, &f.checking).and_then(Value::as_bool).unwrap_or(false),
                                amount: r.get("amount").and_then(Value::as_u64).map_or(1, |n| n.clamp(1, 20) as u32),
                            }),
                            optional,
                            boss: pick(s, &f.step_type).and_then(Value::as_str) == Some(f.boss_step_type.as_str()),
                            act_boss: pick(s, &f.act_boss).and_then(Value::as_bool).unwrap_or(false),
                            earlier: ids(pick(s, &f.earlier)),
                            asc,
                            checking: pick(s, &f.checking).and_then(Value::as_bool).unwrap_or(false),
                        })
                    })
                    .collect();
                let rewards: Vec<Reward> = pick(a, &f.area_rewards)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|r| {
                        Some(Reward {
                            id: pick(r, &f.reward_id)?.as_str()?.to_string(),
                            earlier: ids(pick(r, &f.earlier)),
                            kind: pick(r, &f.reward_kind).and_then(Value::as_str).unwrap_or("none").to_string(),
                            permanent: pick(r, &f.permanent).and_then(Value::as_bool).unwrap_or(false),
                            text: Text::from(pick(r, &f.reward_text)),
                            checking: pick(r, &f.checking).and_then(Value::as_bool).unwrap_or(false),
                            amount: r.get("amount").and_then(Value::as_u64).map_or(1, |n| n.clamp(1, 20) as u32),
                        })
                    })
                    .collect();
                // A boss area: one with a boss the route says must be beaten,
                // not an optional one. The area's own `boss` only counts when
                // no step says which boss (loyd.gg marks it on areas with only
                // optional ones too).
                let boss_steps: Vec<&Step> = steps.iter().filter(|s| s.boss).collect();
                let boss = if boss_steps.is_empty() {
                    pick(a, &f.boss).and_then(Value::as_bool).unwrap_or(false)
                } else {
                    boss_steps.iter().any(|s| !s.optional)
                };
                let next = pick(a, &f.next);
                let next_obj = next.filter(|n| n.is_object() && (n.get(&f.next_area).is_some() || n.get(&f.next_act).is_some()));
                let client_names: Vec<String> = pick(a, &f.client_names)
                    .and_then(Value::as_object)
                    .into_iter()
                    .flat_map(|m| m.values())
                    .flat_map(|v| ids(Some(v)))
                    .collect();
                // An id is sure unless the route says otherwise.
                let id_sure = pick(a, &f.id_sure).and_then(Value::as_bool).unwrap_or(true);
                areas.push(Area {
                    id: id.to_string(),
                    rewards,
                    id_sure,
                    act: n,
                    name: Text::from(pick(a, &f.name)),
                    level: pick(a, &f.level).and_then(Value::as_u64).map(|l| l as u32),
                    boss,
                    act_boss: steps.iter().any(|s| s.act_boss),
                    town: pick(a, &f.town).and_then(Value::as_bool).unwrap_or(false),
                    earlier: ids(pick(a, &f.earlier)),
                    client_names,
                    next_area: next_obj.and_then(|n| n.get(&f.next_area)).and_then(Value::as_str).map(str::to_string),
                    next_act: next_obj.and_then(|n| n.get(&f.next_act)).and_then(|x| {
                        x.as_u64().or_else(|| x.as_str().and_then(|s| s.trim_start_matches(|c: char| !c.is_ascii_digit()).parse().ok()))
                    }).map(|n| n as u32),
                    steps,
                    next: if next_obj.is_some() { Text::default() } else { Text::from(next) },
                    boss_tips: pick(a, &f.boss_tips).and_then(Value::as_array).into_iter().flatten().map(|t| Text::from(Some(t))).collect(),
                    way: Text::from(pick(a, &f.way)),
                });
            }
        }
        // 2.1.46: the quests 1.0 brought that the route does not know yet (route-1-0-zusatz.json), optional.
        add_extra(&mut areas, EXTRA_1_0);
        let stated_total = v.get("zaehlung").and_then(|z| z.get("gesamt")).and_then(Value::as_u64);
        (!areas.is_empty()).then(|| Route {
            version: pick(&v, &f.version).and_then(Value::as_i64).unwrap_or(0),
            areas,
            counting: f.counting.clone(),
            stated_total,
        })
    }

    /// An area by its id – 2.1.51: or by an id it had before (`frueher`; loyd.gg moved to the game's ids).
    pub fn area(&self, id: &str) -> Option<&Area> {
        self.areas.iter().find(|a| a.id == id).or_else(|| self.areas.iter().find(|a| a.earlier.iter().any(|e| e == id)))
    }

    /// The area the game is in: by its id where the route's id is sure,
    /// else by the name the log gives (any language, case ignored).
    pub fn find(&self, id: Option<&str>, name: Option<&str>) -> Option<&Area> {
        if let Some(id) = id {
            if let Some(a) = self.areas.iter().find(|a| a.id_sure && a.id == id) {
                return Some(a);
            }
        }
        let name = name.map(str::trim).filter(|n| !n.is_empty())?.to_lowercase();
        self.areas.iter().find(|a| {
            a.name.0.values().chain(a.client_names.iter()).any(|n| n.trim().to_lowercase() == name)
        })
    }

    /// The counted ids per act (for the progress bar over the acts).
    pub fn counted_by_act(&self) -> std::collections::BTreeMap<u32, Vec<&str>> {
        let mut out: std::collections::BTreeMap<u32, Vec<&str>> = std::collections::BTreeMap::new();
        let all: BTreeSet<&str> = self.counted().into_iter().collect();
        for a in &self.areas {
            let ids = a.steps.iter().map(|s| s.id.as_str()).chain(a.rewards.iter().map(|x| x.id.as_str())).filter(|id| all.contains(id));
            out.entry(a.act).or_default().extend(ids);
        }
        out
    }

    /// What "x of y" counts (`Counting`): the ids of those steps and rewards.
    pub fn counted(&self) -> Vec<&str> {
        let c = &self.counting;
        let mut out = Vec::new();
        for a in &self.areas {
            if c.steps {
                for s in &a.steps {
                    if (c.optional_steps || !s.optional) && (c.town_steps || !a.town) {
                        out.push(s.id.as_str());
                    }
                }
            }
            if c.rewards {
                out.extend(a.rewards.iter().map(|r| r.id.as_str()));
            }
        }
        out
    }

    /// The route to use and where it came from: the copy from loyd.gg kept in
    /// the app's folder, else the built-in one.
    pub fn load(dir: &Path, f: &Fields) -> (Self, &'static str) {
        if let Some(r) = std::fs::read_to_string(dir.join("poe2-route.json")).ok().and_then(|t| Route::from_json(&t, f)) {
            return (r, "loyd.gg");
        }
        (Route::from_json(BUILT_IN_ROUTE, f).unwrap_or_default(), "built-in")
    }
}

/// The first of `urls` that answers with text `ok` accepts; the errors
/// of the others when none does.
#[cfg(feature = "loyd-net")]
pub fn fetch_first(urls: &[&str], ok: impl Fn(&str) -> bool) -> Result<String, String> {
    let mut errors = Vec::new();
    for url in urls {
        let got = tauri::async_runtime::block_on(async {
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .user_agent("loyd-overlay")
                .build()
                .map_err(|e| e.to_string())?;
            let resp = client.get(*url).send().await.map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format!("HTTP {}", resp.status()));
            }
            resp.text().await.map_err(|e| e.to_string())
        });
        match got {
            Ok(text) if ok(&text) => return Ok(text),
            Ok(_) => errors.push(format!("{url}: not the expected format")),
            Err(e) => errors.push(format!("{url}: {e}")),
        }
    }
    Err(errors.join("; "))
}

#[cfg(not(feature = "loyd-net"))]
pub fn fetch_first(_urls: &[&str], _ok: impl Fn(&str) -> bool) -> Result<String, String> {
    Err("built without loyd-net".into())
}

/// Keep `text` as `file` in the app's folder; Ok(true) when it changed.
pub fn keep(dir: &Path, file: &str, text: &str) -> Result<bool, String> {
    let path = dir.join(file);
    if std::fs::read_to_string(&path).ok().as_deref() == Some(text) {
        return Ok(false);
    }
    crate::atomic_file::write(&path, text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Fetch `route.json` (loyd.gg, then its preview) and keep it when it reads
/// as a route. Ok(true): a new copy was kept.
pub fn download(dir: &Path, f: &Fields) -> Result<bool, String> {
    let text = fetch_first(&ROUTE_URLS, |t| Route::from_json(t, f).is_some())?;
    keep(dir, "poe2-route.json", &text)
}

/// Permanent ("nicht verpassen") rewards in the areas before `at` that
/// `who` has not ticked.
pub fn missed_before(route: &Route, progress: &Progress, who: &str, at: usize) -> usize {
    route.areas[..at.min(route.areas.len())]
        .iter()
        .flat_map(|a| a.rewards.iter())
        .filter(|r| r.permanent && !progress.done(who, &r.id))
        .count()
}

/// 2.1.51b „Belohnungen“: the permanent rewards of one kind up to the area `at` (not it): how many there
/// were, how many ticked, the first one left behind (its area's index and the reward).
#[derive(Debug, Clone, PartialEq)]
pub struct Tally<'a> {
    pub kind: &'a str,
    pub got: u32,
    pub total: u32,
    pub open: Vec<(usize, &'a Reward)>,
}

/// 2.1.51b: the tally per kind (passive points first, then resistances, life, spirit, weapon set points,
/// the rest); only kinds the route has before `at`.
pub fn tally<'a>(route: &'a Route, progress: &Progress, who: &str, at: usize) -> Vec<Tally<'a>> {
    const ORDER: [&str; 8] = ["passive", "resist", "life", "spirit", "weaponset", "mana", "stat", "other"];
    let mut out: Vec<Tally> = Vec::new();
    for (i, a) in route.areas[..at.min(route.areas.len())].iter().enumerate() {
        for r in a.rewards.iter().filter(|r| r.permanent) {
            let kind = ORDER.iter().copied().find(|k| *k == r.kind).unwrap_or("other");
            let t = match out.iter().position(|t| t.kind == kind) {
                Some(p) => &mut out[p],
                None => {
                    out.push(Tally { kind, got: 0, total: 0, open: Vec::new() });
                    out.last_mut().expect("just pushed")
                }
            };
            t.total += r.amount;
            if progress.done(who, &r.id) {
                t.got += r.amount;
            } else {
                t.open.push((i, r));
            }
        }
    }
    out.sort_by_key(|t| ORDER.iter().position(|k| *k == t.kind).unwrap_or(ORDER.len()));
    out
}

/// Steps ticked, per character name.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress(pub BTreeMap<String, BTreeSet<String>>);

impl Progress {
    pub fn done(&self, character: &str, step: &str) -> bool {
        self.0.get(character).is_some_and(|s| s.contains(step))
    }

    pub fn set(&mut self, character: &str, step: &str, on: bool) {
        let set = self.0.entry(character.to_string()).or_default();
        if on {
            set.insert(step.to_string());
        } else {
            set.remove(step);
        }
    }

    /// Ticks kept under ids the route now calls differently (`frueher`): an
    /// area's old id carries its steps and rewards ("x1_clearfell-s1" →
    /// "G1_3-s1"), a step's or reward's own old ids carry it. Returns how
    /// many ticks were carried over.
    pub fn carry_over(&mut self, route: &Route) -> usize {
        let mut moves: Vec<(String, String)> = Vec::new();
        for a in &route.areas {
            let items = a.steps.iter().map(|s| (&s.id, &s.earlier)).chain(a.rewards.iter().map(|r| (&r.id, &r.earlier)));
            for (id, earlier) in items {
                for old in earlier {
                    moves.push((old.clone(), id.clone()));
                }
                for old_area in &a.earlier {
                    if let Some(rest) = id.strip_prefix(&format!("{}-", a.id)) {
                        moves.push((format!("{old_area}-{rest}"), id.clone()));
                    }
                }
            }
        }
        let mut n = 0;
        for set in self.0.values_mut() {
            for (old, new) in &moves {
                if set.remove(old) {
                    if set.insert(new.clone()) {
                        n += 1;
                    }
                }
            }
        }
        n
    }

    /// Of `counted`, how many this character ticked.
    pub fn count(&self, character: &str, route: &Route) -> (usize, usize) {
        let all = route.counted();
        (all.iter().filter(|id| self.done(character, id)).count(), all.len())
    }

    /// Started mid-campaign: every step of every area before `area` done.
    pub fn catch_up(&mut self, character: &str, route: &Route, area: &str) -> usize {
        let Some(at) = route.areas.iter().position(|a| a.id == area) else { return 0 };
        let set = self.0.entry(character.to_string()).or_default();
        let before = set.len();
        // Required steps only: optional ones and rewards ("nicht verpassen")
        // stay open, so a missed one is still told about.
        for a in &route.areas[..at] {
            for s in a.steps.iter().filter(|s| !s.optional) {
                set.insert(s.id.clone());
            }
        }
        set.len() - before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sentences in a text: ends at . ! ? before a space or the end (not after a one- or two-letter
    /// abbreviation like „z. B.“, as `short_way`).
    fn sentences(text: &str) -> usize {
        let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let (mut n, mut last) = (0, 0);
        let b = t.as_bytes();
        for (i, c) in t.char_indices() {
            if matches!(c, '.' | '!' | '?') && (b.get(i + 1) == Some(&b' ') || i + 1 == t.len()) {
                let word = t[..i].rsplit(' ').next().unwrap_or("");
                if c != '.' || word.chars().count() > 2 {
                    n += 1;
                    last = i + 1;
                }
            }
        }
        n + usize::from(!t[last..].trim().is_empty())
    }

    /// 2.1.51 (route.json from loyd.gg, texts cut short): no step, reward, way or tip over two sentences, in
    /// every language; „wird geprüft“ only as a label – from `pruefen`, shown on the card.
    #[test]
    fn route_texts_are_short_and_checking_is_a_label() {
        assert_eq!(sentences("Eins. Zwei."), 2);
        assert_eq!(sentences("Z. B. im Akt eins. Dann weiter"), 2);
        assert_eq!(sentences("Eins. Zwei. Drei"), 3, "the checker sees a third");
        let v: Value = serde_json::from_str(BUILT_IN_ROUTE).unwrap();
        let mut long = Vec::new();
        let mut check = |at: String, t: &Value| {
            for (l, x) in t.as_object().into_iter().flatten() {
                if let Some(s) = x.as_str().filter(|s| sentences(s) > 2) {
                    long.push(format!("{at} {l}: {s}"));
                }
            }
        };
        for act in v["acts"].as_array().unwrap() {
            for a in act["areas"].as_array().unwrap() {
                let id = a["id"].as_str().unwrap_or("");
                for s in a["steps"].as_array().into_iter().flatten() {
                    check(format!("{id} {}", s["id"]), &s["text"]);
                }
                for r in a["rewards"].as_array().into_iter().flatten() {
                    check(format!("{id} {}", r["id"]), &r["text"]);
                }
                check(format!("{id} weg"), &a["weg"]);
                check(format!("{id} tipp"), &a["tipp"]);
            }
        }
        assert!(long.is_empty(), "over two sentences:\n{}", long.join("\n"));
        // `pruefen`: read for steps and rewards (Mawdun mine's second step, the books of specialisation).
        let f: Fields = serde_json::from_str(BUILT_IN_FIELDS).unwrap();
        let r = Route::from_json(BUILT_IN_ROUTE, &f).unwrap();
        let step = r.areas.iter().flat_map(|a| a.steps.iter()).find(|s| s.id == "x2_mawdun_mine-s2").expect("Mawdun mine step 2");
        assert!(step.checking);
        assert!(r.areas.iter().flat_map(|a| a.rewards.iter()).any(|w| w.checking), "rewards too");
        assert!(!r.areas.iter().flat_map(|a| a.steps.iter()).find(|s| s.id == "G1_town-s1").unwrap().checking);
        // On the card: a small label, never the text "wird geprüft" in the step.
        let page = include_str!("page.html");
        assert!(page.contains("<small class=\"chkTag\" data-tip=\"checking\">${esc(t.checking)}</small>") && page.contains("checking: \"wird geprüft\""));
        assert!(!BUILT_IN_ROUTE.contains("wird geprüft") || !BUILT_IN_ROUTE.contains("Genauer Startpunkt wird geprüft"), "no long checking texts");
    }

    /// 2.1.51: the 1.0 league quests – loyd.gg has four of ours itself now: never twice, ticks kept; the one it
    /// lacks (Asala, Halani Gates) is still ours, found by the area's old id.
    #[test]
    fn our_extra_quests_never_twice() {
        let f: Fields = serde_json::from_str(BUILT_IN_FIELDS).unwrap();
        let r = Route::from_json(BUILT_IN_ROUTE, &f).unwrap();
        let has = |id: &str| r.areas.iter().flat_map(|a| a.steps.iter()).any(|s| s.id == id);
        for old in ["z10_varric_1", "z10_varric_2", "z10_varric_3", "z10_sanguar"] {
            assert!(!has(old), "{old}: loyd.gg's own step instead");
        }
        let asala = r.area("x2_halani_gates").expect("by its old id");
        assert!(asala.steps.iter().any(|s| s.id == "z10_asala_tore" && s.optional));
        let mine = r.areas.iter().flat_map(|a| a.steps.iter()).find(|s| s.id == "x2_mawdun_mine-s2").unwrap();
        assert!(mine.earlier.iter().any(|e| e == "z10_sanguar"));
        // A tick on our old step goes over to loyd.gg's.
        let mut p = Progress::default();
        p.0.entry("Loyd".into()).or_default().insert("z10_sanguar".into());
        p.carry_over(&r);
        assert!(p.done("Loyd", "x2_mawdun_mine-s2") && !p.done("Loyd", "z10_sanguar"));
        // An older route without loyd.gg's steps: ours, as before.
        let old = Route::from_json(SAMPLE, &f).unwrap();
        assert!(old.areas.iter().all(|a| !a.steps.iter().any(|s| s.id == "x2_mawdun_mine-s2")));
    }

    const SAMPLE: &str = r#"{ "version": 3, "acts": [ { "nr": 1, "areas": [
      { "id": "G1_1", "name": { "de": "Lichtung", "en": "Clearfell" }, "level": 1,
        "steps": [ { "id": "s1", "text": { "de": "Besiege den Boss", "en": "Defeat the boss" },
                     "reward": { "type": "passive", "miss": true, "text": "+1 Passivpunkt" } } ],
        "next": "Weiter nach G1_2", "bossTips": [ { "de": "Ausweichen!" } ] },
      { "id": "G1_2", "steps": [ { "id": "s2", "text": "Sammeln" } ] } ] } ] }"#;

    fn fields() -> Fields {
        serde_json::from_str(BUILT_IN_FIELDS).unwrap()
    }

    /// 2.1.31: a way tip per area (`weg`), when loyd.gg writes one.
    /// 2.1.32: loyd.gg's way tips are still long sentences: the card shows the
    /// first sentence, 60 characters at most (else cut with "…"), the whole as Mini-Info.
    #[test]
    fn way_tips_kept_short() {
        assert_eq!(short_way("Dem Fluss nach Norden folgen."), "Dem Fluss nach Norden folgen.");
        assert_eq!(short_way("Folge dem Fluss. Dann links zum Lager, dort wartet Una."), "Folge dem Fluss.");
        let long = "Halte dich am Rand des Waldes und folge den Fackeln bis zur großen Brücke im Osten, dann rechts";
        let s = short_way(long);
        assert!(s.ends_with('…') && s.chars().count() <= 60, "{s}");
        assert!(!s.contains("  ") && long.starts_with(s.trim_end_matches('…').trim_end()));
        // A cut never splits a word; "z. B." is no sentence end.
        assert_eq!(short_way("Geh z. B. am Fluss entlang"), "Geh z. B. am Fluss entlang");
        assert_eq!(short_way("   "), "");
    }

    #[test]
    fn way_tips_read_when_there() {
        let text = SAMPLE.replace(r#""level": 1,"#, r#""level": 1, "weg": { "de": "Dem Fluss nach Norden folgen", "en": "Follow the river north" },"#);
        let r = Route::from_json(&text, &fields()).unwrap();
        assert_eq!(r.area("G1_1").unwrap().way.get("en"), Some("Follow the river north"));
        assert_eq!(r.area("G1_2").unwrap().way.get("de"), None, "no tip: no line");
    }

    #[test]
    fn reads_the_format_with_fallback_languages() {
        let r = Route::from_json(SAMPLE, &fields()).unwrap();
        assert_eq!(r.version, 3);
        let a = r.area("G1_1").unwrap();
        // 2.1.37b: French missing – the game's French name (names.rs), else German.
        assert_eq!(a.name.get("fr"), Some("La Clairière"), "French missing: the game's");
        assert_eq!(a.name.get("en"), Some("Clearfell"));
        let reward = a.steps[0].reward.as_ref().unwrap();
        assert!(reward.permanent && reward.kind == "passive");
        assert_eq!(a.boss_tips[0].get("de"), Some("Ausweichen!"));
        assert_eq!(r.area("G1_2").unwrap().steps[0].text.get("de"), Some("Sammeln"));
    }

    #[test]
    fn renamed_fields_are_followed() {
        let renamed = SAMPLE.replace("\"areas\"", "\"zones\"").replace("\"steps\"", "\"todo\"");
        let mut f = fields();
        f.areas = "zones".into();
        f.steps = "todo".into();
        assert_eq!(Route::from_json(&renamed, &f).unwrap().areas.len(), 2);
        assert!(Route::from_json(&renamed, &fields()).is_none());
    }

    /// The loyd.gg format (Dec 2026): act number "nr", area rewards with
    /// "miss", step types, placeholder ids found by name.
    #[test]
    fn the_loyd_gg_format_and_name_matching() {
        let json = r#"{ "version": 1, "acts": [ { "nr": 1, "areas": [
          { "id": "G1_1", "idSicher": true, "name": { "en": "The Riverbank" }, "level": 1,
            "steps": [ { "id": "G1_1-s1", "type": "boss", "text": { "de": "Boss besiegen" } } ], "rewards": [] },
          { "id": "x1_clearfell", "idSicher": false, "name": { "de": null, "en": "Clearfell" }, "level": 2,
            "steps": [ { "id": "x1-s1", "type": "move", "text": "Weiter" } ],
            "rewards": [ { "id": "x1-r1", "type": "resist", "miss": true, "text": { "de": "+10 % Kälteresistenz" } } ] } ] } ] }"#;
        let r = Route::from_json(json, &fields()).unwrap();
        assert_eq!(r.areas[0].act, 1);
        assert!(r.areas[0].boss, "a boss step makes a boss area");
        assert!(!r.areas[1].boss, "no boss step, no boss area");
        assert_eq!(r.find(Some("G1_1"), None).unwrap().id, "G1_1");
        assert!(r.find(Some("x1_clearfell"), None).is_none(), "a placeholder id is not matched");
        let a = r.find(Some("G1_2"), Some("clearfell")).unwrap();
        assert_eq!(a.id, "x1_clearfell", "found by its name");
        assert!(a.rewards[0].permanent && a.rewards[0].kind == "resist");
        let mut p = Progress::default();
        assert_eq!(p.catch_up("T", &r, "x1_clearfell"), 1, "the required step of G1_1");
    }

    /// 44 of 60 areas were boss areas: the route names a boss in nearly every
    /// area, optional ones marked only in the text. Those no longer count.
    #[test]
    fn an_optional_boss_makes_no_boss_area() {
        let json = r#"{ "version": 1, "acts": [ { "nr": 1, "areas": [
          { "id": "a", "steps": [ { "id": "a1", "type": "boss", "text": { "de": "The Devourer besiegen (optional)", "en": "Defeat The Devourer (optional)" } } ] },
          { "id": "b", "steps": [ { "id": "b1", "type": "boss", "text": { "fr": "Vaincre X (facultatif)" } },
                                  { "id": "b2", "type": "boss", "text": { "en": "Defeat Count Geonor" } } ] },
          { "id": "c", "steps": [ { "id": "c1", "type": "boss", "optional": true, "text": "Boss" } ] } ] } ] }"#;
        let r = Route::from_json(json, &fields()).unwrap();
        assert!(!r.area("a").unwrap().boss && r.area("a").unwrap().steps[0].optional);
        assert!(r.area("b").unwrap().boss, "one required boss is enough");
        assert!(!r.area("c").unwrap().boss);
    }

    /// loyd.gg route v2: `optional` as a field (text only without it),
    /// `town`, `aktBoss`, `next` as an area or act, `clientNames`,
    /// `permanent` (formerly `miss`), `zaehlung`.
    #[test]
    fn the_route_v2_fields() {
        let json = r#"{ "version": 2, "zaehlung": { "gesamt": 4 }, "acts": [ { "nr": 1, "areas": [
          { "id": "G1_town", "town": true, "name": { "en": "Clearfell Encampment" }, "boss": false,
            "steps": [ { "id": "G1_town-s1", "type": "talk", "text": "Reden" } ], "rewards": [], "next": { "area": "G1_3" } },
          { "id": "G1_3", "boss": true, "name": { "de": null, "en": "Clearfell" }, "clientNames": { "en": ["Clearfell"], "de": ["Lichtung"] },
            "steps": [ { "id": "G1_3-s1", "type": "boss", "optional": false, "aktBoss": true, "text": { "en": "Defeat Beira (optional)" } },
                       { "id": "G1_3-s2", "type": "boss", "optional": true, "text": "Devourer" } ],
            "rewards": [ { "id": "G1_3-r1", "type": "resist", "permanent": true, "text": "+10 %" } ], "next": { "act": "a2" } },
          { "id": "x1_mud", "boss": true, "steps": [ { "id": "x1_mud-s1", "type": "boss", "optional": true, "text": "Devourer" } ] } ] } ] }"#;
        let r = Route::from_json(json, &fields()).unwrap();
        let town = r.area("G1_town").unwrap();
        assert!(town.town && !town.boss);
        assert_eq!(town.next_area.as_deref(), Some("G1_3"));
        let a = r.area("G1_3").unwrap();
        assert!(!a.steps[0].optional, "the field says required, whatever the text says");
        assert!(a.steps[1].optional && a.steps[0].act_boss && a.act_boss && a.boss);
        assert!(a.rewards[0].permanent, "permanent, the new name of miss");
        assert_eq!(a.next_act, Some(2));
        assert!(!r.area("x1_mud").unwrap().boss, "the area's boss: true, but only an optional boss");
        assert_eq!(r.find(Some("G9"), Some("lichtung")).unwrap().id, "G1_3", "by the name the German log gives");
        assert_eq!(r.stated_total, Some(4));
        // 2.1.46: + the two 1.0 quests of the camp (route-1-0-zusatz.json, optional).
        assert_eq!(r.counted().len(), 5 + 2, "all steps and rewards");
        let mut f = fields();
        f.counting.optional_steps = false;
        f.counting.town_steps = false;
        assert_eq!(Route::from_json(json, &f).unwrap().counted().len(), 2, "the rule changed in route-fields.json alone");
    }

    /// The launch brings the game's ids: ticks under the placeholder ids
    /// (`frueher`) stay ticked.
    #[test]
    fn ticks_carry_over_to_the_new_ids() {
        let json = r#"{ "acts": [ { "nr": 1, "areas": [
          { "id": "G1_3", "frueher": "x1_clearfell", "steps": [ { "id": "G1_3-s1", "text": "Boss" } ],
            "rewards": [ { "id": "G1_3-r1", "text": "+10 %" } ] },
          { "id": "G1_4", "steps": [ { "id": "G1_4-s1", "frueher": ["old-step"], "text": "X" } ] } ] } ] }"#;
        let r = Route::from_json(json, &fields()).unwrap();
        let mut p = Progress::default();
        p.set("Hexe", "x1_clearfell-s1", true);
        p.set("Hexe", "x1_clearfell-r1", true);
        p.set("Hexe", "old-step", true);
        p.set("Andere", "unrelated", true);
        assert_eq!(p.carry_over(&r), 3);
        assert!(p.done("Hexe", "G1_3-s1") && p.done("Hexe", "G1_3-r1") && p.done("Hexe", "G1_4-s1"));
        assert!(!p.done("Hexe", "x1_clearfell-s1"));
        assert!(p.done("Andere", "unrelated"));
        assert_eq!(p.carry_over(&r), 0, "once");
        assert_eq!(p.count("Hexe", &r), (3, 3));
    }

    #[test]
    fn nothing_missed_counts_only_the_areas_behind() {
        let json = r#"{ "acts": [ { "nr": 1, "areas": [
          { "id": "a", "rewards": [ { "id": "a-r1", "permanent": true, "text": "+10 %" }, { "id": "a-r2", "permanent": false, "text": "Gold" } ] },
          { "id": "b", "rewards": [ { "id": "b-r1", "permanent": true, "text": "+1" } ] } ] } ] }"#;
        let r = Route::from_json(json, &fields()).unwrap();
        let mut p = Progress::default();
        assert_eq!(missed_before(&r, &p, "H", 1), 1, "a's permanent reward open");
        p.set("H", "a-r1", true);
        assert_eq!(missed_before(&r, &p, "H", 1), 0, "nothing missed so far");
        assert_eq!(missed_before(&r, &p, "H", 2), 1, "b's once past b");
    }

    #[test]
    fn the_built_in_route_reads() {
        assert!(Route::from_json(BUILT_IN_ROUTE, &fields()).unwrap().area("G1_town").is_some());
        // 2.1.47: our corrections of a step's words (Loyd live: "Relic Altar", where the relics drop) – also over loyd.gg's copy.
        let v = Route::from_json(BUILT_IN_ROUTE, &fields()).unwrap();
        let valley = v.area("x2_valley_titans").unwrap();
        let de = valley.steps.iter().find(|s| s.id == "x2_valley_titans-s1").and_then(|s| s.text.get("de")).unwrap_or("");
        assert!(de.contains("Uralte Gelübde") && de.contains("Keth") && de.contains("Knochengruben") && !de.contains("Relic Altar"), "{de}");
        assert!(valley.rewards.iter().all(|w| !w.text.get("de").unwrap_or("").contains("Relic Altar")));
    }

    /// TEST-14: "0 von 81" in Ogham. Entering an area ticks the required
    /// steps before it, never optional ones or rewards, never backwards.
    #[test]
    fn auto_catch_up_required_only_never_back() {
        let json = r#"{ "version": 1, "acts": [ { "nr": 1, "areas": [
          { "id": "a", "steps": [ { "id": "a1", "text": "x" }, { "id": "a2", "optional": true, "text": "y" } ], "rewards": [ { "id": "ar", "miss": true, "text": "z" } ] },
          { "id": "b", "steps": [ { "id": "b1", "text": "x" } ] },
          { "id": "c", "steps": [ { "id": "c1", "text": "x" } ] } ] } ] }"#;
        let r = Route::from_json(json, &fields()).unwrap();
        let mut p = Progress::default();
        assert_eq!(p.catch_up("T", &r, "c"), 2, "a1 and b1");
        assert!(p.done("T", "a1") && p.done("T", "b1") && !p.done("T", "a2") && !p.done("T", "ar"));
        assert_eq!(p.catch_up("T", &r, "a"), 0, "back in a: nothing undone");
        assert!(p.done("T", "b1"));
    }

    #[test]
    fn progress_per_character_and_catch_up() {
        let r = Route::from_json(SAMPLE, &fields()).unwrap();
        let mut p = Progress::default();
        p.set("Testheld", "s2", true);
        assert!(p.done("Testheld", "s2") && !p.done("Andere", "s2"));
        assert_eq!(p.catch_up("Testheld", &r, "G1_2"), 1, "the step of G1_1");
        assert!(p.done("Testheld", "s1"));
        p.set("Testheld", "s1", false);
        assert!(!p.done("Testheld", "s1"));
    }

    /// loyd.gg's real route (`A2_POE2_ROUTE=<route.json> cargo test … real_route -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn real_route() {
        let Ok(path) = std::env::var("A2_POE2_ROUTE") else { return };
        let r = Route::from_json(&std::fs::read_to_string(path).unwrap(), &fields()).expect("reads");
        let steps: usize = r.areas.iter().map(|a| a.steps.len()).sum();
        let rewards: usize = r.areas.iter().map(|a| a.rewards.len()).sum();
        let sure = r.areas.iter().filter(|a| a.id_sure).count();
        let bosses = r.areas.iter().filter(|a| a.boss).count();
        println!("areas {}, sure ids {sure}, steps {steps}, rewards {rewards}, boss areas {bosses}, counted {}, stated {:?}, act bosses {}, towns {}",
            r.areas.len(), r.counted().len(), r.stated_total, r.areas.iter().filter(|a| a.act_boss).count(), r.areas.iter().filter(|a| a.town).count());
        println!("by name: {:?}", r.find(Some("G9_9"), Some("Clearfell")).map(|a| &a.id));
        assert!(r.areas.len() > 50 && steps > 50);
    }
}
