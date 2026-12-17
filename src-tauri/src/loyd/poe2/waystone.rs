//! Wegstein-Check: a waystone (or a tablet) copied with Ctrl+C / the side
//! button: its modifiers in plain words, rated for the build chosen
//! ("⚠️ Gefährlich für dich", "Vorsicht", "✅ Sicher für deinen Build"), and
//! what it gives (quantity, rarity, pack size, more waystones).
//!
//! The modifiers are known by GGG's own stat ids (trade site data): the same
//! modifier in German, English and French. One key press, one check.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::{Value, json};

use super::items::{Item, norm};

/// A modifier worth a word: GGG's stat id, our key, how bad (3 very, 2, 1
/// a little), and which builds it only troubles ("attack", "armour",
/// "evasion"; empty: everyone).
const DANGER: [(&str, &str, u8, &str); 46] = [
    ("4181072906", "recovery", 3, ""),
    ("1898978455", "pen", 3, ""),
    ("436406826", "marked", 3, ""),
    ("558910024", "curseEW", 3, ""),
    ("554690751", "curseEW", 3, ""),
    ("3093465148", "penOne", 2, ""),
    ("1138708335", "penOne", 2, ""),
    ("3588388638", "penOne", 2, ""),
    ("92381065", "extraEle", 2, ""),
    ("211727", "extraEle", 2, ""),
    ("512071314", "extraEle", 2, ""),
    ("2200661314", "extraChaos", 2, ""),
    ("3909654181", "speed", 2, ""),
    ("57326096", "crit", 2, ""),
    ("2753083623", "crit", 2, ""),
    ("2326202293", "curseTC", 2, ""),
    ("1629357380", "curseTC", 2, ""),
    ("4103440490", "curseEnf", 2, ""),
    ("2029171424", "curseEnf", 2, ""),
    ("1309819744", "projectiles", 2, ""),
    ("2506820610", "ailments", 1, ""),
    ("95221307", "ailments", 1, ""),
    ("2539290279", "armoured", 2, "attack"),
    ("2570249991", "evasive", 2, "attack"),
    ("3906866585", "monsterDef", 1, ""),
    ("1879340377", "breakArmour", 2, "armour"),
    ("1588049749", "accuracy", 2, "evasion"),
    ("2549889921", "flask", 1, ""),
    ("337935900", "critRes", 1, ""),
    ("133340941", "ground", 1, ""),
    // 2.1.54 (A3): map modifiers of 1.0 (GGG's trade data, 17.12.2026) that were missing. 1.0.0b/c
    // changed no map modifier (patch notes; only Blood Marked of the Conquerors 1 → 30 %).
    ("2408625104", "noDamage", 3, ""),
    ("2065500219", "effect", 2, ""),
    ("1751584857", "vines", 2, ""),
    ("1708461270", "aoe", 1, ""),
    ("3222482040", "charges", 1, ""),
    ("2550456553", "rareMods", 1, ""),
    ("1458461453", "bossMods", 1, ""),
    ("2887760183", "monsterDef", 1, ""),
    ("349586058", "ground", 1, ""),
    ("3477720557", "ground", 1, ""),
    ("3190283174", "ground", 1, ""),
    ("1984618452", "ailments", 1, ""),
    ("3998863698", "ailments", 1, ""),
    ("2508044078", "ailments", 1, ""),
    ("3877264671", "ailments", 1, ""),
    ("3732878551", "rareMods", 1, ""),
];

const STATS: &str = include_str!("../../../../src/data/poe2/trade-stats.json");

/// Normalized official text (any language) → index in DANGER.
fn index() -> &'static HashMap<String, usize> {
    static I: OnceLock<HashMap<String, usize>> = OnceLock::new();
    I.get_or_init(|| {
        let v: Value = serde_json::from_str(STATS).unwrap_or_default();
        let mut m = HashMap::new();
        for lang in ["en", "de", "fr"] {
            for row in v[lang].as_array().into_iter().flatten() {
                let (Some(id), Some(text)) = (row.get(1).and_then(Value::as_str), row.get(2).and_then(Value::as_str)) else { continue };
                if let Some(i) = DANGER.iter().position(|(d, ..)| *d == id) {
                    m.insert(norm(text), i);
                    // A text over two lines ("… for # seconds" / "after
                    // killing …"): its first line is enough to know it.
                    if let Some((first, _)) = text.split_once('\n') {
                        m.entry(norm(first)).or_insert(i);
                    }
                }
            }
        }
        // The other grounds read like the ignited one.
        for (text, i) in [("area has patches of chilled ground", 29), ("area has patches of shocked ground", 29)] {
            m.entry(text.to_string()).or_insert(i);
        }
        m
    })
}

/// A waystone or tablet, by its class or base (any language).
pub fn is_waystone(item: &Item) -> bool {
    has_word(item, &["waystone", "wegstein", "de passage"]) || is_tablet(item)
}

/// A tablet (Precursor Tablet): it makes maps around it richer, no danger.
pub fn is_tablet(item: &Item) -> bool {
    has_word(item, &["tablet", "tafel", "tablette"])
}

fn has_word(item: &Item, words: &[&str]) -> bool {
    let c = item.class.to_lowercase();
    let b = item.base.as_deref().unwrap_or(&item.name).to_lowercase();
    words.iter().any(|w| c.contains(w) || b.contains(w))
}

/// What the waystone gives: its "label: +x%" lines (quantity, rarity, pack
/// size, more waystones) and its tier, from the copied text.
fn rewards(text: &str) -> Value {
    let mut out = serde_json::Map::new();
    for line in text.lines() {
        let Some((label, value)) = line.split_once(':') else { continue };
        let l = label.trim().to_lowercase();
        let num: String = value.chars().filter(|c| c.is_ascii_digit()).collect();
        let Ok(n) = num.parse::<u32>() else { continue };
        // The item's own level is not the waystone's tier.
        if l.contains("item level") || l.contains("gegenstandsstufe") || l.contains("niveau de l") || l.contains("niveau d'objet") {
            continue;
        }
        let key = if l.contains("quantit") || l.contains("menge") {
            "quantity"
        } else if l.contains("rarit") || l.contains("raret") || l.contains("seltenheit") {
            "rarity"
        } else if l.contains("pack") || l.contains("gruppe") || l.contains("rudel") || l.contains("groupe") {
            "pack"
        } else if (l.contains("waystone") || l.contains("wegstein") || l.contains("pierre")) && (l.contains("chance") || l.contains("drop")) {
            "waystones"
        } else if l.contains("tier") || l.contains("stufe") || l.contains("palier") {
            "tier"
        } else {
            continue;
        };
        out.entry(key).or_insert(json!(n));
    }
    Value::Object(out)
}

/// A made-up waystone for "Beispiel zeigen" (Was kann die App?), in the
/// app's language, its modifiers in GGG's own words.
pub fn example(lang: &str) -> String {
    let v: Value = serde_json::from_str(STATS).unwrap_or_default();
    let l = if ["de", "fr"].contains(&lang) { lang } else { "en" };
    let text = |id: &str, n: &str| v[l].as_array().and_then(|a| a.iter().find(|r| r[1] == id)).and_then(|r| r[2].as_str()).unwrap_or("").replace('#', n);
    let mods = [text("4181072906", "40"), text("2539290279", ""), text("2753083623", "30")].join("
");
    match l {
        "de" => format!("Gegenstandsklasse: Wegsteine
Seltenheit: Selten
Düsterer Pfad
Wegstein (Stufe 12)
--------
Wegsteinstufe: 12
Gegenstandsmenge: +38% (augmentiert)
Gegenstandsseltenheit: +22% (augmentiert)
Monstergruppengröße: +14% (augmentiert)
--------
Gegenstandsstufe: 75
--------
{mods}
"),
        "fr" => format!("Classe d'objet: Pierres de passage
Rareté: Rare
Sentier lugubre
Pierre de passage (Palier 12)
--------
Palier de la pierre de passage: 12
Quantité d'objets: +38% (augmenté)
Rareté des objets: +22% (augmenté)
Taille des groupes de monstres: +14% (augmenté)
--------
Niveau de l'objet: 75
--------
{mods}
"),
        _ => format!("Item Class: Waystones
Rarity: Rare
Gloom Path
Waystone (Tier 12)
--------
Waystone Tier: 12
Item Quantity: +38% (augmented)
Item Rarity: +22% (augmented)
Monster Pack Size: +14% (augmented)
--------
Item Level: 75
--------
{mods}
"),
    }
}

/// The check for the build that wants `want` (tags as builds.rs; empty: no
/// build): each worrying modifier with its key and how bad, the verdict
/// ("danger", "careful", "safe"), what it gives.
pub fn check(item: &Item, want: &[String]) -> Value {
    let attack = want.iter().any(|w| w == "attack" || w == "melee" || w == "projectile");
    let no_build = want.is_empty();
    let mut found: Vec<(u8, Value)> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    // Every line of the text: some modifiers have no number ("Monsters are
    // Armoured"), so the item's own number lines are not enough.
    for line in item.text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let Some(&i) = index().get(&norm(line)) else { continue };
        let (_, key, sev, only) = DANGER[i];
        let fits = match only {
            "" => true,
            "attack" => attack || no_build,
            t => want.iter().any(|w| w == t) || no_build,
        };
        if !fits {
            continue;
        }
        seen.push(norm(line));
        // Without a build a build-only danger counts a little.
        let sev = if !only.is_empty() && no_build { 1 } else { sev };
        found.push((sev, json!({ "line": line, "key": key, "sev": sev })));
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    let top = found.first().map_or(0, |f| f.0);
    let verdict = match top {
        3 => "danger",
        2 => "careful",
        _ => "safe",
    };
    // The other modifiers, as written (shown plain under the dangerous ones).
    let other: Vec<&String> = item.mods.iter().filter(|m| !seen.contains(&norm(m))).filter(|m| !m.contains(':')).collect();
    json!({
        "verdict": verdict,
        "mods": found.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
        "other": other,
        "rewards": rewards(&item.text),
        "build": !no_build,
        "tablet": is_tablet(item),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loyd::poe2::items::parse;

    #[test]
    fn waystones_rated_for_the_build() {
        let en = "Item Class: Waystones\nRarity: Rare\nGloom Path\nWaystone (Tier 12)\n--------\nWaystone Tier: 12\nItem Quantity: +38% (augmented)\nItem Rarity: +22% (augmented)\nMonster Pack Size: +14% (augmented)\nWaystone Drop Chance: +40% (augmented)\n--------\nItem Level: 75\n--------\nPlayers have 40% less Recovery Rate of Life and Energy Shield\nMonsters are Armoured\nMonsters have 30% increased Critical Hit Chance\n";
        let w = parse(en).unwrap();
        assert!(is_waystone(&w));
        let caster = check(&w, &["es".into(), "spell".into()]);
        assert_eq!(caster["verdict"], "danger", "{caster}");
        assert!(caster["mods"].as_array().unwrap().iter().all(|m| m["key"] != "armoured"), "armoured monsters do not trouble a caster");
        assert_eq!(caster["rewards"]["quantity"], 38);
        assert_eq!(caster["rewards"]["tier"], 12);
        let melee = check(&w, &["armour".into(), "melee".into(), "attack".into()]);
        assert!(melee["mods"].as_array().unwrap().iter().any(|m| m["key"] == "armoured"));
        // German: the same modifier, by GGG's German text.
        let v: Value = serde_json::from_str(STATS).unwrap();
        let de_text = v["de"].as_array().unwrap().iter().find(|r| r[1] == "4181072906").map(|r| r[2].as_str().unwrap().replace('#', "40")).unwrap();
        let de = format!("Gegenstandsklasse: Wegsteine\nSeltenheit: Magisch\nWegstein (Stufe 5)\n--------\nGegenstandsstufe: 70\n--------\n{de_text}\n");
        let d = parse(&de).unwrap();
        assert!(is_waystone(&d));
        assert_eq!(check(&d, &[])["verdict"], "danger", "{de_text}");
        // A plain one: safe.
        let plain = parse("Item Class: Waystones\nRarity: Normal\nWaystone (Tier 3)\n--------\nItem Level: 70\n").unwrap();
        assert_eq!(check(&plain, &[])["verdict"], "safe");
        // Marked for Death: GGG writes it over two lines.
        let marked = parse("Item Class: Waystones
Rarity: Magic
Waystone (Tier 9)
--------
Item Level: 74
--------
Players are Marked for Death for 10 seconds
after killing a Rare or Unique monster
").unwrap();
        assert_eq!(check(&marked, &[])["verdict"], "danger");
        let tab = parse("Item Class: Tablet
Rarity: Magic
Precursor Tablet
--------
Item Level: 70
--------
10% increased Quantity of Items found in your Maps
").unwrap();
        assert!(is_waystone(&tab) && check(&tab, &[])["tablet"] == true);
        // The examples (Was kann die App?) in all three languages: dangerous,
        // tier 12 (not the item level), with what they give.
        for lang in ["de", "en", "fr"] {
            let e = parse(&example(lang)).unwrap_or_else(|| panic!("{lang}"));
            assert!(is_waystone(&e), "{lang}");
            let c = check(&e, &[]);
            assert_eq!((c["verdict"].as_str(), c["rewards"]["tier"].as_u64(), c["rewards"]["rarity"].as_u64()), (Some("danger"), Some(12), Some(22)), "{lang}: {c}");
        }
        assert!(!is_waystone(&parse("Item Class: Boots\nRarity: Rare\nX\nLaced Boots\n--------\nItem Level: 7\n").unwrap()));
    }

    /// 2.1.54 (A3): every map modifier of the list is in GGG's 1.0 data in DE/EN/FR, and the new ones are
    /// found: „no damage for 3 out of every 10 seconds“ is very dangerous; vines, effectiveness warn.
    #[test]
    fn danger_list_matches_the_1_0_data() {
        let v: Value = serde_json::from_str(STATS).unwrap();
        for (id, key, ..) in DANGER {
            for lang in ["en", "de", "fr"] {
                assert!(v[lang].as_array().unwrap().iter().any(|r| r[1] == id), "{id} {key} {lang}: not in GGG's data");
            }
        }
        let text = |lang: &str, id: &str, n: &str| v[lang].as_array().unwrap().iter().find(|r| r[1] == id).map(|r| r[2].as_str().unwrap().replace('#', n)).unwrap();
        for lang in ["en", "de", "fr"] {
            let head = match lang { "de" => "Gegenstandsklasse: Wegsteine\nSeltenheit: Magisch\nWegstein (Stufe 14)\n--------\nGegenstandsstufe: 79\n--------\n", "fr" => "Classe d'objet: Pierres de passage\nRareté: Magique\nPierre de passage (Palier 14)\n--------\nNiveau de l'objet: 79\n--------\n", _ => "Item Class: Waystones\nRarity: Magic\nWaystone (Tier 14)\n--------\nItem Level: 79\n--------\n" };
            let w = parse(&format!("{head}{}\n{}\n", text(lang, "2408625104", ""), text(lang, "1751584857", "2"))).unwrap();
            let c = check(&w, &[]);
            let keys: Vec<&str> = c["mods"].as_array().unwrap().iter().filter_map(|m| m["key"].as_str()).collect();
            assert!(c["verdict"] == "danger" && keys.contains(&"noDamage") && keys.contains(&"vines"), "{lang}: {c}");
        }
    }
}
