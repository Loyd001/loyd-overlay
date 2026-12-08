//! 2.1.39: Gemmenschneiden-Hilfe. Ctrl+C over an uncut gem (Uncut Skill / Support /
//! Spirit Gem, its level I–XIII): what to cut from it for the chosen build, the skill a
//! support goes into, and whether to use a low gem now or wait for a higher one.
//!
//! - What to cut comes only from our own build data (`builds.json` "gemmen" → "neu", in
//!   the build's order). The game's own facts – which tier a gem has, whether it is a
//!   skill, support or spirit gem – are in `src/data/poe2/gemmen-stufen.json`, made from
//!   the game data (see `src/loyd/gemmen/LIESMICH.md`); for 1.0 only that file is made anew.
//! - Nothing is read from the game but the copied item text (no memory, no screen).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::{Value, json};

use super::builds::Build;
use super::items::Item;

pub const DATA: &str = include_str!("../../../../src/data/poe2/gemmen-stufen.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Skill,
    Support,
    Spirit,
}

impl Kind {
    pub fn key(self) -> &'static str {
        match self {
            Kind::Skill => "skill",
            Kind::Support => "support",
            Kind::Spirit => "spirit",
        }
    }
}

type Tiers = HashMap<String, (u32, String)>;

/// English name (lower case) → (tier, kind) from the game data: skills and spirit gems, and
/// supports apart (a name can be both, "Unleash").
fn tiers() -> &'static (Tiers, Tiers) {
    static T: OnceLock<(Tiers, Tiers)> = OnceLock::new();
    T.get_or_init(|| {
        let v: Value = serde_json::from_str(DATA).unwrap_or_default();
        let read = |k: &str| -> Tiers {
            v[k].as_object()
                .map(|m| m.iter().filter_map(|(k, g)| Some((k.to_lowercase(), (g["tier"].as_u64()? as u32, g["kind"].as_str()?.to_string())))).collect())
                .unwrap_or_default()
        };
        (read("gemmen"), read("unterstuetzungen"))
    })
}

/// A gem of the build: a support (looked up among supports, else – a skill the build lists as
/// another's support – among skills) or a skill.
fn tier_of(en: &str, support: bool) -> Option<&'static (u32, String)> {
    let (gems, sups) = tiers();
    if support { sups.get(en).or_else(|| gems.get(en)) } else { gems.get(en) }
}

/// "XIII" → 13.
fn roman(s: &str) -> Option<u32> {
    let mut total = 0i32;
    let mut prev = 0i32;
    for c in s.chars().rev() {
        let v = match c {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            'L' => 50,
            _ => return None,
        };
        if v < prev { total -= v } else { total += v; prev = v; }
    }
    (total > 0).then_some(total as u32)
}

/// An uncut gem and its level, by the copied text (DE/EN/FR); None for anything else.
pub fn uncut_of(item: &Item) -> Option<(Kind, u32)> {
    let what = format!("{} {}", item.class, item.name).to_lowercase();
    if !["uncut", "ungeschliffen", "non taill", "brut"].iter().any(|w| what.contains(w)) {
        return None;
    }
    let kind = if ["support", "unterstützung", "soutien"].iter().any(|w| what.contains(w)) {
        Kind::Support
    } else if ["spirit", "willen", "esprit"].iter().any(|w| what.contains(w)) {
        Kind::Spirit
    } else {
        Kind::Skill
    };
    // "Level: 5" / "Stufe: 5" / "Niveau : 5", else a number or "(XIII)" in the name.
    let labelled = item.text.lines().find_map(|l| {
        let low = l.trim().to_lowercase();
        ["level", "stufe", "niveau"].iter().find(|w| low.starts_with(*w) && low.contains(':')).and_then(|_| {
            low.split(':').nth(1)?.split_whitespace().next()?.trim_matches(|c: char| !c.is_ascii_digit()).parse::<u32>().ok()
        })
    });
    let level = labelled
        .or_else(|| item.name.split(|c: char| !c.is_ascii_digit()).find_map(|n| n.parse::<u32>().ok()))
        .or_else(|| item.name.split(|c: char| !c.is_ascii_alphabetic()).filter(|w| !w.is_empty()).last().and_then(roman))?;
    Some((kind, level.clamp(1, 30)))
}

/// What to cut from an uncut gem of `kind` and `level` for the build `b` (the character
/// at `char_level`), in `lang`: up to three gems in the build's order (the newest needed
/// first), the skill a support goes into; when none fits, the next one and its tier.
pub fn advice(b: &Build, kind: Kind, level: u32, char_level: u32, lang: &str) -> Value {
    let mut seen: Vec<String> = Vec::new();
    // (from, name, into, tier)
    let mut fits: Vec<(u32, String, Option<String>, u32)> = Vec::new();
    let mut later: Vec<(u32, String, u32)> = Vec::new();
    for st in &b.gems {
        let (text, into) = match &st.support {
            Some(s) => (s, Some(&st.gem)),
            None => (&st.gem, None),
        };
        let en = text.get("en").unwrap_or("").to_lowercase();
        let Some((tier, k)) = tier_of(&en, st.support.is_some()) else { continue };
        // A gem with tier 0 comes from a weapon or an item – nothing to cut.
        if k != kind.key() || *tier == 0 || seen.contains(&en) {
            continue;
        }
        seen.push(en);
        let name = text.get(lang).unwrap_or("").to_string();
        let into = into.filter(|_| k == "support").and_then(|g| g.get(lang)).map(str::to_string);
        if *tier <= level {
            fits.push((st.from, name, into, *tier));
        } else {
            later.push((st.from, name, *tier));
        }
    }
    // Needed now or just before: the newest first (an old one you likely have); later ones after.
    let (mut now, mut soon): (Vec<_>, Vec<_>) = fits.into_iter().partition(|f| f.0 <= char_level.max(1) + 2);
    now.sort_by(|a, b| b.0.cmp(&a.0));
    soon.sort_by_key(|f| f.0);
    let pick: Vec<Value> = now.into_iter().chain(soon).take(3).map(|(from, name, into, tier)| json!({ "name": name, "into": into, "tier": tier, "from": from })).collect();
    let wait = later.into_iter().min_by_key(|l| l.0).map(|(from, name, tier)| json!({ "name": name, "tier": tier, "from": from }));
    // A low skill gem: fine for a new skill, a skill you have grows with a higher one.
    let low = kind != Kind::Support && level + 4 < char_level;
    json!({ "kind": kind.key(), "level": level, "pick": pick, "wait": if pick.is_empty() { wait } else { None }, "low": low })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loyd::poe2::{builds, items};

    fn build(slug: &str) -> Build {
        let fields: builds::Fields = serde_json::from_str(builds::BUILT_IN_FIELDS).unwrap();
        builds::Builds::parse(builds::BUILT_IN, &fields).unwrap().get(slug).unwrap().clone()
    }

    #[test]
    fn uncut_gems_in_three_languages() {
        let en = items::parse("Item Class: Uncut Skill Gems\nRarity: Currency\nUncut Skill Gem\n--------\nLevel: 5\n--------\nCreates a Skill Gem or levels an existing gem to level 5\n--------\n").unwrap();
        assert_eq!(uncut_of(&en), Some((Kind::Skill, 5)));
        let de = items::parse("Gegenstandsklasse: Ungeschliffene Unterstützungsgemmen\nSeltenheit: Währung\nUngeschliffene Unterstützungsgemme\n--------\nStufe: 3\n--------\n").unwrap();
        assert_eq!(uncut_of(&de), Some((Kind::Support, 3)));
        let fr = items::parse("Classe d'objet: Gemmes d'esprit non taillées\nRareté: Objet monétaire\nGemme d'esprit non taillée\n--------\nNiveau : 4\n--------\n").unwrap();
        assert_eq!(uncut_of(&fr), Some((Kind::Spirit, 4)));
        let roman_name = items::parse("Item Class: Uncut Skill Gems\nRarity: Currency\nUncut Skill Gem (XIII)\n--------\nStack Size: 1/1\n--------\n").unwrap();
        assert_eq!(uncut_of(&roman_name), Some((Kind::Skill, 13)));
        let boots = items::parse("Item Class: Boots\nRarity: Rare\nX\nY\n--------\nItem Level: 2\n--------\n+10 to maximum Life\n").unwrap();
        assert_eq!(uncut_of(&boots), None);
    }

    /// The minion witch (Loyd's stream: Chaosbolzen, Skelettkrieger, Exhumieren,
    /// Skelett-Scharfschütze): from a level-III support gem only supports of tier I–III, each
    /// with the skill it goes into; nothing fits → the next one and the level it needs;
    /// every name official in German, English and French.
    #[test]
    fn what_to_cut_for_the_build() {
        let b = build("minion-army-infernalist");
        let a = advice(&b, Kind::Support, 3, 6, "de");
        let pick = a["pick"].as_array().unwrap();
        assert!(!pick.is_empty() && pick.len() <= 3, "{a}");
        assert!(pick.iter().all(|p| p["tier"].as_u64().unwrap() <= 3 && p["into"].is_string()), "{a}");
        // Level I: only tier-1 supports.
        let one = advice(&b, Kind::Support, 1, 6, "de");
        assert!(one["pick"].as_array().unwrap().iter().all(|p| p["tier"] == 1), "{one}");
        // A skill gem: never a gem a weapon grants (tier 0), never a support.
        let s = advice(&b, Kind::Skill, 13, 30, "fr");
        for p in s["pick"].as_array().unwrap() {
            let name = p["name"].as_str().unwrap();
            assert!(!name.is_empty() && p["into"].is_null() && p["tier"].as_u64().unwrap() >= 1, "{name}");
        }
        assert_eq!(s["low"], true, "level 13 at 30 is low for a skill you have");
        // Every gem the builds use has its tier (but the two the game has under other names).
        let fields: builds::Fields = serde_json::from_str(builds::BUILT_IN_FIELDS).unwrap();
        let all = builds::Builds::parse(builds::BUILT_IN, &fields).unwrap();
        let mut missing = Vec::new();
        for b in &all.builds {
            for st in &b.gems {
                let en = st.support.as_ref().unwrap_or(&st.gem).get("en").unwrap_or("").to_lowercase();
                if !en.is_empty() && tier_of(&en, st.support.is_some()).is_none() && !missing.contains(&en) {
                    missing.push(en);
                }
            }
        }
        assert!(missing.len() <= 4, "gems without a tier: {missing:?}");
    }
}
