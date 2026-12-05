//! Crafting-Coach (2.1.31): one line in the item check, "Was kannst du damit
//! machen?", with the basic currency for the item's state, by GGG's official
//! names (trade site data, in the game's language). Only what every orb
//! surely does (normal → magic → rare, one more modifier, one swapped);
//! nothing about chances or prices. Settings: "Crafting-Tipps" (on unless
//! "false").
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::sync::OnceLock;

use serde_json::{Value, json};

use super::items::{Item, Rarity};

pub const KEY: &str = "loyd.poe2.craft";
const STATIC: &str = include_str!("../../../../src/data/poe2/trade-static.json");

/// The official name of a currency (trade site id) in `lang`, else English.
pub fn name(id: &str, lang: &str) -> String {
    static V: OnceLock<Value> = OnceLock::new();
    let v = V.get_or_init(|| serde_json::from_str(STATIC).unwrap_or_default());
    let find = |l: &str| v[l].as_object().and_then(|m| m.iter().find(|(_, x)| x.as_str() == Some(id)).map(|(n, _)| n.clone()));
    find(lang).or_else(|| find("en")).unwrap_or_else(|| id.to_string())
}

/// Explicit modifiers: the item's lines without a tag in brackets at the end
/// ("(implicit)", "(rune)", "(enchant)", any language).
pub fn explicit_count(item: &Item) -> usize {
    item.mods
        .iter()
        .filter(|m| {
            let t = m.trim_end();
            !(t.ends_with(')') && t.rfind('(').is_some_and(|i| t[i + 1..t.len() - 1].chars().all(|c| c.is_alphabetic() || c == ' ' || c == '-')))
        })
        .count()
}

/// What can be done with it now: [{id, name, what}] (`what`: a key for the
/// page's words), or "corrupted"; None for anything not gear (or not known).
pub fn advice(item: &Item) -> Option<Value> {
    if !item.wearable() || item.unidentified {
        return None;
    }
    if item.corrupted {
        return Some(json!({ "corrupted": true, "tips": [] }));
    }
    let n = explicit_count(item);
    let tips: Vec<(&str, &str)> = match item.rarity {
        Rarity::Normal => vec![("transmute", "toMagic"), ("alch", "toRare4")],
        Rarity::Magic if n <= 1 => vec![("aug", "addOne"), ("regal", "toRare")],
        Rarity::Magic => vec![("regal", "toRare")],
        Rarity::Rare if n < 6 => vec![("exalted", "addOne"), ("chaos", "swapOne")],
        Rarity::Rare => vec![("chaos", "swapOne"), ("divine", "reroll")],
        Rarity::Unique => vec![("divine", "reroll")],
        _ => return None,
    };
    let lang = item.lang.as_str();
    Some(json!({
        "corrupted": false,
        "mods": n,
        "full": item.rarity == Rarity::Rare && n >= 6,
        "tips": tips.iter().map(|(id, what)| json!({ "id": id, "name": name(id, lang), "what": what })).collect::<Vec<_>>(),
    }))
}

/// Made-up magic boots for "Beispiel zeigen", in the app's language.
pub fn example(lang: &str) -> &'static str {
    match lang {
        "de" => "Gegenstandsklasse: Stiefel
Seltenheit: Magisch
Geschnürte Stiefel des Läufers
--------
Ausweichwert: 40
--------
Gegenstandsstufe: 30
--------
20% erhöhte Bewegungsgeschwindigkeit
",
        "fr" => "Classe d'objet: Bottes
Rareté: Magique
Bottes lacées du coureur
--------
Évasion: 40
--------
Niveau de l'objet: 30
--------
20% d'Augmentation de la Vitesse de déplacement
",
        _ => "Item Class: Boots
Rarity: Magic
Runner's Laced Boots
--------
Evasion Rating: 40
--------
Item Level: 30
--------
20% increased Movement Speed
",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loyd::poe2::items::parse;

    #[test]
    fn currency_for_the_item_state() {
        assert_eq!(name("exalted", "de"), "Erhabene Sphäre");
        assert_eq!(name("regal", "fr"), "Orbe royal");
        assert_eq!(name("chaos", "xx"), "Chaos Orb");
        let magic = parse("Item Class: Boots\nRarity: Magic\nRunner's Laced Boots\n--------\nItem Level: 20\n--------\n+10 to Strength (implicit)\n--------\n15% increased Movement Speed\n").unwrap();
        assert_eq!(explicit_count(&magic), 1, "the implicit is not counted");
        let a = advice(&magic).unwrap();
        assert_eq!(a["tips"][0]["id"], "aug");
        let rare = parse("Item Class: Rings\nRarity: Rare\nX\nIron Ring\n--------\nItem Level: 50\n--------\n+20 to maximum Life\n+12% to Fire Resistance\n+10% to Cold Resistance\n+8 to Strength\n+9 to Dexterity\n+7 to Intelligence\n").unwrap();
        let r = advice(&rare).unwrap();
        assert_eq!((r["full"].as_bool(), r["tips"][0]["id"].as_str()), (Some(true), Some("chaos")));
        let corrupt = parse("Item Class: Rings\nRarity: Rare\nX\nIron Ring\n--------\nItem Level: 50\n--------\n+20 to maximum Life\n--------\nCorrupted\n").unwrap();
        assert_eq!(advice(&corrupt).unwrap()["corrupted"], true);
        for lang in ["de", "en", "fr"] {
            let e = parse(example(lang)).unwrap_or_else(|| panic!("{lang}"));
            assert_eq!(advice(&e).unwrap()["tips"][0]["id"], "aug", "{lang}");
        }
        assert!(advice(&parse("Item Class: Stackable Currency\nRarity: Currency\nChaos Orb\n--------\nStack Size: 1/20\n").unwrap()).is_none());
    }
}
