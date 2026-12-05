//! "Kampagne geschafft! Deine nächsten Ziele" (2.1.31): a short plan for the
//! endgame, from loyd.gg (`/data/poe2/endgame.json`), else the one built in.
//! Steps the log can tell are ticked by themselves (first map, maps done,
//! area level, character level, an endgame boss area); the rest the player
//! ticks. Per character in `poe2-endgame.json`, only on this computer.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::route::Text;

pub const BUILT_IN: &str = include_str!("../../../../src/data/poe2/endgame.json");
pub const URLS: [&str; 2] = ["https://loyd.gg/data/poe2/endgame.json", "https://poe2-hub.loyd-gg.pages.dev/data/poe2/endgame.json"];
pub const KEPT: &str = "poe2-endgame.json";
const DONE: &str = "poe2-endgame-done.json";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Step {
    pub id: String,
    pub text: Text,
    pub auto: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    pub version: i64,
    pub steps: Vec<Step>,
    /// "Endgame-Einstieg auf loyd.gg" (loyd.gg's pages only).
    pub url: Option<String>,
}

impl Plan {
    pub fn parse(text: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(text).ok()?;
        if v.get("format").and_then(Value::as_str) != Some("loyd-endgame") {
            return None;
        }
        let steps: Vec<Step> = v
            .get("steps")?
            .as_array()?
            .iter()
            .filter_map(|s| {
                let id = s.get("id")?.as_str()?.chars().take(40).collect::<String>();
                let text = Text::from(s.get("text"));
                (!text.0.is_empty()).then(|| Step { id, text, auto: s.get("auto").and_then(Value::as_str).map(str::to_string) })
            })
            .take(12)
            .collect();
        let url = v.get("url").and_then(Value::as_str).filter(|u| super::bosses::SITES.iter().any(|s| u.starts_with(&format!("{s}/")) || u == s)).map(str::to_string);
        (!steps.is_empty()).then(|| Plan { version: v.get("version").and_then(Value::as_i64).unwrap_or(0), steps, url })
    }

    /// loyd.gg's copy kept in the app's folder, else the one built in.
    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join(KEPT)).ok().and_then(|t| Self::parse(&t)).or_else(|| Self::parse(BUILT_IN)).unwrap_or_default()
    }
}

/// What the log tells, for the ticks that come by themselves.
#[derive(Debug, Clone, Default)]
pub struct Seen {
    pub maps: usize,
    pub maps_done: usize,
    pub top_area_level: u32,
    pub char_level: u32,
    pub boss: bool,
}

fn auto_done(kind: &str, s: &Seen) -> bool {
    let (k, n) = kind.split_once(':').map_or((kind, 0), |(k, n)| (k, n.trim().parse::<u32>().unwrap_or(u32::MAX)));
    match k {
        "map" => s.maps > 0,
        "maps" => s.maps_done as u32 >= n,
        "areaLevel" => s.top_area_level >= n,
        "charLevel" => s.char_level >= n,
        "boss" => s.boss,
        _ => false,
    }
}

/// Per character: the steps ticked by hand, the plan hidden (×).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Mine {
    #[serde(default)]
    pub done: BTreeSet<String>,
    #[serde(default)]
    pub hidden: bool,
}

pub fn load_done(dir: &Path) -> BTreeMap<String, Mine> {
    super::read_json(&dir.join(DONE))
}

pub fn save_done(dir: &Path, all: &BTreeMap<String, Mine>) {
    let _ = crate::atomic_file::write(&dir.join(DONE), serde_json::to_string_pretty(all).unwrap_or_default().as_bytes());
}

/// The card's block: the steps (ticked or not, by the log or by hand), the
/// link; Null when hidden or everything is done.
pub fn json(plan: &Plan, mine: Option<&Mine>, seen: &Seen, lang: &str) -> Value {
    if mine.is_some_and(|m| m.hidden) || plan.steps.is_empty() {
        return Value::Null;
    }
    let steps: Vec<Value> = plan
        .steps
        .iter()
        .map(|s| {
            let by_log = s.auto.as_deref().is_some_and(|a| auto_done(a, seen));
            let by_hand = mine.is_some_and(|m| m.done.contains(&s.id));
            json!({ "id": s.id, "text": s.text.get(lang), "done": by_log || by_hand, "auto": s.auto.is_some() })
        })
        .collect();
    let done = steps.iter().filter(|s| s["done"] == true).count();
    json!({ "steps": steps, "done": done, "total": steps.len(), "url": plan.url })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_ticks_by_the_log_and_by_hand() {
        let p = Plan::parse(BUILT_IN).expect("built-in plan");
        assert!(p.steps.len() >= 5 && p.url.as_deref() == Some("https://loyd.gg/poe2"));
        assert!(p.steps.iter().all(|s| ["de", "en", "fr"].iter().all(|l| s.text.0.contains_key(*l))), "all three languages");
        let seen = Seen { maps: 3, maps_done: 2, top_area_level: 71, char_level: 88, boss: false };
        let j = json(&p, None, &seen, "de");
        let done = |id: &str| j["steps"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap()["done"].as_bool().unwrap();
        assert!(done("firstMap") && done("level70") && !done("maps10") && !done("char90") && !done("res"));
        let mine = Mine { done: ["res".to_string()].into(), hidden: false };
        assert_eq!(json(&p, Some(&mine), &seen, "en")["done"], 3);
        assert!(json(&p, Some(&Mine { hidden: true, ..Default::default() }), &seen, "de").is_null());
        // Only loyd.gg's format; a link only to loyd.gg.
        assert!(Plan::parse(r#"{"steps":[{"id":"a","text":"x"}]}"#).is_none());
        let other = Plan::parse(r#"{"format":"loyd-endgame","url":"https://example.com/x","steps":[{"id":"a","text":{"de":"x"}}]}"#).unwrap();
        assert!(other.url.is_none());
    }
}
