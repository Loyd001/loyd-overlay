//! 2.1.40: Path of Exile 2 1.0 (GGG's patch notes "Content Update 1.0.0", read 09.12.2026) for
//! the gems of our builds, from `src/data/poe2/gemmen-1-0.json`: a renamed gem is found by its
//! old and its new name and shows the new one ("Brutalität III (in 1.0: Pure Brutality)"); a gem
//! that can no longer be obtained is marked, never hidden ("Overreach (in 1.0 entfernt)"); new
//! tiers count from the launch. Only English names (the patch notes); German and French ones come
//! with the game data after the launch, then this file is replaced.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;

use super::route::Text;

pub const DATA: &str = include_str!("../../../../src/data/poe2/gemmen-1-0.json");

#[derive(Default)]
struct Table {
    /// old (lower case) → new name
    renamed: HashMap<String, String>,
    /// new (lower case) → old name
    old: HashMap<String, String>,
    removed: Vec<String>,
    asc_removed: Vec<String>,
    tiers: HashMap<String, u32>,
    from: i64,
    /// 2.1.41: a new name in German/French (namen-1-0.mjs, after the launch): new → (de, fr).
    new_names: HashMap<String, (String, String)>,
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| {
        let v: Value = serde_json::from_str(DATA).unwrap_or_default();
        let mut t = Table::default();
        for (old, new) in v["umbenannt"].as_object().into_iter().flatten() {
            let Some(new) = new.as_str() else { continue };
            t.renamed.insert(old.to_lowercase(), new.to_string());
            t.old.insert(new.to_lowercase(), old.clone());
        }
        let list = |k: &str| -> Vec<String> { v[k].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_lowercase).collect() };
        t.removed = list("entfernt");
        t.asc_removed = list("aszendenzEntfernt");
        for (k, n) in v["stufen"].as_object().into_iter().flatten() {
            if let Some(n) = n.as_u64() {
                t.tiers.insert(k.to_lowercase(), n as u32);
            }
        }
        for (k, n) in v["neueNamen"].as_object().into_iter().flatten() {
            if let (Some(de), Some(fr)) = (n["de"].as_str(), n["fr"].as_str()) {
                t.new_names.insert(k.to_lowercase(), (de.to_string(), fr.to_string()));
            }
        }
        t.from = v["ab"].as_str().and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()).map(|d| d.timestamp_millis()).unwrap_or(i64::MAX);
        t
    })
}

/// The name 1.0 gives a gem of an older name ("Brutality III" → "Pure Brutality").
pub fn renamed(en: &str) -> Option<&'static str> {
    table().renamed.get(&en.trim().to_lowercase()).map(String::as_str)
}

/// The name our game data (made before 1.0) knows a gem by: a new name's old one, else itself.
/// For looking up ids and tiers – both names are found.
pub fn data_name(en: &str) -> String {
    table().old.get(&en.trim().to_lowercase()).cloned().unwrap_or_else(|| en.to_string())
}

/// 2.1.46: the names to look a gem up by in the game data, in order – its own, the old one (data made
/// before 1.0), the new one (data of 1.0, a build still with the old name), and the 1.0 spelling of a
/// tier I ("Pin I" ↔ "Pin", "Mark for Death" ↔ "Mark for Death I", as the game data writes them).
pub fn candidates(en: &str) -> Vec<String> {
    let en = en.trim();
    let mut out: Vec<String> = vec![en.to_string(), data_name(en)];
    if let Some(n) = renamed(en) {
        out.push(n.to_string());
    }
    match en.strip_suffix(" I") {
        Some(base) => out.push(base.to_string()),
        None => out.push(format!("{en} I")),
    }
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|x| seen.insert(x.to_lowercase()));
    out
}

/// "Can no longer be obtained" in 1.0.
pub fn removed(en: &str) -> bool {
    table().removed.contains(&en.trim().to_lowercase())
}

/// An Ascendancy passive removed in 1.0 ("Gore Spike").
pub fn asc_removed(en: &str) -> bool {
    table().asc_removed.contains(&en.trim().to_lowercase())
}

/// The gem's tier from the launch on (1.0), by its old or new name.
pub fn tier(en: &str, now: i64) -> Option<u32> {
    let t = table();
    if now < t.from {
        return None;
    }
    t.tiers.get(&en.trim().to_lowercase()).or_else(|| t.tiers.get(&data_name(en).to_lowercase())).copied()
}

/// The mark after a gem's name: "(in 1.0 entfernt)", "(in 1.0: Pure Brutality)"; empty if none.
pub fn mark(en: &str, lang: &str) -> String {
    if let Some(new) = renamed(en) {
        // 2.1.41: in the player's language once the game data gives it.
        let local = table().new_names.get(&new.to_lowercase()).map(|(de, fr)| if lang == "fr" { fr.as_str() } else { de.as_str() });
        let new = match (lang, local) {
            ("de" | "fr", Some(l)) => l,
            _ => new,
        };
        return match lang {
            "en" => format!(" (1.0: {new})"),
            "fr" => format!(" (en 1.0 : {new})"),
            _ => format!(" (in 1.0: {new})"),
        };
    }
    if removed(en) {
        return match lang {
            "en" => " (removed in 1.0)".into(),
            "fr" => " (retirée en 1.0)".into(),
            _ => " (in 1.0 entfernt)".into(),
        };
    }
    String::new()
}

/// An Ascendancy passive's mark ("Gore Spike (in 1.0 entfernt)").
pub fn asc_mark(en: &str, lang: &str) -> String {
    if !asc_removed(en) {
        return String::new();
    }
    match lang {
        "en" => " (removed in 1.0)".into(),
        "fr" => " (retiré en 1.0)".into(),
        _ => " (in 1.0 entfernt)".into(),
    }
}

/// A gem's name in `lang` with its 1.0 mark.
pub fn shown(t: &Text, lang: &str) -> String {
    let en = t.get("en").unwrap_or("");
    // 2.1.46: a name the build has only in English – the game's own German/French one (GGG's trade lists).
    let own = t.get(lang).filter(|n| lang == "en" || *n != en);
    let name = own.map(str::to_string).or_else(|| official(en, lang)).unwrap_or_else(|| t.get(lang).unwrap_or("?").to_string());
    format!("{name}{}", mark(en, lang))
}

/// 2.1.46: GGG's own name of a gem in German or French (gemmen-namen-1-0.json, checked against the trade lists).
pub fn official(en: &str, lang: &str) -> Option<String> {
    static N: OnceLock<Value> = OnceLock::new();
    let v = N.get_or_init(|| serde_json::from_str(include_str!("../../../../src/data/poe2/gemmen-namen-1-0.json")).unwrap_or_default());
    v["namen"][en.trim()][lang].as_str().map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2.1.46 (Loyd live: "Bloodied Blade", "Charged Slash", "Cyclone" in English on a German overlay): the
    /// game's own German names (GGG's trade lists), English stays English; 1.0's spellings found ("Pin I" ↔ "Pin").
    #[test]
    fn german_names_of_the_new_gems() {
        let t = |en: &str| Text(std::collections::BTreeMap::from([("de".to_string(), en.to_string()), ("en".to_string(), en.to_string()), ("fr".to_string(), en.to_string())]));
        assert_eq!(shown(&t("Cyclone"), "de"), "Wirbelsturm");
        assert_eq!(shown(&t("Bloodied Blade"), "de"), "Blutige Klinge");
        assert_eq!(shown(&t("Charged Slash"), "de"), "Geladener Schlag");
        assert_eq!(shown(&t("Cyclone"), "en"), "Cyclone");
        assert_eq!(shown(&t("Unknown Thing"), "de"), "Unknown Thing", "nothing made up");
        assert!(candidates("Pin I").contains(&"Pin".to_string()) && candidates("Mark for Death").contains(&"Mark for Death I".to_string()));
        assert!(candidates("Brutality III").contains(&"Pure Brutality".to_string()));
    }

    /// The patch notes' words: renamed gems found by both names, removed ones marked (not hidden),
    /// the new tiers from the launch on; Galvanic/Shockburst in the skill section's direction.
    #[test]
    fn gems_of_one_point_oh() {
        assert_eq!(renamed("Galvanic Shards"), Some("Shockburst Shards"));
        assert_eq!(renamed("Shockburst Rounds"), Some("Galvanic Rounds"));
        assert_eq!(renamed("Brutality III"), Some("Pure Brutality"));
        assert_eq!(data_name("Pure Brutality"), "Brutality III", "the new name finds the old data");
        assert_eq!(data_name("Shockburst Shards"), "Galvanic Shards");
        assert_eq!(data_name("Unearth"), "Unearth");
        assert!(removed("Overreach") && removed("Cold Penetration") && removed("Lightning Penetration") && !removed("Unearth"));
        assert!(asc_removed("Gore Spike") && !asc_removed("Loyal Hellhound"));
        assert_eq!(mark("Overreach", "de"), " (in 1.0 entfernt)");
        assert_eq!(mark("Brutality III", "de"), " (in 1.0: Pure Brutality)");
        assert_eq!(mark("Unearth", "de"), "");
        let launch = crate::loyd::live::LAUNCH_AT.unwrap();
        assert_eq!(table().from, launch, "the same hour as the launch");
        assert_eq!(tier("Heightened Curse", launch - 1), None, "before the launch: the old tier");
        assert_eq!(tier("Heightened Curse", launch), Some(5));
        assert_eq!((tier("Galvanic Shards", launch), tier("Shockburst Shards", launch)), (Some(9), Some(9)));
        assert_eq!((tier("Snap", launch), tier("Orb of Storms", launch)), (Some(3), Some(5)));
        let t = Text::from(Some(&serde_json::json!({ "en": "Brutality III", "de": "Brutalität III", "fr": "Brutalité III" })));
        assert_eq!(shown(&t, "de"), "Brutalität III (in 1.0: Pure Brutality)");
        assert_eq!(shown(&t, "fr"), "Brutalité III (en 1.0 : Pure Brutality)");
    }
}
