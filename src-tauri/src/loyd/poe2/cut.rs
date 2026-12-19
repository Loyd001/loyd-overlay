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
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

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
/// 2.1.40 (PoE2 1.0): found by the old or the new name (gems10.rs); from the launch on with the
/// tier the patch notes give.
pub fn tier_of(en: &str, support: bool) -> Option<(u32, &'static str)> {
    let (gems, sups) = tiers();
    // 2.1.46: by every name the game data may have it under (gems10::candidates).
    super::gems10::candidates(en)
        .into_iter()
        .map(|n| n.to_lowercase())
        .find_map(|key| {
            let (t, k) = if support { sups.get(&key).or_else(|| gems.get(&key)) } else { gems.get(&key) }?;
            Some((super::gems10::tier(&key, crate::clock::now_ms()).unwrap_or(*t), k.as_str()))
        })
        // 2.1.52: else the tier loyd.gg gives in builds.json (a gem newer than the app's data).
        .or_else(|| {
            let g = super::builds::live_gem(en, support).or_else(|| if support { super::builds::live_gem(en, false) } else { None })?;
            Some((g.tier?, g.kind))
        })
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
    // 2.1.39 (TEST-37, the German game: "Ungeschnittene Fertigkeitengemme (Stufe 2)").
    if !["uncut", "ungeschnitten", "ungeschliffen", "non taill", "non-taill", "brut"].iter().any(|w| what.contains(w)) {
        return None;
    }
    let kind = if ["support", "unterstützung", "soutien"].iter().any(|w| what.contains(w)) {
        Kind::Support
    // TEST-38: the German game says "Wille-Gemme" (GGG's trade list), not "Willensgemme".
    } else if ["spirit", "wille", "esprit"].iter().any(|w| what.contains(w)) {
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
        // 2.1.47: never advise cutting a support that cannot be socketed into its skill in 1.0.
        if b.not_to_cut(st) && st.support.as_ref().is_some_and(|s| !super::gems10::removed(s.get("en").unwrap_or(""))) {
            continue;
        }
        let (text, into) = match &st.support {
            Some(s) => (s, Some(&st.gem)),
            None => (&st.gem, None),
        };
        let en = text.get("en").unwrap_or("").to_lowercase();
        let Some((tier, k)) = tier_of(&en, st.support.is_some()) else { continue };
        // A gem with tier 0 comes from a weapon or an item – nothing to cut.
        if k != kind.key() || tier == 0 || seen.contains(&en) {
            continue;
        }
        seen.push(en);
        // 2.1.40: a gem renamed or removed in 1.0 is marked, not hidden (gems10.rs).
        let name = super::gems10::shown(text, lang);
        let into = into.filter(|_| k == "support").map(|g| super::gems10::shown(g, lang));
        if tier <= level {
            fits.push((st.from, name, into, tier));
        } else {
            later.push((st.from, name, tier));
        }
    }
    // 2.1.39: an uncut skill gem can also raise a gem you have to its level. The build's main
    // skill (the one with the most supports, needed by now) is the one worth raising; a skill that
    // just became needed (the last three levels) is better cut new.
    let mut main: Option<(usize, String)> = None;
    if kind != Kind::Support {
        for st in b.gems.iter().filter(|s| s.support.is_none() && s.from <= char_level.max(1)) {
            let en = st.gem.get("en").unwrap_or("").to_lowercase();
            // 2.1.39 (TEST-38): only one this gem can raise (its tier up to the gem's level).
            if !tier_of(&en, false).is_some_and(|(t, k)| t >= 1 && t <= level && k == kind.key()) {
                continue;
            }
            let n = b.gems.iter().filter(|s| s.support.is_some() && s.gem.get("en").unwrap_or("").to_lowercase() == en).count();
            if main.as_ref().is_none_or(|(m, _)| n > *m) {
                main = Some((n, super::gems10::shown(&st.gem, lang)));
            }
        }
    }
    let fresh = fits.iter().any(|f| f.0 + 3 > char_level && f.0 <= char_level + 2);
    let mode = match (&main, fresh) {
        (Some(_), false) => "up",
        _ => "new",
    };
    // Needed now or just before: the newest first (an old one you likely have); later ones after.
    let (mut now, mut soon): (Vec<_>, Vec<_>) = fits.into_iter().partition(|f| f.0 <= char_level.max(1) + 2);
    now.sort_by(|a, b| b.0.cmp(&a.0));
    soon.sort_by_key(|f| f.0);
    let pick: Vec<Value> = now.into_iter().chain(soon).take(3).map(|(from, name, into, tier)| json!({ "name": name, "into": into, "tier": tier, "from": from })).collect();
    let wait = later.into_iter().min_by_key(|l| l.0).map(|(from, name, tier)| json!({ "name": name, "tier": tier, "from": from }));
    // A low skill gem: fine for a new skill, a skill you have grows with a higher one.
    let low = kind != Kind::Support && level + 4 < char_level;
    let up = main.map(|(_, name)| json!({ "name": name, "level": level }));
    json!({ "kind": kind.key(), "level": level, "pick": pick, "wait": if pick.is_empty() { wait } else { None }, "low": low, "up": up, "mode": mode })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loyd::poe2::{builds, items};

    fn build(slug: &str) -> Build {
        let fields: builds::Fields = serde_json::from_str(builds::BUILT_IN_FIELDS).unwrap();
        builds::Builds::parse(builds::BUILT_IN, &fields).unwrap().get(slug).unwrap().clone()
    }

    /// 2.2.0l (Loyd, Infernalistin Stufe 28: „Skelett-Scharfschütze … nicht schneidbar“, richtig Stufe 1): a key that
    /// comes twice in Gems.lua counts with its last entry (make-gemmen.cjs). Skeletal Warrior (from a sceptre) and the
    /// Ascendancy's hound stay „nicht schneidbar“.
    #[test]
    fn gem_tiers_from_the_last_entry_of_the_game_data() {
        assert_eq!(tier_of("Skeletal Sniper", false).map(|t| t.0), Some(1));
        assert_eq!(tier_of("Spark", false).map(|t| t.0), Some(1));
        assert_eq!(tier_of("Skeletal Warrior", false).map(|t| t.0), Some(0));
        assert_eq!(tier_of("Summon Infernal Hound", false).map(|t| t.0), Some(0));
        let script = include_str!("../../../../src/loyd/gemmen/make-gemmen.cjs");
        assert!(script.contains("byKey.set(m[1], m[2]);") && script.contains("if (!(key in gems)) gems[key]"), "last entry per key, first key per name");
    }

    /// 2.2.0l: every gem tier of ours is the one loyd.gg reads from the 1.0 game data (gemmen-stufen-1-0.json).
    #[test]
    fn gem_tiers_match_loyd_gg() {
        let ours: serde_json::Value = serde_json::from_str(DATA).unwrap();
        let theirs: serde_json::Value = serde_json::from_str(include_str!("../../../../src/data/poe2/gemmen-stufen-1-0.json")).unwrap();
        let theirs = &theirs["gemmen"];
        let alias = [("Upheaval I", "Upheaval"), ("Mark for Death", "Mark for Death I"), ("Blind I", "Surprise Attack"), ("Blind II", "Blinding Potency"),
            ("Projectile Acceleration I", "Projectile Acceleration"), ("Mark of Siphoning", "Mark of Siphoning I"), ("Mirage Archer", "Projected Mirage"),
            ("Remnant Potency II", "Remnant Resonance"), ("Remnant Potency I", "Remnant Potency"), ("Crescendo III", "Ancestral Crescendo"), ("Pin I", "Pin"),
            ("Galvanic Shards", "Shockburst Shards")];
        let mut checked = 0;
        for sec in ["gemmen", "unterstuetzungen"] {
            for (name, v) in ours[sec].as_object().unwrap() {
                let mut names = super::super::gems10::candidates(name);
                names.extend(alias.iter().filter(|(a, _)| a == name).map(|(_, b)| b.to_string()));
                let Some(t) = names.iter().find_map(|n| theirs.get(n.as_str())) else { continue };
                assert_eq!(v["tier"].as_u64(), t[1].as_u64(), "{name}: ours {v}, loyd.gg {t}");
                checked += 1;
            }
        }
        assert!(checked > 300, "{checked}");
    }

    #[test]
    fn uncut_gems_in_three_languages() {
        // 2.1.39: the last item text is kept only in the test instance's folder.
        assert!(crate::loyd::poe2::is_test_dir(std::path::Path::new("C:/x/AppData/Roaming/gg.loyd.overlay.test")));
        assert!(!crate::loyd::poe2::is_test_dir(std::path::Path::new("C:/x/AppData/Roaming/gg.loyd.overlay")));
        let en = items::parse("Item Class: Uncut Skill Gems\nRarity: Currency\nUncut Skill Gem\n--------\nLevel: 5\n--------\nCreates a Skill Gem or levels an existing gem to level 5\n--------\n").unwrap();
        assert_eq!(uncut_of(&en), Some((Kind::Skill, 5)));
        let de = items::parse("Gegenstandsklasse: Ungeschliffene Unterstützungsgemmen\nSeltenheit: Währung\nUngeschliffene Unterstützungsgemme\n--------\nStufe: 3\n--------\n").unwrap();
        assert_eq!(uncut_of(&de), Some((Kind::Support, 3)));
        let fr = items::parse("Classe d'objet: Gemmes d'esprit non taillées\nRareté: Objet monétaire\nGemme d'esprit non taillée\n--------\nNiveau : 4\n--------\n").unwrap();
        assert_eq!(uncut_of(&fr), Some((Kind::Spirit, 4)));
        // 2.1.54 (A2, PoE2 1.0 „English item names“): German labels, English names – and the other way round.
        for (text, want) in [
            ("Gegenstandsklasse: Währung\nSeltenheit: Währung\nUncut Support Gem (Level 3)\n--------\nErzeugt eine Unterstützungsgemme.\n", (Kind::Support, 3)),
            ("Gegenstandsklasse: Ungeschnittene Fertigkeitengemmen\nSeltenheit: Währung\nUncut Skill Gem\n--------\nStufe: 6\n--------\n", (Kind::Skill, 6)),
            ("Classe d'objet: Objets monétaires\nRareté: Objet monétaire\nUncut Spirit Gem (Level 4)\n--------\nx\n", (Kind::Spirit, 4)),
            ("Item Class: Currency\nRarity: Currency\nUngeschnittene Wille-Gemme (Stufe 5)\n--------\nx\n", (Kind::Spirit, 5)),
        ] {
            assert_eq!(uncut_of(&items::parse(text).unwrap()), Some(want), "{text}");
        }
        let roman_name = items::parse("Item Class: Uncut Skill Gems\nRarity: Currency\nUncut Skill Gem (XIII)\n--------\nStack Size: 1/1\n--------\n").unwrap();
        assert_eq!(uncut_of(&roman_name), Some((Kind::Skill, 13)));
        // 2.1.39: the German game's real wording (TEST-37 screenshots).
        let de_skill = items::parse("Gegenstandsklasse: Ungeschnittene Fertigkeitengemmen
Seltenheit: Währung
Ungeschnittene Fertigkeitengemme (Stufe 2)
--------
Erzeugt eine Fertigkeitengemme oder stuft eine bestehende Gemme auf Stufe 2 hoch.
--------
Rechtsklicke, um eine Fertigkeitengemme zu schneiden.
").unwrap();
        assert_eq!(uncut_of(&de_skill), Some((Kind::Skill, 2)));
        let de_sup = items::parse("Gegenstandsklasse: Währung
Seltenheit: Währung
Ungeschnittene Unterstützungsgemme (Stufe 1)
--------
Erzeugt eine Unterstützungsgemme.
--------
Rechtsklicke, um eine Unterstützungsgemme zu schneiden.
").unwrap();
        assert_eq!(uncut_of(&de_sup), Some((Kind::Support, 1)));
        let de_spirit = items::parse("Gegenstandsklasse: Währung
Seltenheit: Währung
Ungeschnittene Wille-Gemme (Stufe 4)
--------
Erzeugt eine Wille-Gemme.
").unwrap();
        assert_eq!(uncut_of(&de_spirit), Some((Kind::Spirit, 4)));
        let en_lvl = items::parse("Item Class: Currency
Rarity: Currency
Uncut Skill Gem (Level 7)
--------
Creates a Skill Gem or levels up an existing Skill Gem to level 7
").unwrap();
        assert_eq!(uncut_of(&en_lvl), Some((Kind::Skill, 7)));
        let fr_lvl = items::parse("Classe d'objet: Objets monétaires
Rareté: Objet monétaire
Gemme de soutien non taillée (Niveau 3)
--------
Crée une gemme de soutien.
").unwrap();
        assert_eq!(uncut_of(&fr_lvl), Some((Kind::Support, 3)));
        // The official names (GGG's trade lists DE/EN/FR, 08.12.2026).
        for (name, want) in [
            ("Ungeschnittene Fertigkeitengemme (Stufe 2)", (Kind::Skill, 2)),
            ("Ungeschnittene Unterstützungsgemme (Stufe 1)", (Kind::Support, 1)),
            ("Ungeschnittene Wille-Gemme (Stufe 4)", (Kind::Spirit, 4)),
            ("Uncut Skill Gem (Level 2)", (Kind::Skill, 2)),
            ("Uncut Support Gem (Level 1)", (Kind::Support, 1)),
            ("Uncut Spirit Gem (Level 4)", (Kind::Spirit, 4)),
            ("Gemme d'aptitude brute (Niveau 2)", (Kind::Skill, 2)),
            ("Gemme de soutien brute (Niveau 1)", (Kind::Support, 1)),
            ("Gemme d'esprit brute (Niveau 4)", (Kind::Spirit, 4)),
        ] {
            let it = items::parse(&format!("Item Class: Currency
Rarity: Currency
{name}
--------
x
")).unwrap();
            assert_eq!(uncut_of(&it), Some(want), "{name}");
        }
        // The item window says them so (DE/EN/FR), the level as the game writes it.
        let page = include_str!("item.html");
        for w in ["Ungeschnittene Fertigkeitengemme", "Ungeschnittene Unterstützungsgemme", "Ungeschnittene Wille-Gemme", "(Stufe {n})", "Uncut Skill Gem", "Uncut Support Gem", "Uncut Spirit Gem", "(Level {n})", "Gemme d'aptitude brute", "Gemme de soutien brute", "Gemme d'esprit brute", "(Niveau {n})"] {
            assert!(page.contains(w), "{w}");
        }
        assert!(!page.contains("Fertigkeitsgemme") && !page.contains("Willensgemme"), "not our own words");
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
        // 2.1.39: a skill gem at level 30 – raise the main skill (most supports) rather than cut new.
        assert_eq!(s["mode"], "up", "{s}");
        assert!(s["up"]["name"].as_str().is_some_and(|n| !n.is_empty()) && s["up"]["level"] == 13, "{s}");
        // At level 1 a skill just became needed: cut it new.
        assert_eq!(advice(&b, Kind::Skill, 1, 1, "de")["mode"], "new");
        assert!(advice(&b, Kind::Support, 3, 30, "de")["up"].is_null(), "supports are not raised");
        // 2.1.39 (TEST-38, Loyd: skill gem level 2 at level 6): raise Exhumieren if you have it,
        // else cut it; the others are the build's own (Frostbombe, Vulkan: Akt 1 in builds.json).
        let two = advice(&b, Kind::Skill, 2, 6, "de");
        assert_eq!((two["mode"].as_str(), two["up"]["name"].as_str()), (Some("up"), Some("Exhumieren")), "{two}");
        let names: Vec<&str> = two["pick"].as_array().unwrap().iter().filter_map(|p| p["name"].as_str()).collect();
        assert!(names.contains(&"Exhumieren"), "{names:?}");
        let own: Vec<String> = b.gems.iter().filter_map(|g| g.gem.get("de").map(str::to_string)).collect();
        assert!(names.iter().all(|n| own.iter().any(|o| o == n)), "only the build's own: {names:?}");
        // Never "raise" a gem of a higher tier than the uncut gem's level (Elementare Schwäche: 7).
        for lv in 1..=13 {
            let a = advice(&b, Kind::Skill, lv, 60, "de");
            if let Some(n) = a["up"]["name"].as_str() {
                let g = b.gems.iter().find(|g| g.gem.get("de") == Some(n)).unwrap();
                assert!(tier_of(&g.gem.get("en").unwrap().to_lowercase(), false).unwrap().0 <= lv, "{lv}: {n}");
            }
        }
        // Every gem the builds use has its tier (but the two the game has under other names).
        let fields: builds::Fields = serde_json::from_str(builds::BUILT_IN_FIELDS).unwrap();
        let all = builds::Builds::parse(builds::BUILT_IN, &fields).unwrap();
        let mut missing = Vec::new();
        // 2.1.43: not the previews of 1.0 (their new gems have no tier until the game's 1.0 data: "Stufe folgt").
        for b in all.builds.iter().filter(|b| b.v10 != "vorschau") {
            for st in &b.gems {
                let en = st.support.as_ref().unwrap_or(&st.gem).get("en").unwrap_or("").to_lowercase();
                if !en.is_empty() && tier_of(&en, st.support.is_some()).is_none() && !missing.contains(&en) {
                    missing.push(en);
                }
            }
        }
        assert!(missing.len() <= 4, "gems without a tier: {missing:?}");
    }

    /// 2.1.52: a gem newer than the app's data – loyd.gg gives its game id and tier in builds.json (`spielId`,
    /// `stufe`, `art`): whole in the Build Planner and in Gemmenschneiden without an app update.
    #[test]
    fn a_gem_newer_than_the_apps_data_comes_with_loyd_gg() {
        let mut v: Value = serde_json::from_str(builds::BUILT_IN).unwrap();
        let mut b = v["builds"][0].clone();
        b["slug"] = json!("neu-test-build");
        b["gemmen"] = json!([{ "ab": 1, "neu": [
            { "art": "gemme", "gemme": { "en": "Brand New Strike", "de": "Ganz neuer Schlag", "fr": "Frappe nouvelle", "spielId": "Metadata/Items/Gems/SkillGemBrandNewStrike", "stufe": 3, "art": "fertigkeit" } },
            { "art": "unterstuetzung", "gemme": { "en": "Brand New Strike", "de": "Ganz neuer Schlag", "fr": "Frappe nouvelle" }, "unterstuetzung": { "en": "Brand New Support", "de": "Neue Unterstützung", "fr": "Nouveau soutien", "spielId": "Metadata/Items/Gems/SupportGemBrandNew", "stufe": 2 } } ],
            // 2.2.0: the file's skills come from the sections' groups, as in loyd.gg's files.
            "gruppen": [{ "gemme": { "en": "Brand New Strike", "de": "Ganz neuer Schlag", "fr": "Frappe nouvelle", "spielId": "Metadata/Items/Gems/SkillGemBrandNewStrike", "stufe": 3, "art": "fertigkeit" },
                "unterstuetzungen": [{ "en": "Brand New Support", "de": "Neue Unterstützung", "fr": "Nouveau soutien", "spielId": "Metadata/Items/Gems/SupportGemBrandNew", "stufe": 2 }] }] }]);
        v["builds"].as_array_mut().unwrap().push(b);
        let fields: builds::Fields = serde_json::from_str(builds::BUILT_IN_FIELDS).unwrap();
        let all = builds::Builds::parse(&v.to_string(), &fields).unwrap();
        let nb = all.get("neu-test-build").unwrap();
        let file = super::super::buildfile::build_json(nb, "de").to_string();
        assert!(file.contains("SkillGemBrandNewStrike") && file.contains("SupportGemBrandNew"), "{file}");
        assert_eq!(tier_of("brand new strike", false), Some((3, "skill")));
        assert_eq!(tier_of("brand new support", true), Some((2, "support")));
        // The app's own data comes first (a wrong id from loyd.gg never replaces it).
        assert_eq!(tier_of("arc", false).map(|t| t.1), Some("skill"));
    }

    /// 2.1.52 (Klingenwirbel-Spion, loyd.gg 14.12.: 1.0 gem names the app did not know – „Whirling Blades has
    /// no game id“): for EVERY build of loyd.gg's builds.json (the app carries the live state) no gem stays
    /// unknown – a game id for the game's Build Planner, a tier for Gemmenschneiden, a German name.
    #[test]
    fn no_gem_of_any_build_is_unknown() {
        let raw: Value = serde_json::from_str(builds::BUILT_IN).unwrap();
        let list = raw["builds"].as_array().unwrap();
        assert_eq!(list.len(), 28, "loyd.gg's 28 builds (14.12.)");
        // As the app reads them: a name builds.json gives otherwise than the game (gemmen-namen.json, „Companion“ = Tame Beast).
        let names: Value = serde_json::from_str(builds::GEM_NAMES).unwrap();
        let off = |en: &str| names["namen"][en]["en"].as_str().unwrap_or(en).to_string();
        let mut unknown = Vec::new();
        for b in list {
            let slug = b["slug"].as_str().unwrap();
            for step in b["gemmen"].as_array().into_iter().flatten().flat_map(|s| s["neu"].as_array().cloned().unwrap_or_default()) {
                let support = step["art"] != "gemme";
                let g = if support { &step["unterstuetzung"] } else { &step["gemme"] };
                let en = off(g["en"].as_str().unwrap_or(""));
                let en = en.as_str();
                if en.is_empty() || g["basic"].as_bool() == Some(true) || step["gemme"]["basic"].as_bool() == Some(true) && !support {
                    continue;
                }
                if !super::super::buildfile::known_gem(en) {
                    unknown.push(format!("{slug}: {en} (no game id)"));
                }
                if tier_of(&en.to_lowercase(), support).is_none() && tier_of(&en.to_lowercase(), !support).is_none() {
                    unknown.push(format!("{slug}: {en} (no tier)"));
                }
                if g["de"].as_str().is_none_or(str::is_empty) {
                    unknown.push(format!("{slug}: {en} (no German name)"));
                }
            }
        }
        // 2.1.52 (14.12. 13:40): and every build the app shows – the four previews that are own builds again too.
        let fields: builds::Fields = serde_json::from_str(builds::BUILT_IN_FIELDS).unwrap();
        let shown = builds::Builds::parse(builds::BUILT_IN, &fields).unwrap();
        for s in ["duelist-knight-1-0", "shadow-infiltrator-1-0", "shadow-assassin-1-0", "huntress-ritualist-thorns-1-0"] {
            assert!(shown.get(s).is_some(), "{s} shown again");
        }
        for b in &shown.builds {
            for st in &b.gems {
                for (t, support) in [(Some(&st.gem), false), (st.support.as_ref(), true)] {
                    let Some(t) = t else { continue };
                    let en = off(t.get("en").unwrap_or(""));
                    if en.is_empty() || en.eq_ignore_ascii_case("weapon basic attack") {
                        continue;
                    }
                    if !super::super::buildfile::known_gem(&en) {
                        unknown.push(format!("{}: {en} (no game id)", b.slug));
                    }
                    if tier_of(&en.to_lowercase(), support).is_none() && tier_of(&en.to_lowercase(), !support).is_none() {
                        unknown.push(format!("{}: {en} (no tier)", b.slug));
                    }
                    if t.get("de").is_none_or(str::is_empty) {
                        unknown.push(format!("{}: {en} (no German name)", b.slug));
                    }
                }
            }
        }
        unknown.sort();
        unknown.dedup();
        // Removed by 1.0 and still in loyd.gg's build (PRUEFLISTE-2.1.46.md): never in the game's data.
        unknown.retain(|u| !["Cold Penetration", "Fire Penetration I", "Projectile Acceleration III"].iter().any(|g| u.contains(&format!(": {g} ("))));
        assert!(unknown.is_empty(), "{unknown:#?}");
        // The example of the report: the Spion's Whirling Blades = „Wirbelnde Klingen“.
        let bv = list.iter().find(|b| b["slug"] == "blade-vortex-infiltrator").expect("Klingenwirbel · Spion");
        assert!(bv.to_string().contains("\"de\":\"Wirbelnde Klingen\"") && super::super::buildfile::known_gem("Whirling Blades"));
    }
}
