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
pub const ROUTE_URL: &str = "https://loyd.gg/data/poe2/route.json";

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
}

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
                let steps = a
                    .get(&f.steps)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|s| {
                        Some(Step {
                            id: s.get(&f.step_id)?.as_str()?.to_string(),
                            text: Text::from(s.get(&f.text)),
                            reward: s.get(&f.reward).filter(|r| r.is_object()).map(|r| Reward {
                                kind: r.get(&f.reward_kind).and_then(Value::as_str).unwrap_or("none").to_string(),
                                permanent: r.get(&f.permanent).and_then(Value::as_bool).unwrap_or(false),
                                text: Text::from(r.get(&f.reward_text)),
                            }),
                            optional: s.get(&f.optional).and_then(Value::as_bool).unwrap_or(false),
                        })
                    })
                    .collect();
                areas.push(Area {
                    id: id.to_string(),
                    act: n,
                    name: Text::from(a.get(&f.name)),
                    level: a.get(&f.level).and_then(Value::as_u64).map(|l| l as u32),
                    boss: a.get(&f.boss).and_then(Value::as_bool).unwrap_or(false),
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

    /// The route to use and where it came from: the copy from loyd.gg kept in
    /// the app's folder, else the built-in one.
    pub fn load(dir: &Path, f: &Fields) -> (Self, &'static str) {
        if let Some(r) = std::fs::read_to_string(dir.join("poe2-route.json")).ok().and_then(|t| Route::from_json(&t, f)) {
            return (r, "loyd.gg");
        }
        (Route::from_json(BUILT_IN_ROUTE, f).unwrap_or_default(), "built-in")
    }
}

/// Fetch `route.json` from loyd.gg and keep it when it reads as a route.
/// Ok(true): a new copy was kept.
#[cfg(feature = "loyd-net")]
pub fn download(dir: &Path, f: &Fields) -> Result<bool, String> {
    let text = tauri::async_runtime::block_on(async {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .user_agent("loyd-overlay")
            .build()
            .map_err(|e| e.to_string())?;
        let resp = client.get(ROUTE_URL).send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        resp.text().await.map_err(|e| e.to_string())
    })?;
    if Route::from_json(&text, f).is_none() {
        return Err("not a route (field names?)".into());
    }
    let path = dir.join("poe2-route.json");
    if std::fs::read_to_string(&path).ok().as_deref() == Some(text.as_str()) {
        return Ok(false);
    }
    crate::atomic_file::write(&path, text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(not(feature = "loyd-net"))]
pub fn download(_dir: &Path, _f: &Fields) -> Result<bool, String> {
    Err("built without loyd-net".into())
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
        }
        set.len() - before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{ "version": 3, "acts": [ { "act": 1, "areas": [
      { "id": "G1_1", "name": { "de": "Lichtung", "en": "Clearfell" }, "level": 1,
        "steps": [ { "id": "s1", "text": { "de": "Besiege den Boss", "en": "Defeat the boss" },
                     "reward": { "kind": "passive", "permanent": true, "text": "+1 Passivpunkt" } } ],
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
}
