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
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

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
    fn from(v: Option<&Value>) -> Self {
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
    pub kind: String,
    pub permanent: bool,
    pub text: Text,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Step {
    pub id: String,
    pub text: Text,
    pub reward: Option<Reward>,
    pub optional: bool,
    /// A boss step (the step type `boss`).
    pub boss: bool,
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
}

/// The route, areas in campaign order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Route {
    pub version: i64,
    pub areas: Vec<Area>,
}

impl Route {
    pub fn from_json(text: &str, f: &Fields) -> Option<Self> {
        let v: Value = serde_json::from_str(text).ok()?;
        let mut areas = Vec::new();
        for act in v.get(&f.acts)?.as_array()? {
            let n = act.get(&f.act).and_then(Value::as_u64).unwrap_or(0) as u32;
            for a in act.get(&f.areas).and_then(Value::as_array).into_iter().flatten() {
                let Some(id) = a.get(&f.area_id).and_then(Value::as_str) else { continue };
                let steps: Vec<Step> = a
                    .get(&f.steps)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|s| {
                        let text = Text::from(s.get(&f.text));
                        // Optional: the field, or (as loyd.gg's route says it) in the text.
                        let optional = s.get(&f.optional).and_then(Value::as_bool).unwrap_or(false)
                            || ["de", "en", "fr"].iter().any(|l| text.get(l).is_some_and(|t| {
                                let t = t.to_lowercase();
                                t.contains("(optional)") || t.contains("(facultatif)")
                            }));
                        Some(Step {
                            id: s.get(&f.step_id)?.as_str()?.to_string(),
                            text,
                            reward: s.get(&f.reward).filter(|r| r.is_object()).map(|r| Reward {
                                id: String::new(),
                                kind: r.get(&f.reward_kind).and_then(Value::as_str).unwrap_or("none").to_string(),
                                permanent: r.get(&f.permanent).and_then(Value::as_bool).unwrap_or(false),
                                text: Text::from(r.get(&f.reward_text)),
                            }),
                            optional,
                            boss: s.get(&f.step_type).and_then(Value::as_str) == Some(f.boss_step_type.as_str()),
                        })
                    })
                    .collect();
                let rewards: Vec<Reward> = a
                    .get(&f.area_rewards)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|r| {
                        Some(Reward {
                            id: r.get(&f.reward_id)?.as_str()?.to_string(),
                            kind: r.get(&f.reward_kind).and_then(Value::as_str).unwrap_or("none").to_string(),
                            permanent: r.get(&f.permanent).and_then(Value::as_bool).unwrap_or(false),
                            text: Text::from(r.get(&f.reward_text)),
                        })
                    })
                    .collect();
                // A boss area: one with a boss the route says must be beaten,
                // not an optional one.
                let boss_step = steps.iter().any(|s: &Step| s.boss && !s.optional);
                // An id is sure unless the route says otherwise.
                let id_sure = a.get(&f.id_sure).and_then(Value::as_bool).unwrap_or(true);
                areas.push(Area {
                    id: id.to_string(),
                    rewards,
                    id_sure,
                    act: n,
                    name: Text::from(a.get(&f.name)),
                    level: a.get(&f.level).and_then(Value::as_u64).map(|l| l as u32),
                    boss: a.get(&f.boss).and_then(Value::as_bool).unwrap_or(false) || boss_step,
                    steps,
                    next: Text::from(a.get(&f.next)),
                    boss_tips: a.get(&f.boss_tips).and_then(Value::as_array).into_iter().flatten().map(|t| Text::from(Some(t))).collect(),
                });
            }
        }
        (!areas.is_empty()).then(|| Route { version: v.get(&f.version).and_then(Value::as_i64).unwrap_or(0), areas })
    }

    pub fn area(&self, id: &str) -> Option<&Area> {
        self.areas.iter().find(|a| a.id == id)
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
        self.areas.iter().find(|a| a.name.0.values().any(|n| n.trim().to_lowercase() == name))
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

    /// Started mid-campaign: every step of every area before `area` done.
    pub fn catch_up(&mut self, character: &str, route: &Route, area: &str) -> usize {
        let Some(at) = route.areas.iter().position(|a| a.id == area) else { return 0 };
        let set = self.0.entry(character.to_string()).or_default();
        let before = set.len();
        for a in &route.areas[..at] {
            for s in &a.steps {
                set.insert(s.id.clone());
            }
            for r in &a.rewards {
                set.insert(r.id.clone());
            }
        }
        set.len() - before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{ "version": 3, "acts": [ { "nr": 1, "areas": [
      { "id": "G1_1", "name": { "de": "Lichtung", "en": "Clearfell" }, "level": 1,
        "steps": [ { "id": "s1", "text": { "de": "Besiege den Boss", "en": "Defeat the boss" },
                     "reward": { "type": "passive", "miss": true, "text": "+1 Passivpunkt" } } ],
        "next": "Weiter nach G1_2", "bossTips": [ { "de": "Ausweichen!" } ] },
      { "id": "G1_2", "steps": [ { "id": "s2", "text": "Sammeln" } ] } ] } ] }"#;

    fn fields() -> Fields {
        serde_json::from_str(BUILT_IN_FIELDS).unwrap()
    }

    #[test]
    fn reads_the_format_with_fallback_languages() {
        let r = Route::from_json(SAMPLE, &fields()).unwrap();
        assert_eq!(r.version, 3);
        let a = r.area("G1_1").unwrap();
        assert_eq!(a.name.get("fr"), Some("Lichtung"), "French missing: German");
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
        assert_eq!(p.catch_up("T", &r, "x1_clearfell"), 1);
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

    #[test]
    fn the_built_in_route_reads() {
        assert!(Route::from_json(BUILT_IN_ROUTE, &fields()).unwrap().area("G1_town").is_some());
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
        println!("areas {}, sure ids {sure}, steps {steps}, rewards {rewards}, boss areas {bosses}", r.areas.len());
        println!("by name: {:?}", r.find(Some("G9_9"), Some("Clearfell")).map(|a| &a.id));
        assert!(r.areas.len() > 50 && steps > 50);
    }
}
