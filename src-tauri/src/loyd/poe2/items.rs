//! Item-Check: in PoE2, Ctrl+C over an item copies its text (the game's own
//! function). While PoE2 is in front and the clipboard changes to such a
//! text, a small window beside the card says what the item is, explains
//! each property in plain words and gives a simple rating ("einfache
//! Einschätzung": keep / sell / throw away), without a build.
//!
//! Only the clipboard is read, and only then; no key is caught, nothing in
//! the game is touched. A text that is no item is not looked at further;
//! nothing is kept or sent.
//!
//! The properties: `src/data/poe2/item-stats.json`, the official texts of
//! GGG's trade site in English, German and French (numbers as #), our own
//! words to explain them, and how much each counts (w 0..3).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

pub const BUILT_IN: &str = include_str!("../../../../src/data/poe2/item-stats.json");
/// Settings → "Item-Check (Strg+C)": on unless "false".
pub const KEY: &str = "loyd.poe2.itemCheck";

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Entry {
    pub key: String,
    pub w: u8,
    pub texts: std::collections::BTreeMap<String, Vec<String>>,
    pub explain: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SkillLevels {
    pub w: u8,
    pub contains: std::collections::BTreeMap<String, Vec<String>>,
    pub explain: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub entries: Vec<Entry>,
    pub skill_levels: SkillLevels,
    /// Normalized official text → entry index.
    #[serde(skip)]
    index: std::collections::HashMap<String, usize>,
}

impl Stats {
    pub fn parse(text: &str) -> Option<Self> {
        let mut s: Stats = serde_json::from_str(text).ok()?;
        for (i, e) in s.entries.iter().enumerate() {
            for t in e.texts.values().flatten() {
                s.index.insert(norm(t), i);
            }
        }
        (!s.entries.is_empty()).then_some(s)
    }

    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join("poe2-item-stats.json"))
            .ok()
            .and_then(|t| Self::parse(&t))
            .or_else(|| Self::parse(BUILT_IN))
            .unwrap_or_default()
    }

    /// How much a property line counts (0 unknown .. 3).
    pub fn weight(&self, line: &str) -> u8 {
        self.explain(line, "en").map_or(0, |(_, _, w)| w)
    }

    /// The explanation and weight of one property line, in `lang`.
    fn explain(&self, line: &str, lang: &str) -> Option<(String, String, u8)> {
        let n = norm(line);
        if let Some(e) = self.index.get(&n).map(|&i| &self.entries[i]) {
            return Some((e.key.clone(), pick(&e.explain, lang), e.w));
        }
        let sl = &self.skill_levels;
        sl.contains.values().flatten().any(|c| n.contains(c.as_str())).then(|| ("skillLevels".to_string(), pick(&sl.explain, lang), sl.w))
    }
}

fn pick(m: &std::collections::BTreeMap<String, String>, lang: &str) -> String {
    m.get(lang).or_else(|| m.get("de")).cloned().unwrap_or_default()
}

/// A property line as a pattern: numbers → #, no sign, "# %" → "#%", the
/// note in brackets at the end gone ("(implicit)", "(rune)" …), lower case.
pub fn norm(line: &str) -> String {
    let mut s = line.trim().to_string();
    while s.ends_with(')') {
        match s.rfind(" (") {
            Some(i) => s.truncate(i),
            None => break,
        }
    }
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            while chars.peek().is_some_and(|d| d.is_ascii_digit() || *d == '.' || *d == ',') {
                chars.next();
            }
            if out.ends_with('+') || out.ends_with('-') {
                out.pop();
            }
            out.push('#');
        } else if c == '\u{a0}' || c == '\u{202f}' {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    let out = out.replace("+#", "#").replace("# %", "#%");
    out.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
    Unique,
    Currency,
    Gem,
    Other,
}

impl Rarity {
    fn from(v: &str) -> Self {
        match v.trim().to_lowercase().as_str() {
            "normal" => Rarity::Normal,
            "magic" | "magisch" | "magique" => Rarity::Magic,
            "rare" | "selten" => Rarity::Rare,
            "unique" | "einzigartig" => Rarity::Unique,
            "currency" | "währung" | "objet monétaire" => Rarity::Currency,
            "gem" | "gemme" => Rarity::Gem,
            _ => Rarity::Other,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Rarity::Normal => "normal",
            Rarity::Magic => "magic",
            Rarity::Rare => "rare",
            Rarity::Unique => "unique",
            Rarity::Currency => "currency",
            Rarity::Gem => "gem",
            Rarity::Other => "other",
        }
    }
}

/// An item as its copied text says.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub class: String,
    pub rarity: Rarity,
    pub name: String,
    pub base: Option<String>,
    pub level: Option<u32>,
    pub unidentified: bool,
    pub corrupted: bool,
    /// Its property lines (implicit, rune and explicit), as the game wrote them.
    pub mods: Vec<String>,
    /// The game's language, by the text's labels ("en", "de", "fr").
    pub lang: String,
}

const CLASS: [&str; 3] = ["item class", "gegenstandsklasse", "classe d'objet"];
const RARITY: [&str; 3] = ["rarity", "seltenheit", "rareté"];
const ITEM_LEVEL: [&str; 3] = ["item level", "gegenstandsstufe", "niveau de l'objet"];
const UNIDENTIFIED: [&str; 3] = ["unidentified", "nicht identifiziert", "non identifié"];
const CORRUPTED: [&str; 3] = ["corrupted", "verderbt", "corrompu"];

/// "Label: value" with a label of `labels` (any case, NBSP/space before ':').
fn labelled<'a>(line: &'a str, labels: &[&str]) -> Option<&'a str> {
    let (l, v) = line.split_once(':')?;
    let l = l.trim_matches(|c: char| c.is_whitespace() || c == '\u{a0}').to_lowercase();
    labels.contains(&l.as_str()).then(|| v.trim_matches(|c: char| c.is_whitespace() || c == '\u{a0}'))
}

/// The item in a copied text; None for anything else (the clipboard holds
/// many things, only a PoE2 item text is read).
pub fn parse(text: &str) -> Option<Item> {
    if text.len() > 20_000 || !text.contains("--------") {
        return None;
    }
    let sections: Vec<Vec<&str>> = text
        .split("--------")
        .map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).collect())
        .collect();
    let head = sections.first()?;
    let class = labelled(head.first()?, &CLASS)?.to_string();
    let first = head.first()?.split(':').next().unwrap_or("").trim().to_lowercase();
    let lang = match CLASS.iter().position(|c| *c == first) {
        Some(1) => "de",
        Some(2) => "fr",
        _ => "en",
    }
    .to_string();
    let rarity = Rarity::from(head.iter().find_map(|l| labelled(l, &RARITY))?);
    let names: Vec<&str> = head.iter().skip(1).copied().filter(|l| labelled(l, &RARITY).is_none()).collect();
    let name = names.first()?.to_string();
    let base = names.get(1).map(|s| s.to_string());
    let mut level = None;
    let mut unidentified = false;
    let mut corrupted = false;
    let mut after_level = None;
    for (i, sec) in sections.iter().enumerate().skip(1) {
        for l in sec {
            if let Some(v) = labelled(l, &ITEM_LEVEL) {
                level = v.split_whitespace().next().and_then(|n| n.parse().ok());
                after_level = Some(i + 1);
            }
            let low = l.to_lowercase();
            if UNIDENTIFIED.iter().any(|u| low.starts_with(u)) {
                unidentified = true;
            }
            if CORRUPTED.contains(&low.as_str()) {
                corrupted = true;
            }
        }
    }
    // Property lines: after "Item Level", with a number, not "Label: value".
    let mods = after_level
        .map(|from| {
            sections[from.min(sections.len())..]
                .iter()
                .flatten()
                .filter(|l| l.chars().any(|c| c.is_ascii_digit()) && !l.contains(": ") && !l.contains(" : "))
                .map(|l| l.to_string())
                .collect()
        })
        .unwrap_or_default();
    Some(Item { class, rarity, name, base, level, unidentified, corrupted, mods, lang })
}

/// What the window shows, in `lang` (the overlay's language): the item, each
/// property with its explanation, the rating and its reason.
pub fn card_json(item: &Item, stats: &Stats, lang: &str) -> Value {
    let mods: Vec<(String, Option<(String, String, u8)>)> = item.mods.iter().map(|m| (m.clone(), stats.explain(m, lang))).collect();
    let score: f32 = mods.iter().filter_map(|(_, e)| e.as_ref()).map(|(_, _, w)| match w {
        3 => 1.0,
        2 => 0.5,
        _ => 0.0,
    }).sum();
    let best: Vec<String> = mods.iter().filter_map(|(_, e)| e.as_ref()).filter(|(_, _, w)| *w >= 3).map(|(k, _, _)| k.clone()).collect();
    let (verdict, why) = rate(item, score);
    json!({
        "name": item.name,
        "base": item.base,
        "class": item.class,
        "rarity": item.rarity.key(),
        "level": item.level,
        "corrupted": item.corrupted,
        "mods": mods.iter().map(|(line, e)| json!({
            "line": line,
            "explain": e.as_ref().map(|(_, x, _)| x),
            "w": e.as_ref().map(|(_, _, w)| *w),
        })).collect::<Vec<_>>(),
        "verdict": verdict,
        "why": why,
        "valuable": best,
    })
}

/// The simple rating: "keep", "sell", "trash" or "identify", and why (a
/// key the window words in its language).
pub fn rate(item: &Item, score: f32) -> (&'static str, &'static str) {
    if item.unidentified {
        return ("identify", "unidentified");
    }
    match item.rarity {
        Rarity::Currency => ("keep", "currency"),
        Rarity::Gem => ("keep", "gem"),
        Rarity::Unique => ("keep", "unique"),
        Rarity::Other => ("keep", "other"),
        Rarity::Normal => ("trash", "normal"),
        Rarity::Rare if score >= 2.5 => ("keep", "manyGood"),
        Rarity::Magic if score >= 1.5 => ("keep", "manyGood"),
        _ if score >= 1.0 => ("sell", "someGood"),
        _ => ("trash", "littleGood"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats() -> Stats {
        Stats::parse(BUILT_IN).expect("built-in item stats")
    }

    // Item texts as the game copies them (shapes: the game's client strings;
    // property texts: GGG's trade site in each language).
    const BOOTS_EN: &str = "Item Class: Boots\r\nRarity: Rare\r\nDread Trail\r\nLaced Boots\r\n--------\r\nEvasion Rating: 72 (augmented)\r\n--------\r\nRequires: Level 22, 31 Dex\r\n--------\r\nItem Level: 27\r\n--------\r\n+28 to maximum Life\r\n+24% to Cold Resistance\r\n20% increased Movement Speed\r\n+11 to Dexterity\r\n";
    const BOOTS_DE: &str = "Gegenstandsklasse: Stiefel\nSeltenheit: Selten\nGrabes Pfad\nGeschnürte Stiefel\n--------\nAusweichwert: 72 (augmentiert)\n--------\nErfordert: Stufe 22, 31 Ges\n--------\nGegenstandsstufe: 27\n--------\n+28 zu maximalem Leben\n+24% zu Kältewiderstand\n20% erhöhte Bewegungsgeschwindigkeit\n+11 zu Geschick\n";
    const BOOTS_FR: &str = "Classe d'objet: Bottes\nRareté: Rare\nSentier funeste\nBottes lacées\n--------\nÉvasion: 72 (augmenté)\n--------\nPrérequis: Niveau 22, 31 Dex\n--------\nNiveau de l'objet: 27\n--------\n+28 de Vie maximale\n+24% à la Résistance au froid\n20% d'Augmentation de la Vitesse de déplacement\n+11 de Dextérité\n";

    #[test]
    fn the_same_boots_in_three_languages() {
        let s = stats();
        for (text, lang) in [(BOOTS_EN, "en"), (BOOTS_DE, "de"), (BOOTS_FR, "fr")] {
            let item = parse(text).unwrap_or_else(|| panic!("{lang}: an item"));
            assert_eq!((item.rarity, item.level, item.mods.len()), (Rarity::Rare, Some(27), 4), "{lang}: {item:?}");
            let card = card_json(&item, &s, "de");
            let mods = card["mods"].as_array().unwrap();
            assert!(mods.iter().all(|m| m["explain"].is_string()), "{lang}: every line explained: {mods:?}");
            assert!(mods[1]["explain"].as_str().unwrap().contains("75 %"), "cold resistance: aim for 75 %");
            assert_eq!(card["verdict"], "keep", "{lang}: life, resistance, movement speed");
            assert_eq!(card["valuable"], json!(["life", "coldRes", "moveSpeed"]));
        }
        assert_eq!(parse(BOOTS_DE).unwrap().name, "Grabes Pfad");
        assert_eq!(parse(BOOTS_DE).unwrap().base.as_deref(), Some("Geschnürte Stiefel"));
    }

    #[test]
    fn plain_and_poor_items_and_others() {
        let s = stats();
        let magic = "Gegenstandsklasse: Ringe\nSeltenheit: Magisch\nLeuchtender Ring der Stille\n--------\nGegenstandsstufe: 12\n--------\n+6 zu Genauigkeit\n15% erhöhter Lichtradius\n";
        let item = parse(magic).unwrap();
        assert_eq!(item.rarity, Rarity::Magic);
        assert_eq!(card_json(&item, &s, "de")["verdict"], "trash");
        let unid = "Item Class: Body Armours\nRarity: Rare\nVaal Cuirass\n--------\nArmour: 300\n--------\nItem Level: 70\n--------\nUnidentified\n";
        assert_eq!(card_json(&parse(unid).unwrap(), &s, "en")["verdict"], "identify");
        let currency = "Item Class: Stackable Currency\nRarity: Currency\nExalted Orb\n--------\nStack Size: 3/20\n--------\nAugments a Rare item with a new random modifier\n";
        assert_eq!(card_json(&parse(currency).unwrap(), &s, "en")["verdict"], "keep");
        let unique = "Classe d'objet: Bottes\nRareté: Unique\nFoulée du chaos\nBottes en cuir\n--------\nNiveau de l'objet: 40\n--------\n+30% à la Résistance au chaos\n";
        assert_eq!(card_json(&parse(unique).unwrap(), &s, "fr")["why"], "unique");
        let resist_all = "Item Class: Amulets\nRarity: Magic\nAmber Amulet of the Span\n--------\nItem Level: 30\n--------\n+2 to Level of all Spell Skills\n+10% to all Elemental Resistances (implicit)\n";
        let c = card_json(&parse(resist_all).unwrap(), &s, "en");
        assert_eq!(c["valuable"], json!(["skillLevels", "allRes"]));
        assert_eq!(c["verdict"], "keep");
    }

    #[test]
    fn anything_else_on_the_clipboard_is_no_item() {
        assert!(parse("Hallo, wie geht's?").is_none());
        assert!(parse("https://loyd.gg").is_none());
        assert!(parse("Name: x\n--------\ny").is_none());
        assert!(parse("").is_none());
    }

    #[test]
    fn lines_become_patterns() {
        assert_eq!(norm("+24% to Cold Resistance"), "#% to cold resistance");
        assert_eq!(norm("+24 % zu Kältewiderstand (implicit)"), "#% zu kältewiderstand");
        assert_eq!(norm("Adds 3 to 7 Fire Damage"), "adds # to # fire damage");
        assert_eq!(norm("+1.5 Life Regeneration per second"), "# life regeneration per second");
        assert_eq!(norm("#% to Cold Resistance"), "#% to cold resistance");
    }

    #[test]
    fn every_property_explained_in_three_languages() {
        let s = stats();
        for e in &s.entries {
            for l in ["de", "en", "fr"] {
                assert!(e.explain.get(l).is_some_and(|x| !x.is_empty()), "{} {l}", e.key);
                assert!(e.texts.get(l).is_some_and(|x| !x.is_empty()), "{} {l}: official text", e.key);
            }
        }
    }
}
