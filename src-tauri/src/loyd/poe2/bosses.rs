//! Boss tips on the card, from loyd.gg's `bosses.json`: when the area has a
//! boss (its route step id is the boss's id), a box with the name, the
//! damage and what helps against it, the two or three most important ways
//! to dodge, and "Ganzer Guide" (the boss's page on loyd.gg).
//!
//! Loaded like the route: loyd.gg, then its preview; a copy kept in the
//! app's folder (`poe2-bosses.json`, with the address it came from); the
//! copy built in. Field names in `bosses-fields.json` (built in, or a copy
//! in the app's folder), so a renamed format needs no code.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

use super::route::{Text, fetch_first, keep};

pub const BUILT_IN: &str = include_str!("../../../../src/data/poe2/bosses.json");
pub const BUILT_IN_FIELDS: &str = include_str!("../../../../src/data/poe2/bosses-fields.json");
pub const URLS: [&str; 2] = ["https://loyd.gg/data/poe2/bosses.json", "https://poe2-hub.loyd-gg.pages.dev/data/poe2/bosses.json"];
/// Where a boss page may be opened from (the guide button opens nothing else).
pub const SITES: [&str; 2] = ["https://loyd.gg", "https://poe2-hub.loyd-gg.pages.dev"];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fields {
    pub bosses: String,
    pub id: String,
    pub name: String,
    pub url: String,
    pub dmg: String,
    pub attacks: String,
    pub what: String,
    pub avoid: String,
    pub optional: String,
    pub act_boss: String,
    pub dmg_names: String,
    pub resist_names: String,
    /// Endgame bosses (2.1.31): the game's area ids where the boss is
    /// ("gebiete"; LOYDGG-WUENSCHE.md). The campaign's go by route step.
    #[serde(default = "d_areas")]
    pub areas: String,
}

fn d_areas() -> String {
    "gebiete".into()
}

impl Fields {
    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join("poe2-bosses-fields.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| serde_json::from_str(BUILT_IN_FIELDS).expect("built-in boss field names"))
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Boss {
    pub id: String,
    pub name: Text,
    /// The guide page, whole (the site + the file\'s path).
    pub url: Option<String>,
    pub dmg: Vec<String>,
    /// What it does and how to dodge, in the file\'s order.
    pub attacks: Vec<(Text, Text)>,
    pub optional: bool,
    pub act_boss: bool,
    /// The game's area ids where it is fought (endgame).
    pub areas: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Bosses {
    pub bosses: Vec<Boss>,
    dmg_names: std::collections::BTreeMap<String, Text>,
    resist_names: std::collections::BTreeMap<String, Text>,
}

impl Bosses {
    /// Read `text`; the guide pages relative to `site`.
    pub fn parse(text: &str, f: &Fields, site: &str) -> Option<Self> {
        let v: Value = super::names::fill_text(text)?; // 2.1.37b: the game's German and French names
        let names = |key: &str| -> std::collections::BTreeMap<String, Text> {
            v.get(key).and_then(Value::as_object).map(|m| m.iter().map(|(k, x)| (k.clone(), Text::from(Some(x)))).collect()).unwrap_or_default()
        };
        let bosses: Vec<Boss> = v
            .get(&f.bosses)?
            .as_array()?
            .iter()
            .filter_map(|b| {
                let url = b.get(&f.url).and_then(Value::as_str).and_then(|u| absolute(u, site));
                Some(Boss {
                    id: b.get(&f.id)?.as_str()?.to_string(),
                    name: Text::from(b.get(&f.name)),
                    url,
                    dmg: b.get(&f.dmg).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect(),
                    attacks: b
                        .get(&f.attacks)
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .map(|a| (Text::from(a.get(&f.what)), Text::from(a.get(&f.avoid))))
                        .collect(),
                    optional: b.get(&f.optional).and_then(Value::as_bool).unwrap_or(false),
                    act_boss: b.get(&f.act_boss).and_then(Value::as_bool).unwrap_or(false),
                    areas: b.get(&f.areas).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect(),
                })
            })
            .collect();
        (!bosses.is_empty()).then(|| Bosses { bosses, dmg_names: names(&f.dmg_names), resist_names: names(&f.resist_names) })
    }

    /// The copy from loyd.gg kept in the app's folder, else the one built in.
    pub fn load(dir: &Path, f: &Fields) -> Self {
        let site = std::fs::read_to_string(dir.join("poe2-bosses.site")).unwrap_or_else(|_| SITES[0].to_string());
        std::fs::read_to_string(dir.join("poe2-bosses.json"))
            .ok()
            .and_then(|t| Self::parse(&t, f, site.trim()))
            .or_else(|| Self::parse(BUILT_IN, f, SITES[1]))
            .unwrap_or_default()
    }

    pub fn get(&self, id: &str) -> Option<&Boss> {
        self.bosses.iter().find(|b| b.id == id)
    }

    /// The boss box for an area the route does not have (endgame): the
    /// bosses whose `gebiete` name it (case as the game writes it, or not).
    pub fn for_area(&self, area_id: &str, lang: &str) -> Vec<Value> {
        let ids: Vec<&str> = self.bosses.iter().filter(|b| b.areas.iter().any(|a| a.eq_ignore_ascii_case(area_id))).map(|b| b.id.as_str()).collect();
        self.card_json(&ids, lang)
    }

    /// The boss box for the card, in `lang`: the bosses of these step ids.
    pub fn card_json(&self, step_ids: &[&str], lang: &str) -> Vec<Value> {
        let mut seen = std::collections::BTreeSet::new();
        step_ids
            .iter()
            .filter_map(|id| self.get(id))
            .filter(|b| seen.insert(b.id.clone()))
            .map(|b| {
                let dmg: Vec<String> = b.dmg.iter().map(|d| self.dmg_names.get(d).and_then(|t| t.get(lang)).unwrap_or(d).to_string()).collect();
                let helps: Vec<String> = b.dmg.iter().filter_map(|d| self.resist_names.get(d).and_then(|t| t.get(lang)).map(str::to_string)).collect();
                json!({
                    "id": b.id,
                    "name": b.name.get(lang),
                    "dmg": dmg,
                    "helps": helps,
                    "tips": b.attacks.iter().filter_map(|(_, avoid)| avoid.get(lang)).take(3).collect::<Vec<_>>(),
                    "url": b.url,
                    // 2.1.46: a boss the Ascendancy needs is never "optional" (route.rs FOR_ASCENDANCY).
                    "optional": b.optional && !super::route::for_ascendancy(b.name.get("en").unwrap_or("")),
                    "asc": super::route::for_ascendancy(b.name.get("en").unwrap_or("")),
                    "actBoss": b.act_boss,
                })
            })
            .collect()
    }
}

/// A guide page\'s whole address: a path on `site`, or an address on one of
/// `SITES`. Anything else is not opened.
pub fn absolute(url: &str, site: &str) -> Option<String> {
    let full = if url.starts_with('/') { format!("{}{url}", site.trim_end_matches('/')) } else { url.to_string() };
    SITES.iter().any(|s| full.starts_with(&format!("{s}/"))).then_some(full)
}

/// Fetch the file (loyd.gg, then the preview); keep it and where it came
/// from. Ok(true): a new copy was kept.
pub fn download(dir: &Path, f: &Fields) -> Result<bool, String> {
    let mut site = SITES[0];
    for (url, s) in URLS.iter().zip(SITES) {
        if let Ok(text) = fetch_first(&[url], |t| Bosses::parse(t, f, s).is_some()) {
            site = s;
            let _ = keep(dir, "poe2-bosses.site", site);
            return keep(dir, "poe2-bosses.json", &text);
        }
    }
    let _ = site;
    Err("no bosses.json from loyd.gg".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2.1.39 (Loyd's stream: in the Grelwood both bosses "optional" in the box but tasks in
    /// the list): the boss box and the route say the same for every boss of acts 1–4; the
    /// ones the sources call optional are (Grelwood both, Beira, the Devourer, the Crowbell,
    /// the Rotten Druid, the King in the Mists).
    #[test]
    fn boss_box_and_route_agree_on_optional() {
        let route: Value = serde_json::from_str(super::super::route::BUILT_IN_ROUTE).unwrap();
        let bosses: Value = serde_json::from_str(BUILT_IN).unwrap();
        let mut steps = std::collections::BTreeMap::new();
        for a in route["acts"].as_array().unwrap() {
            for ar in a["areas"].as_array().into_iter().flatten() {
                for s in ar["steps"].as_array().into_iter().flatten() {
                    if s["type"] == "boss" {
                        steps.insert(s["id"].as_str().unwrap().to_string(), s["optional"].as_bool().unwrap_or(false));
                    }
                }
            }
        }
        for b in bosses["bosses"].as_array().unwrap() {
            let id = b["id"].as_str().unwrap();
            if let Some(opt) = steps.get(id) {
                assert_eq!(b["optional"].as_bool().unwrap_or(false), *opt, "{id}: boss box and route differ");
            }
        }
        for id in ["x1_grelwood-s1", "x1_grelwood-s2", "x1_clearfell-s1", "x1_mud_burrow-s1", "x1_hunting_grounds-s1", "x1_grim_tangle-s1", "x1_freythorn-s1"] {
            assert_eq!(steps.get(id), Some(&true), "{id} is optional");
        }
        for id in ["x1_red_vale-s1", "x1_ogham_manor-s2", "x2_dreadnought-s1"] {
            assert_eq!(steps.get(id), Some(&false), "{id} is needed");
        }
    }

    fn fields() -> Fields {
        serde_json::from_str(BUILT_IN_FIELDS).unwrap()
    }

    /// 2.1.31: an endgame boss by the game's area ids (`gebiete`).
    #[test]
    fn endgame_bosses_by_area() {
        let json = r#"{ "bosses": [ { "id": "arbiter", "name": { "de": "Schiedsrichter", "en": "Arbiter" }, "dmg": [], "attacks": [ { "what": {}, "avoid": { "de": "Raus aus dem Kreis." } } ], "gebiete": ["MapUberBoss_Arbiter"] } ] }"#;
        let b = Bosses::parse(json, &fields(), SITES[0]).unwrap();
        let found = b.for_area("mapuberboss_arbiter", "de");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["name"], "Schiedsrichter");
        assert!(b.for_area("MapBluff", "de").is_empty());
        // The built-in file (no endgame bosses yet) still reads.
        assert!(Bosses::parse(BUILT_IN, &fields(), SITES[1]).is_some());
    }

    #[test]
    fn the_box_says_damage_what_helps_and_how_to_dodge() {
        let json = r#"{ "dmgNames": { "physical": { "de": "Physisch" }, "cold": { "de": "Kälte", "en": "Cold" } },
          "resistNames": { "cold": { "de": "Kältewiderstand" } },
          "bosses": [ { "id": "x1_clearfell-s1", "url": "/poe2/bosse/beira", "name": { "de": null, "en": "Beira" },
            "dmg": ["physical", "cold"], "optional": false, "aktBoss": false,
            "attacks": [ { "what": { "de": "a" }, "avoid": { "de": "Seitlich laufen." } }, { "what": { "de": "b" }, "avoid": { "de": "Nicht davor stehen." } },
                         { "what": {}, "avoid": { "de": "Drei" } }, { "what": {}, "avoid": { "de": "Vier" } } ] } ] }"#;
        let b = Bosses::parse(json, &fields(), "https://poe2-hub.loyd-gg.pages.dev").unwrap();
        let card = b.card_json(&["x1_clearfell-s1", "other"], "de");
        assert_eq!(card.len(), 1);
        let c = &card[0];
        assert_eq!(c["name"], "Beira", "no German name yet: English");
        assert_eq!(c["dmg"], json!(["Physisch", "Kälte"]));
        assert_eq!(c["helps"], json!(["Kältewiderstand"]));
        assert_eq!(c["tips"].as_array().unwrap().len(), 3, "the three most important");
        assert_eq!(c["url"], "https://poe2-hub.loyd-gg.pages.dev/poe2/bosse/beira");
    }

    #[test]
    fn only_loyd_gg_pages_are_opened() {
        assert_eq!(absolute("/poe2/bosse/x", "https://loyd.gg").as_deref(), Some("https://loyd.gg/poe2/bosse/x"));
        assert!(absolute("https://evil.example/x", "https://loyd.gg").is_none());
        assert!(absolute("/x", "https://evil.example").is_none());
        assert!(absolute("https://loyd.gg.evil.example/x", "https://loyd.gg").is_none());
    }

    #[test]
    fn the_built_in_copy_reads() {
        let b = Bosses::parse(BUILT_IN, &fields(), SITES[1]).expect("built-in bosses");
        assert!(b.bosses.len() >= 10);
        assert!(b.bosses.iter().all(|x| x.url.is_some()));
    }
}
