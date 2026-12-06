//! 2.1.37 Gebietskarte: our own sketch of each campaign area ("loyd-poe2-karten",
//! LOYDGG-WUENSCHE.md §16). PoE2 builds each area anew, so a sketch is only its
//! basic shape (corridor, open, loop, branching, cave, floors, town, arena),
//! where the waypoint, the boss and the goal usually are on the way from the
//! entrance to the exit, side paths, and one sentence in DE/EN/FR. Areas not
//! checked well enough show only the sentence and "wird zum Launch geprüft".
//!
//! Built in (src/data/poe2/gebietskarten.json); loyd.gg can send a newer copy
//! like the endgame data (data.rs), so new or changed areas on the launch day
//! (acts 5/6, 1.0) come without an app update. Only data, never code: a copy
//! that does not read as this format, or has far fewer areas, is dropped.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

pub const BUILT_IN: &str = include_str!("../../../../src/data/poe2/gebietskarten.json");
pub const URLS: [&str; 2] = ["https://loyd.gg/data/poe2/gebietskarten.json", "https://poe2-hub.loyd-gg.pages.dev/data/poe2/gebietskarten.json"];
pub const KEPT: &str = "poe2-gebietskarten.json";
pub const FORMAT: &str = "loyd-poe2-karten";
pub const SHAPES: [&str; 8] = ["schlauch", "offen", "ring", "verzweigt", "hoehle", "stockwerke", "stadt", "arena"];
pub const SPOTS: [&str; 5] = ["anfang", "mitte", "ende", "seite", "ueberall"];

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Area {
    pub id: Option<String>,
    /// The area's names as the log writes them, per language.
    pub namen: BTreeMap<String, Vec<String>>,
    pub form: Option<String>,
    pub geprueft: bool,
    pub wegpunkt: Option<String>,
    pub boss: Option<String>,
    pub ziel: Option<String>,
    /// Side paths (other areas' English names).
    pub neben: Vec<String>,
    pub weg: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default)]
pub struct Sketches {
    pub areas: Vec<Area>,
    pub stand: String,
}

impl Sketches {
    /// The text as loyd.gg's format; None for anything else. Unknown shapes
    /// or places are dropped from that area (it keeps its sentence), never guessed.
    pub fn parse(text: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(text).ok()?;
        if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return None;
        }
        let mut areas: Vec<Area> = serde_json::from_value(v.get("gebiete")?.clone()).ok()?;
        for a in &mut areas {
            let ok = |x: &Option<String>| x.as_deref().is_none_or(|s| SPOTS.contains(&s));
            if !a.form.as_deref().is_some_and(|f| SHAPES.contains(&f)) {
                a.form = None;
                a.geprueft = false;
            }
            if !ok(&a.wegpunkt) || !ok(&a.boss) || !ok(&a.ziel) {
                a.geprueft = false;
            }
            a.neben.truncate(4);
            a.weg.retain(|_, s| s.chars().count() <= 200);
        }
        areas.retain(|a| a.id.is_some() || !a.namen.is_empty());
        (!areas.is_empty()).then(|| Sketches { areas, stand: v.get("stand").and_then(Value::as_str).unwrap_or("").to_string() })
    }

    /// loyd.gg's copy kept in the app's folder, else the one built in.
    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join(KEPT)).ok().and_then(|t| Self::parse(&t)).unwrap_or_else(|| Self::parse(BUILT_IN).unwrap_or_default())
    }

    /// The area by the route's id, else by a name the log wrote.
    pub fn find(&self, route_id: Option<&str>, names: &[&str]) -> Option<&Area> {
        route_id
            .and_then(|id| self.areas.iter().find(|a| a.id.as_deref() == Some(id)))
            .or_else(|| self.areas.iter().find(|a| a.namen.values().flatten().any(|n| names.iter().any(|m| n.eq_ignore_ascii_case(m)))))
    }

    /// What the "Gebietskarte" window shows. `side_name` gives a side path's
    /// name in the player's language (the route's), else its English one.
    pub fn json(&self, area: Option<&Area>, lang: &str, side_name: &dyn Fn(&str) -> String) -> Value {
        let Some(a) = area else { return json!({ "known": false }) };
        let way = a.weg.get(lang).or_else(|| a.weg.get("en")).or_else(|| a.weg.get("de")).cloned();
        if !a.geprueft {
            return json!({ "known": true, "checked": false, "way": way });
        }
        json!({
            "known": true,
            "checked": true,
            "shape": a.form,
            "waypoint": a.wegpunkt,
            "boss": a.boss,
            "goal": a.ziel,
            "sideExits": a.neben.iter().map(|n| side_name(n)).collect::<Vec<_>>(),
            "way": way,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_sketches_read_and_cover_acts_one_to_four() {
        let s = Sketches::parse(BUILT_IN).expect("built-in sketches");
        assert!(s.areas.len() >= 80, "acts 1–4 and the interludes");
        let route = super::super::route::Route::from_json(super::super::route::BUILT_IN_ROUTE, &serde_json::from_str(super::super::route::BUILT_IN_FIELDS).unwrap()).unwrap();
        for a in &route.areas {
            assert!(s.find(Some(&a.id), &[]).is_some(), "every route area has an entry: {}", a.id);
        }
        for a in &s.areas {
            for l in ["de", "en", "fr"] {
                assert!(a.weg.get(l).is_some_and(|w| !w.is_empty()), "a sentence in {l}: {:?}", a.namen);
            }
            if a.geprueft {
                assert!(a.form.is_some());
            }
        }
        // Checked ones have a sketch; unsure ones only the sentence.
        let riverbank = s.find(Some("G1_1"), &[]).unwrap();
        let v = s.json(Some(riverbank), "de", &|n| n.to_string());
        assert_eq!(v["checked"], true);
        assert_eq!(v["shape"], "schlauch");
        assert_eq!(v["boss"], "ende");
        let shrines = s.find(Some("x2_buried_shrines"), &[]).unwrap();
        let v = s.json(Some(shrines), "fr", &|n| n.to_string());
        assert_eq!(v["checked"], false);
        assert!(v.get("shape").is_none(), "no sketch where we are not sure");
        assert!(v["way"].as_str().unwrap().contains("couronne"));
        // An area not in the route, found by the name in the log.
        assert!(s.find(None, &["Kedge Bay"]).is_some());
        assert_eq!(s.json(s.find(None, &["Nowhere"]), "de", &|n| n.to_string())["known"], false);
    }

    #[test]
    fn only_our_format_and_known_shapes() {
        assert!(Sketches::parse(r#"{"format":"loyd-endgame","gebiete":[]}"#).is_none());
        assert!(Sketches::parse("<html>").is_none());
        let s = Sketches::parse(r#"{"format":"loyd-poe2-karten","gebiete":[{"id":"G5_1","form":"spirale","geprueft":true,"weg":{"de":"x"}},{"id":"G5_2","form":"ring","boss":"irgendwo","geprueft":true,"weg":{"de":"y"}},{"id":"G5_3","form":"ring","boss":"ende","geprueft":true,"neben":["a","b","c","d","e"],"weg":{"de":"z"}}]}"#).unwrap();
        assert!(!s.areas[0].geprueft && s.areas[0].form.is_none(), "an unknown shape is no sketch");
        assert!(!s.areas[1].geprueft, "an unknown place is no sketch");
        assert!(s.areas[2].geprueft && s.areas[2].neben.len() == 4);
    }
}
