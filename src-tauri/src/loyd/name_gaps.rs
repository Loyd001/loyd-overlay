//! 2.1.54 (TEST-54 Schritt 6b): skill names A2Tools' data still has in English, in the player's language.
//!
//! `src/data/i18n/loyd-gaps.json` (made by `src/loyd/name-gaps.mjs`): ids whose name is still the English one although
//! every other id with that English name has one and the same translation (11440037 "Upward Strike" → „Aufwärtsschlag“).
//! Without it the meter showed "Upward Strike" as a row of its own beside „Aufwärtsschlag“: the core folds a variant into
//! its skill only when both have the same name (`combat::dps_calculator::row_skill_code`). The pages lay the same file
//! over their names (public/src/js/i18n.js). The A2Tools files stay as they are.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::HashMap;

use crate::i18n::lookup::SkillLookup;

const GAPS: &str = include_str!("../../../src/data/i18n/loyd-gaps.json");

/// The filled names of `kind` ("skills" or "abnormals") in `lang`.
pub fn gaps(kind: &str, lang: &str) -> HashMap<i32, String> {
    let all: serde_json::Value = serde_json::from_str(GAPS).unwrap_or_default();
    all[kind][lang]
        .as_object()
        .map(|m| {
            m.iter()
                .filter_map(|(id, name)| Some((id.parse().ok()?, name.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

/// Lays the filled skill names of `lang` over what `lookup` has loaded.
pub fn fill_skills(lookup: &SkillLookup, lang: &str) {
    lookup.fill(gaps("skills", lang));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashSet};

    fn table(kind: &str, lang: &str) -> BTreeMap<String, String> {
        let path = format!("{}/../src/data/i18n/{kind}/{lang}.json", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// The same rule as name-gaps.mjs.
    fn gaps_of(en: &BTreeMap<String, String>, other: &BTreeMap<String, String>) -> HashMap<i32, String> {
        let mut by_english: HashMap<&str, HashSet<&str>> = HashMap::new();
        for (id, name) in en {
            if let Some(there) = other.get(id).filter(|t| !t.is_empty() && *t != name) {
                by_english.entry(name.as_str()).or_default().insert(there.as_str());
            }
        }
        en.iter()
            .filter(|(id, name)| other.get(*id) == Some(*name))
            .filter_map(|(id, name)| {
                let one = by_english.get(name.as_str())?;
                (one.len() == 1).then(|| (id.parse().unwrap(), one.iter().next().unwrap().to_string()))
            })
            .collect()
    }

    #[test]
    fn the_gaps_file_is_up_to_date() {
        for kind in ["skills", "abnormals"] {
            let en = table(kind, "en");
            for lang in ["de", "fr", "es", "ja", "ko", "pt", "ru"] {
                assert_eq!(gaps(kind, lang), gaps_of(&en, &table(kind, lang)),
                    "{kind}/{lang}: run `node src/loyd/name-gaps.mjs` after a data merge");
            }
        }
    }

    #[test]
    fn upward_strike_is_one_row_in_german_and_french() {
        for (lang, name) in [("de", "Aufwärtsschlag"), ("fr", "Coup montant")] {
            let lookup = SkillLookup::new();
            lookup.load_from_json(&serde_json::to_string(&table("skills", lang)).unwrap());
            assert_eq!(lookup.get_skill_name(11440038), "Upward Strike", "{lang}: the A2Tools data as it is");
            fill_skills(&lookup, lang);
            assert_eq!(lookup.get_skill_name(11440037), name);
            assert_eq!(lookup.get_skill_name(11440038), name);
            // Folded into its skill, as the core does it.
            assert_eq!(crate::capture::stream_processor::normalize_skill_id(&lookup, 11440038), 11440000, "{lang}");
        }
    }

    #[test]
    fn a_name_with_two_translations_stays() {
        let en: BTreeMap<String, String> =
            [("1", "Shockwave"), ("2", "Shockwave"), ("3", "Shockwave"), ("4", "Siphon"), ("5", "Siphon")]
                .map(|(a, b)| (a.to_string(), b.to_string())).into();
        let de: BTreeMap<String, String> =
            [("1", "Schockwelle"), ("2", "Welle"), ("3", "Shockwave"), ("4", "Sog"), ("5", "Siphon")]
                .map(|(a, b)| (a.to_string(), b.to_string())).into();
        let g = gaps_of(&en, &de);
        assert_eq!(g.get(&5).map(String::as_str), Some("Sog"));
        assert!(!g.contains_key(&3), "two translations: left as it is");
    }
}
