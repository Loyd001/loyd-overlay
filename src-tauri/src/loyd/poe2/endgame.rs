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
    /// 2.1.32: loyd.gg's longer text, shown as the step's Mini-Info.
    pub tip: Text,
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
        if v.get("format").and_then(Value::as_str) == Some("loyd-poe2-endgame") {
            return Self::parse_loydgg(&v);
        }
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
                (!text.0.is_empty()).then(|| Step { id, text, auto: s.get("auto").and_then(Value::as_str).map(str::to_string), tip: Text::default() })
            })
            .take(12)
            .collect();
        let url = v.get("url").and_then(Value::as_str).filter(|u| super::bosses::SITES.iter().any(|s| u.starts_with(&format!("{s}/")) || u == s)).map(str::to_string);
        (!steps.is_empty()).then(|| Plan { version: v.get("version").and_then(Value::as_i64).unwrap_or(0), steps, url })
    }

    /// 2.1.32: loyd.gg's own format ("loyd-poe2-endgame"): `schritte` with
    /// `titel` (shown) and `text` (the Mini-Info); `erkennung` becomes a tick
    /// by the log where it says one thing plainly, else the player ticks.
    fn parse_loydgg(v: &Value) -> Option<Self> {
        let steps: Vec<Step> = v
            .get("schritte")?
            .as_array()?
            .iter()
            .filter_map(|s| {
                let id = s.get("id")?.as_str()?.chars().take(40).collect::<String>();
                let text = Text::from(s.get("titel"));
                (!id.is_empty() && !text.0.is_empty()).then(|| Step { id, text, auto: recognition(s.get("erkennung")), tip: Text::from(s.get("text")) })
            })
            .take(12)
            .collect();
        let url = v.get("url").and_then(Value::as_str).filter(|u| super::bosses::SITES.iter().any(|s| u.starts_with(&format!("{s}/")) || u == s)).map(str::to_string).or_else(|| Some(DEFAULT_URL.to_string()));
        (!steps.is_empty()).then(|| Plan { version: v.get("version").and_then(Value::as_i64).unwrap_or(0), steps, url })
    }

    /// loyd.gg's copy kept in the app's folder, else the one built in.
    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join(KEPT)).ok().and_then(|t| Self::parse(&t)).or_else(|| Self::parse(BUILT_IN)).unwrap_or_default()
    }
}

/// "Endgame-Einstieg auf loyd.gg" when loyd.gg's file names no page.
pub const DEFAULT_URL: &str = "https://loyd.gg/poe2";

/// loyd.gg's `erkennung` as one of our ticks: one plain rule only
/// (`{"stufe": 60}` → character level 60); anything else or more than one
/// rule: ticked by hand.
fn recognition(v: Option<&Value>) -> Option<String> {
    let m = v?.as_object()?;
    if m.len() != 1 {
        return None;
    }
    let (k, x) = m.iter().next()?;
    let n = x.as_u64().filter(|n| *n > 0 && *n <= 100);
    match (k.as_str(), n, x.as_bool()) {
        ("stufe" | "charakterstufe" | "level", Some(n), _) => Some(format!("charLevel:{n}")),
        ("gebietsstufe" | "areaLevel", Some(n), _) => Some(format!("areaLevel:{n}")),
        ("karten" | "maps", Some(n), _) => Some(format!("maps:{n}")),
        ("karte" | "map", _, Some(true)) => Some("map".into()),
        ("boss", _, Some(true)) => Some("boss".into()),
        _ => None,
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
            json!({ "id": s.id, "text": s.text.get(lang), "tip": s.tip.get(lang), "done": by_log || by_hand, "auto": s.auto.is_some() })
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

    /// 2.1.32: loyd.gg's own file (as served, 05.12.2026): titles shown, texts
    /// as Mini-Info, "stufe" ticks by the character's level; ids kept.
    #[test]
    fn loydgg_format_read() {
        let p = Plan::parse(include_str!("testdata/endgame-loydgg.json")).expect("loyd.gg's endgame.json");
        assert_eq!(p.steps.len(), 9);
        assert_eq!(p.steps[0].id, "atlas");
        assert_eq!(p.url.as_deref(), Some(DEFAULT_URL));
        assert!(p.steps.iter().all(|s| ["de", "en", "fr"].iter().all(|l| s.text.0.contains_key(*l) && s.tip.0.contains_key(*l))));
        let trial = p.steps.iter().find(|s| s.id == "pruefung-3").unwrap();
        assert_eq!(trial.auto.as_deref(), Some("charLevel:60"));
        assert!(p.steps.iter().filter(|s| s.id != "pruefung-3" && s.id != "pruefung-4").all(|s| s.auto.is_none()));
        let j = json(&p, None, &Seen { char_level: 61, ..Default::default() }, "fr");
        let step = j["steps"].as_array().unwrap().iter().find(|s| s["id"] == "pruefung-3").unwrap();
        assert!(step["done"].as_bool().unwrap() && step["tip"].as_str().unwrap().len() > 40);
        // Unclear recognition: ticked by hand; more than 12 steps: the first 12.
        assert_eq!(recognition(Some(&json!({"stufe": 60, "karten": 3}))), None);
        assert_eq!(recognition(Some(&json!({"irgendwas": 1}))), None);
        assert_eq!(recognition(Some(&json!({"karten": 10}))).as_deref(), Some("maps:10"));
        let many: Vec<Value> = (0..20).map(|i| json!({"id": format!("s{i}"), "titel": {"de": "x"}})).collect();
        let big = Plan::parse(&json!({"format": "loyd-poe2-endgame", "schritte": many}).to_string()).unwrap();
        assert_eq!(big.steps.len(), 12);
        // Something else entirely: nothing (the built-in plan is used).
        assert!(Plan::parse(r#"{"format":"loyd-poe2-endgame","schritte":[]}"#).is_none());
    }
}
