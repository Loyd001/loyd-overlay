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
    /// What it is about beyond its words ("attack" for weapon damage).
    #[serde(default)]
    pub tags: Vec<String>,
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

/// Words in a line → a short explanation, when no official text fits
/// (first match wins; no match: no explanation).
#[derive(Debug, Clone, Deserialize, Default)]
pub struct Family {
    pub key: String,
    pub w: u8,
    #[serde(rename = "match")]
    pub words: std::collections::BTreeMap<String, Vec<String>>,
    pub explain: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub entries: Vec<Entry>,
    pub skill_levels: SkillLevels,
    #[serde(default)]
    pub families: Vec<Family>,
    /// Tag → words per language (what a line is about, for the build check).
    #[serde(default)]
    pub tag_words: std::collections::BTreeMap<String, serde_json::Value>,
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

    /// How much a property line counts (0 unknown .. 3); official texts only.
    pub fn weight(&self, line: &str) -> u8 {
        self.exact(line, "en").map_or(0, |(_, _, w)| w)
    }

    /// An official text or skill levels: key, explanation in `lang`, weight.
    fn exact(&self, line: &str, lang: &str) -> Option<(String, String, u8)> {
        let n = norm(line);
        if let Some(e) = self.index.get(&n).map(|&i| &self.entries[i]) {
            return Some((e.key.clone(), pick(&e.explain, lang), e.w));
        }
        let sl = &self.skill_levels;
        sl.contains.values().flatten().any(|c| n.contains(c.as_str())).then(|| ("skillLevels".to_string(), pick(&sl.explain, lang), sl.w))
    }

    /// The explanation and weight of one property line (in the game's
    /// language `game`), in `lang`: the official text's, else a family's
    /// by its words; None: nothing fits (no explanation shown, TEST-17).
    pub fn explain(&self, line: &str, game: &str, lang: &str) -> Option<(String, String, u8)> {
        if let Some(x) = self.exact(line, lang) {
            return Some(x);
        }
        let n = norm(line);
        self.families
            .iter()
            .find(|f| f.words.get(game).into_iter().flatten().any(|w| n.contains(w.as_str())))
            .map(|f| (f.key.clone(), pick(&f.explain, lang), f.w))
    }

    /// What a line is about ("life", "es", "spell" …), by its words in the
    /// game's language; a minion line is only about minions.
    pub fn tags(&self, line: &str, game: &str) -> Vec<String> {
        let n = norm(line);
        let mut out: Vec<String> = self.index.get(&n).map(|&i| self.entries[i].tags.clone()).unwrap_or_default();
        for (tag, words) in &self.tag_words {
            let hit = words.get(game).and_then(serde_json::Value::as_array).into_iter().flatten().filter_map(serde_json::Value::as_str).any(|w| n.contains(w));
            if hit && !out.contains(tag) {
                out.push(tag.clone());
            }
        }
        if out.iter().any(|t| t == "minion") {
            out.retain(|t| t == "minion");
        }
        out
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
    /// The attributes it needs ("str", "dex", "int").
    pub needs: Vec<String>,
    /// Its own defence ("armour", "evasion", "es") and how much.
    pub defence: Vec<(String, f64)>,
    /// The text as copied (kept for "Das trage ich").
    pub text: String,
    /// Held in a hand (a weapon by its attacks per second, a shield by its
    /// block, a quiver or focus by its class): two weapon sets (X).
    pub hand: bool,
}

/// A place that comes twice (2.1.31): two rings, or a hand in two weapon sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Twice {
    Ring,
    Set,
}

impl Item {
    /// A piece of gear one wears (the comparison and the build check).
    pub fn wearable(&self) -> bool {
        // A waystone or tablet has a rarity too, but is not worn (2.1.31).
        matches!(self.rarity, Rarity::Normal | Rarity::Magic | Rarity::Rare | Rarity::Unique) && !self.unidentified && !super::waystone::is_waystone(self)
    }

    /// Its place ("Stiefel"): the game's own item class, in its language.
    pub fn slot(&self) -> String {
        self.class.to_lowercase()
    }

    /// Boots, by the game's item class in its language.
    pub fn is_boots(&self) -> bool {
        let c = self.class.to_lowercase();
        c == "boots" || c == "stiefel" || c == "bottes"
    }

    /// Rings (two) or a hand (two weapon sets); None: one place.
    pub fn twice(&self) -> Option<Twice> {
        let c = self.class.to_lowercase();
        if c == "rings" || c == "ringe" || c.contains("anneau") || c == "ring" {
            Some(Twice::Ring)
        } else if self.hand || ["shield", "schild", "bouclier", "buckler", "quiver", "köcher", "carquois", "foci", "focus", "fokus", "foyer"].iter().any(|w| c.contains(w)) || is_weapon_class(&c) {
            Some(Twice::Set)
        } else {
            None
        }
    }

    /// The key a worn piece is kept under: "ringe#2"; a weapon set's hand
    /// "set1:main" / "set1:off" (2.1.35: the whole set, not each weapon class).
    pub fn slot_key(&self, n: u8) -> String {
        match self.twice() {
            Some(Twice::Set) => format!("set{}:{}", n.clamp(1, 2), if self.off_hand() { "off" } else { "main" }),
            Some(Twice::Ring) => format!("{}#{}", self.slot(), n.clamp(1, 2)),
            None => self.slot(),
        }
    }

    /// A shield, quiver or focus: the off hand of a weapon set.
    pub fn off_hand(&self) -> bool {
        let c = self.class.to_lowercase();
        ["shield", "schild", "bouclier", "buckler", "quiver", "köcher", "carquois", "foci", "focus", "fokus", "foyer"].iter().any(|w| c.contains(w))
    }

    /// How many hands a weapon takes (2.1.35): a bow both, but its off hand
    /// holds the quiver.
    pub fn hands(&self) -> Hands {
        let c = self.class.to_lowercase();
        let words: Vec<&str> = c.split(|ch: char| ch.is_whitespace() || ch == '-').collect();
        let any = |list: &[&str]| words.iter().any(|w| list.contains(w));
        if any(&["bow", "bows", "bogen", "bögen", "arc", "arcs"]) {
            Hands::Bow
        } else if c.contains("two hand") || c.contains("zweihand") || c.contains("deux mains")
            || any(&["staff", "staves", "quarterstaff", "quarterstaves", "stab", "stäbe", "kampfstab", "kampfstäbe", "bâton", "bâtons", "crossbow", "crossbows", "armbrust", "armbrüste", "arbalète", "arbalètes"])
        {
            Hands::Two
        } else {
            Hands::One
        }
    }
}

/// A weapon in one hand, in both, or a bow (both, the quiver in the off hand).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hands {
    One,
    Two,
    Bow,
}

impl Item {
}

const CLASS: [&str; 3] = ["item class", "gegenstandsklasse", "classe d'objet"];
const RARITY: [&str; 3] = ["rarity", "seltenheit", "rareté"];
const ITEM_LEVEL: [&str; 3] = ["item level", "gegenstandsstufe", "niveau de l'objet"];
const UNIDENTIFIED: [&str; 3] = ["unidentified", "nicht identifiziert", "non identifié"];
const CORRUPTED: [&str; 3] = ["corrupted", "verderbt", "corrompu"];
const REQUIRES: [&str; 6] = ["requires", "requirements", "erfordert", "anforderungen", "prérequis", "requis"];
const ARMOUR: [&str; 3] = ["armour", "rüstung", "armure"];
const EVASION: [&str; 3] = ["evasion rating", "ausweichwert", "évasion"];
const ES: [&str; 3] = ["energy shield", "energieschild", "bouclier d'énergie"];
const HAND: [&str; 6] = ["attacks per second", "angriffe pro sekunde", "attaques par seconde", "block chance", "blockchance", "chances de blocage"];

/// The attribute a word of the requirements names ("31 Dex", "Stä: 20").
fn attribute(word: &str) -> Option<&'static str> {
    let w = word.trim_matches(|c: char| !c.is_alphabetic()).to_lowercase();
    match w.as_str() {
        "str" | "stä" | "stär" | "stärke" | "strength" | "for" | "force" => Some("str"),
        "dex" | "ges" | "geschick" | "dexterity" | "dextérité" => Some("dex"),
        "int" | "intelligence" | "intelligenz" => Some("int"),
        _ => None,
    }
}

/// The first number in a text ("72 (augmented)" → 72).
fn first_number(v: &str) -> Option<f64> {
    let start = v.find(|c: char| c.is_ascii_digit())?;
    let num: String = v[start..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    num.parse().ok()
}

/// 2.1.34 (TEST-24): a weapon by its item class (DE/EN/FR) – wands, staves and
/// sceptres have no "attacks per second", so a witch's main hand had no
/// weapon sets. Whole words only ("Arc", not "Carquois").
pub fn is_weapon_class(class_lower: &str) -> bool {
    const WORDS: [&str; 50] = [
        "mace", "maces", "sceptre", "sceptres", "staff", "staves", "quarterstaff", "quarterstaves", "bow", "bows", "crossbow", "crossbows",
        "wand", "wands", "spear", "spears", "flail", "flails", "claw", "claws", "dagger", "daggers", "sword", "swords", "axe", "axes",
        "streitkolben", "zepter", "stab", "stäbe", "kampfstab", "kampfstäbe", "bogen", "bögen", "armbrust", "armbrüste", "zauberstab", "zauberstäbe",
        "speer", "speere", "flegel", "klaue", "klauen", "dolch", "dolche", "schwert", "schwerter", "axt", "äxte", "einhandstreitkolben",
    ];
    const FR: [&str; 14] = ["masse", "masses", "bâton", "bâtons", "arc", "arcs", "arbalète", "arbalètes", "baguette", "baguettes", "lance", "lances", "dague", "dagues"];
    const FR2: [&str; 8] = ["fléau", "fléaux", "griffe", "griffes", "épée", "épées", "hache", "haches"];
    let compound = ["einhand", "zweihand"];
    class_lower.split(|c: char| c.is_whitespace() || c == '-').any(|w| {
        let w = compound.iter().find_map(|p| w.strip_prefix(p)).unwrap_or(w);
        WORDS.contains(&w) || FR.contains(&w) || FR2.contains(&w)
    })
}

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
    let mut needs: Vec<String> = Vec::new();
    let mut defence: Vec<(String, f64)> = Vec::new();
    let mut hand = false;
    for (i, sec) in sections.iter().enumerate().skip(1) {
        let req = sec.first().is_some_and(|l| {
            let low = l.to_lowercase();
            REQUIRES.iter().any(|r| low.starts_with(r))
        });
        if req && after_level.is_none() {
            for word in sec.iter().flat_map(|l| l.split([' ', ',', ':'])) {
                if let Some(a) = attribute(word) {
                    if !needs.iter().any(|n| n == a) {
                        needs.push(a.to_string());
                    }
                }
            }
        }
        for l in sec {
            if after_level.is_none() {
                hand |= labelled(l, &HAND).is_some();
                for (key, labels) in [("armour", &ARMOUR), ("evasion", &EVASION), ("es", &ES)] {
                    if let Some(v) = labelled(l, labels).and_then(first_number) {
                        defence.push((key.to_string(), v));
                    }
                }
            }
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
    Some(Item { class, rarity, name, base, level, unidentified, corrupted, mods, lang, needs, defence, text: text.to_string(), hand })
}

/// What the window shows, in `lang` (the overlay's language): the item, each
/// property with its explanation, the rating and its reason.
pub fn card_json(item: &Item, stats: &Stats, lang: &str) -> Value {
    let mods: Vec<(String, Option<(String, String, u8)>)> = item.mods.iter().map(|m| (m.clone(), stats.explain(m, &item.lang, lang))).collect();
    // The rating counts official texts only (a family's words are a guess).
    let exact: Vec<(String, String, u8)> = item.mods.iter().filter_map(|m| stats.exact(m, lang)).collect();
    let score: f32 = exact.iter().map(|(_, _, w)| match w {
        3 => 1.0,
        2 => 0.5,
        _ => 0.0,
    }).sum();
    let best: Vec<String> = exact.iter().filter(|(_, _, w)| *w >= 3).map(|(k, _, _)| k.clone()).collect();
    let (verdict, why) = rate(item, score);
    json!({
        "name": item.name,
        "base": item.base,
        "class": item.class,
        "rarity": item.rarity.key(),
        "level": item.level,
        "corrupted": item.corrupted,
        "wearable": item.wearable(),
        "mods": mods.iter().map(|(line, e)| json!({
            "line": line,
            "explain": e.as_ref().map(|(_, x, _)| x).filter(|x| !x.is_empty()),
            "w": e.as_ref().map(|(_, _, w)| *w),
        })).collect::<Vec<_>>(),
        "verdict": verdict,
        "why": why,
        "valuable": best,
    })
}

// ------------------------------------------------- "Passt zu deinem Build?"

/// 2.1.37b: the resistance a property gives, from its words in the game's three
/// languages: "fire", "cold", "lightning", "chaos", or "all" (all elemental).
pub fn res_kind(line: &str) -> Option<&'static str> {
    let l = line.to_lowercase();
    if !["resist", "widerst", "résist"].iter().any(|w| l.contains(w)) {
        return None;
    }
    let kinds: [(&str, &[&str]); 5] = [
        ("all", &["all elemental", "allen elementar", "alle elementar", "toutes les résistances élémentaires", "résistance à tous les éléments"]),
        ("fire", &["fire", "feuer", "feu"]),
        ("cold", &["cold", "kälte", "froid"]),
        ("lightning", &["lightning", "blitz", "foudre"]),
        ("chaos", &["chaos"]),
    ];
    let found: Vec<&str> = kinds.iter().filter(|(_, ws)| ws.iter().any(|w| l.contains(w))).map(|(k, _)| *k).collect();
    match found.as_slice() {
        ["all", ..] => Some("all"),
        [one] => Some(one),
        _ => None,
    }
}

/// Everyone wants these (not a reason for "passt zu dir" alone).
const FOR_ALL: [&str; 3] = ["life", "res", "move"];

/// The item against what the build wants: "good" (👍), "part" (😐), "bad"
/// (👎), with the tags that speak for and against it. Only wearable items.
pub fn fit(item: &Item, stats: &Stats, want: &[String], not: &[String]) -> Option<Value> {
    if !item.wearable() || want.is_empty() {
        return None;
    }
    let (mut good, mut bad, mut all): (Vec<String>, Vec<String>, Vec<String>) = (vec![], vec![], vec![]);
    let add = |v: &mut Vec<String>, t: &str| {
        if !v.iter().any(|x| x == t) {
            v.push(t.to_string());
        }
    };
    for m in &item.mods {
        let tags = stats.tags(m, &item.lang);
        if let Some(t) = tags.iter().find(|t| not.contains(t)) {
            add(&mut bad, t);
        } else if let Some(t) = tags.iter().find(|t| want.contains(t) && !FOR_ALL.contains(&t.as_str())) {
            add(&mut good, t);
        } else if let Some(t) = tags.iter().find(|t| FOR_ALL.contains(&t.as_str())) {
            // 2.1.37b: which resistance ("Feuerwiderstand hilft", not "Widerstände").
            let t = if t == "res" { res_kind(m).map_or_else(|| t.clone(), |k| format!("res:{k}")) } else { t.clone() };
            add(&mut all, &t);
        }
    }
    for (d, _) in &item.defence {
        if want.contains(d) {
            add(&mut good, d);
        }
    }
    // It needs an attribute the build does not raise (a Str helmet for a witch).
    let raises: Vec<&String> = want.iter().filter(|t| ["str", "dex", "int"].contains(&t.as_str())).collect();
    if !item.needs.is_empty() && !raises.is_empty() && !item.needs.iter().any(|n| raises.contains(&n)) {
        for n in &item.needs {
            // "Stärke" already said: not "Stärke + Stärke-Anforderung".
            if !bad.contains(n) {
                add(&mut bad, &format!("need:{n}"));
            }
        }
    }
    let verdict = match (good.is_empty(), bad.is_empty()) {
        (false, true) => "good",
        (false, false) => "part",
        (true, false) => "bad",
        (true, true) if all.len() >= 2 => "good",
        (true, true) if all.len() == 1 => "part",
        _ => "bad",
    };
    Some(json!({ "verdict": verdict, "good": good, "bad": bad, "all": all }))
}

// ------------------------------------------------------- "Das trage ich"

/// A line's value for comparing: one number, or the middle of "3 to 7".
fn line_value(line: &str) -> f64 {
    let nums: Vec<f64> = line
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter_map(|x| x.trim_matches('.').parse::<f64>().ok())
        .collect();
    match nums.len() {
        0 => 1.0,
        1 => nums[0],
        _ => (nums[0] + nums[1]) / 2.0,
    }
}

/// The new item against the one worn in its place: only what differs, each
/// with its line and up (🟢) or down (🔴), and in all "better", "worse" or
/// "same" (the build's wants count more, its "not" not at all).
pub fn compare(new: &Item, worn: &Item, stats: &Stats, want: &[String], not: &[String], move_first: bool) -> Value {
    type Lines = std::collections::BTreeMap<String, (f64, String)>;
    let lines = |it: &Item| -> Lines {
        let mut m = Lines::new();
        for l in &it.mods {
            let e = m.entry(norm(l)).or_insert((0.0, l.clone()));
            e.0 += line_value(l);
        }
        for (k, v) in &it.defence {
            m.insert(format!("defence:{k}"), (*v, k.clone()));
        }
        m
    };
    let (a, b) = (lines(new), lines(worn));
    let weight = |key: &str, line: &str, it: &Item| -> f64 {
        if let Some(k) = key.strip_prefix("defence:") {
            return if want.iter().any(|w| w == k) { 3.0 } else { 1.0 };
        }
        let tags = stats.tags(line, &it.lang);
        if tags.iter().any(|t| not.contains(t)) {
            return 0.0;
        }
        let w = stats.explain(line, &it.lang, "en").map_or(1, |(_, _, w)| w.max(1)) as f64;
        if tags.iter().any(|t| want.contains(t)) { w * 1.5 } else { w }
    };
    let mut diffs: Vec<(f64, Value)> = Vec::new();
    let mut score = 0.0;
    // How many lines got better or worse (the one-line summary, TEST-18);
    // lines the build does not want do not count.
    let (mut gains, mut losses) = (0u32, 0u32);
    let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    for k in keys {
        let (va, la) = a.get(k).cloned().unwrap_or((0.0, String::new()));
        let (vb, lb) = b.get(k).cloned().unwrap_or((0.0, String::new()));
        let d = va - vb;
        if d.abs() < 1e-9 {
            continue;
        }
        let (line, it) = if la.is_empty() { (&lb, worn) } else { (&la, new) };
        let w = weight(k, line, it);
        if w > 0.0 {
            if d > 0.0 { gains += 1 } else { losses += 1 }
        }
        let share = if va > 0.0 && vb > 0.0 { d / va.max(vb) } else { d.signum() };
        score += w * share;
        let shown = match k.strip_prefix("defence:") {
            Some(def) => json!({ "defence": def, "diff": d.round() }),
            None if va > 0.0 && vb > 0.0 => json!({ "line": la, "was": lb, "diff": (d * 10.0).round() / 10.0 }),
            None => json!({ "line": line, "only": if va > 0.0 { "new" } else { "worn" } }),
        };
        diffs.push((w * share.abs(), json!({ "up": d > 0.0, "shown": shown, "w": w })));
    }
    // The ones that count most first, at most eight.
    diffs.sort_by(|x, y| y.0.total_cmp(&x.0));
    let mut verdict = if score >= 0.8 { "better" } else if score <= -0.8 { "worse" } else { "same" };
    // 2.1.32 (TEST-23): boots in the campaign – more movement speed wins,
    // whatever else is lost ("verlierst 6, gewinnst 2" must not overrule it).
    // + 0.0: an empty sum is -0.0 in Rust ("-0 % statt 10 %", TEST-24).
    let speed = |it: &Item| it.mods.iter().filter(|l| stats.tags(l, &it.lang).iter().any(|t| t == "move")).map(|l| line_value(l)).sum::<f64>() + 0.0;
    let (sn, sw) = (speed(new), speed(worn));
    let boots = move_first && new.is_boots();
    // More: wear them; less: keep yours, whatever else the new ones have.
    let (move_wins, move_loses) = (boots && sn > sw + 0.5, boots && sw > sn + 0.5);
    if move_wins {
        verdict = "better";
        score = score.max(1.0);
    } else if move_loses {
        verdict = "worse";
        score = score.min(-1.0);
    }
    let mv = (move_wins || move_loses).then(|| json!({ "new": sn, "worn": sw, "lost": move_loses }));
    json!({ "verdict": verdict, "gains": gains, "losses": losses, "score": (score * 10.0).round() / 10.0, "move": mv, "diffs": diffs.into_iter().take(8).map(|(_, v)| v).collect::<Vec<_>>() })
}

/// The simple rating: "keep", "sell", "trash" or "identify", and why (a
/// key the window words in its language).
/// 2.1.37b: ONE recommendation that never contradicts the answer on top
/// ("Passt zu deinem Build?") – TEST-29: a piece worn ("Das trägst du gerade")
/// got "Weg damit". From the card (`card_json` plus the build's fit, the worn
/// piece, boots in the campaign) and the price. Returns the recommendation
/// (`v`: wear, keep, keepWorn, keepSpare, trade, sell, trash, identify, or the
/// card's own), the text keys of its head and reason, whether the build's words
/// follow (`fits`), whether the price is said (`price`), and the answer on top
/// (`top`: good, part, bad; null without a build).
pub fn recommend(card: &Value, price: &Value) -> Value {
    let s = |k: &str| card.get(k).and_then(Value::as_str);
    let b = |k: &str| card.get(k).and_then(Value::as_bool).unwrap_or(false);
    let base = s("verdict").unwrap_or("keep");
    let mut top = if b("wearable") && b("hasBuild") { card["fit"]["verdict"].as_str() } else { None };
    let fit = top.unwrap_or("");
    let worn = &card["worn"];
    let same = worn["same"].as_bool().unwrap_or(false);
    let cmp = worn["compare"]["verdict"].as_str();
    let mv = &worn["compare"]["move"];
    let move_gain = mv.is_object() && !mv["lost"].as_bool().unwrap_or(false);
    let move_boots = b("boots") && b("campaign") && card["valuable"].as_array().is_some_and(|v| v.iter().any(|x| x == "moveSpeed"));
    let price_ok = price["state"] == "ok";
    let worth = price_ok && price["worth"].as_bool().unwrap_or(false);
    let unique = s("rarity") == Some("unique");
    let not_worse = cmp != Some("worse");
    // (recommendation, head, reason, the build's words after it, the price in the head)
    let (v, head, why, fits, with_price): (&str, &str, &str, bool, bool) = if base == "identify" || !b("wearable") {
        (base, base, s("why").unwrap_or(""), false, false)
    } else if same {
        // Worn now: kept until something better comes – never sold or thrown away.
        ("keepWorn", "keepWorn", "worn", true, false)
    } else if move_gain {
        // More movement speed in the campaign wins; it counts for every build.
        if top == Some("bad") {
            top = Some("part");
        }
        ("wear", "wear", "moveWins", true, false)
    } else if cmp == Some("better") && fit != "bad" {
        ("wear", "wear", "wearBetter", true, true)
    } else if move_boots && not_worse {
        if top == Some("bad") {
            top = Some("part");
        }
        ("keep", if fit == "good" { "keepFit" } else { "keep" }, "moveKeep", true, false)
    } else if fit == "good" && not_worse {
        ("keep", "keepFit", "fitKeep", false, true)
    } else if worth {
        // Others pay for it: the trade site (for the build or not – said why).
        ("trade", "trade", if fit == "good" { "tradeWhyWorn" } else if b("hasBuild") { "tradeWhyNo" } else { "tradeWhy" }, true, true)
    } else if fit == "good" {
        // Fits, but yours is better and nobody pays: a spare, or the vendor.
        ("keepSpare", "keepSpare", "keepSpareWhy", true, false)
    } else if price_ok && fit == "bad" {
        ("trash", "trash", "trashWhy", true, false)
    } else if price_ok && cmp == Some("worse") && fit != "part" {
        ("trash", "trash", "trashWorse", true, false)
    } else if price_ok && unique {
        ("sell", "sell", "cheap", false, false)
    } else if fit == "bad" || fit == "part" && base == "trash" {
        ("sell", "sell", "fitSell", true, false)
    } else if fit == "part" && cmp == Some("worse") {
        ("sell", "sell", "partWorse", true, false)
    } else {
        (base, base, s("why").unwrap_or(""), top.is_some(), false)
    };
    json!({ "v": v, "head": head, "why": why, "fits": fits, "price": with_price, "top": top })
}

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
        // 2.1.32: something valuable is kept (worn, or traded when not for
        // the build) – never "valuable" and "sell it to a vendor" at once.
        _ if score >= 1.0 => ("keep", "someGood"),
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

    /// TEST-29: "Feuerwiderstand hilft", not "Widerstände hilft".
    #[test]
    fn resistances_are_named_one_by_one() {
        assert_eq!(res_kind("+24% to Cold Resistance"), Some("cold"));
        assert_eq!(res_kind("+24% zu Kältewiderstand"), Some("cold"));
        assert_eq!(res_kind("+12 % de résistance au feu"), Some("fire"));
        assert_eq!(res_kind("+10% to all Elemental Resistances"), Some("all"));
        assert_eq!(res_kind("+15% to Fire and Lightning Resistances"), None, "two: the general word");
        assert_eq!(res_kind("+28 to maximum Life"), None);
        let s = stats();
        let boots = parse(BOOTS_DE).unwrap();
        let f = fit(&boots, &s, &["int".to_string()], &[]).unwrap();
        assert!(f["all"].as_array().unwrap().iter().any(|t| t == "res:cold"), "{f}");
    }

    /// TEST-29: the answer on top and the one recommendation always agree – every
    /// combination of fit, worn piece, comparison, movement speed and price.
    #[test]
    fn the_recommendation_never_contradicts_the_answer_on_top() {
        let fits = [None, Some("good"), Some("part"), Some("bad")];
        let cmps = [None, Some("better"), Some("same"), Some("worse")];
        let prices = [json!(null), json!({ "state": "ok", "worth": true }), json!({ "state": "ok", "worth": false }), json!({ "state": "wait" })];
        let mut n = 0;
        for base in ["keep", "trash"] {
            for fit in fits {
                for same in [false, true] {
                    for cmp in cmps {
                        for mv in [None, Some(true), Some(false)] {
                            for boots in [false, true] {
                                for unique in [false, true] {
                                    for price in &prices {
                                        let card = json!({
                                            "verdict": base, "why": "littleGood", "wearable": true, "hasBuild": fit.is_some(), "rarity": if unique { "unique" } else { "rare" },
                                            "fit": { "verdict": fit }, "boots": boots, "campaign": true, "valuable": if boots { json!(["moveSpeed"]) } else { json!([]) },
                                            "worn": { "same": same, "compare": cmp.map(|c| json!({ "verdict": c, "move": mv.map(|m| json!({ "lost": !m })) })) },
                                        });
                                        let r = recommend(&card, price);
                                        let (v, top) = (r["v"].as_str().unwrap(), r["top"].as_str());
                                        let case = format!("{card} {price} → {r}");
                                        if same {
                                            assert_eq!(v, "keepWorn", "worn now: kept until something better – {case}");
                                        }
                                        match top {
                                            Some("good") => assert!(!["trash", "sell"].contains(&v), "fits: never away or to a vendor – {case}"),
                                            Some("part") => assert!(v != "trash", "fits in part: never away – {case}"),
                                            Some("bad") => assert!(!["keep", "wear"].contains(&v), "does not fit: never keep or wear – {case}"),
                                            _ => {}
                                        }
                                        if v == "wear" {
                                            assert!(top != Some("bad"), "{case}");
                                        }
                                        n += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(n > 1000);
        // Not wearable, or not identified: the card's own word.
        assert_eq!(recommend(&json!({ "verdict": "identify", "why": "unidentified", "wearable": true }), &json!(null))["v"], "identify");
        assert_eq!(recommend(&json!({ "verdict": "keep", "why": "currency", "wearable": false }), &json!(null))["why"], "currency");
    }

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

    /// TEST-17: no "Noch keine Erklärung" – common lines get a family's
    /// words, the rest no explanation at all.
    #[test]
    fn common_lines_are_explained_and_others_left_alone() {
        let s = stats();
        for (line, game, key) in [
            ("Minions deal 20% increased Damage", "en", "minion"),
            ("Kreaturen haben 15% erhöhtes maximales Leben", "de", "minion"),
            ("+5% to Chaos Resistance", "en", "chaosRes"),
            ("12% erhöhter Feuerschaden", "de", "elemDamage"),
            ("30% increased Stun Threshold", "en", "threshold"),
            ("15% d'Augmentation de l'Armure et de l'Évasion", "fr", "hybridDef"),
            ("+1 au Niveau de toutes les Aptitudes de Créatures", "fr", "skillLevels"),
            ("8% erhöhte Angriffsgeschwindigkeit mit Bögen", "de", "attackSpeed"),
            ("Recover 3% of maximum Life on Kill", "en", "life"),
            ("+12 de Force", "fr", "str"),
            ("+12% d'Augmentation de la Force", "fr", "attr"),
            ("20% increased Rarity of Items found", "en", "rarity"),
        ] {
            let (k, x, _) = s.explain(line, game, "de").unwrap_or_else(|| panic!("{line}: explained"));
            assert_eq!(k, key, "{line}");
            assert!(!x.is_empty() && x.split_whitespace().count() <= 12, "{line}: short: {x}");
        }
        assert!(s.explain("Has 2 Sockets", "en", "de").is_none(), "nothing fits: no explanation");
        for f in &s.families {
            for l in ["de", "en", "fr"] {
                assert!(f.explain.get(l).is_some_and(|x| !x.is_empty() && x.split_whitespace().count() <= 12), "{} {l}", f.key);
                assert!(f.words.get(l).is_some_and(|w| !w.is_empty()), "{} {l}: words", f.key);
            }
        }
        let card = card_json(&parse("Item Class: Rings
Rarity: Magic
Ruby Ring of X
--------
Item Level: 20
--------
Has 2 Sockets
+10% to Fire Resistance
").unwrap(), &s, "de");
        assert!(card["mods"][0]["explain"].is_null() && card["mods"][1]["explain"].is_string());
    }

    #[test]
    fn needs_defence_and_tags() {
        let s = stats();
        let b = parse(BOOTS_DE).unwrap();
        assert_eq!(b.needs, vec!["dex".to_string()]);
        assert_eq!(b.defence, vec![("evasion".to_string(), 72.0)]);
        assert_eq!(parse(BOOTS_FR).unwrap().needs, vec!["dex".to_string()]);
        assert_eq!(b.slot(), "stiefel");
        assert!(s.tags("+11 zu Geschick", "de").contains(&"dex".to_string()));
        assert_eq!(s.tags("Minions have 10% increased maximum Life", "en"), vec!["minion".to_string()]);
        assert!(s.tags("12% increased Spell Damage", "en").contains(&"spell".to_string()));
        assert!(s.tags("Adds 3 to 7 Physical Damage", "en").contains(&"attack".to_string()));
    }

    const HELMET_INT: &str = "Item Class: Helmets
Rarity: Rare
Storm Crown
Silk Hood
--------
Energy Shield: 40 (augmented)
--------
Requires: Level 20, 30 Int
--------
Item Level: 25
--------
+30 to maximum Energy Shield
+15 to Intelligence
+20 to maximum Life
";
    const HELMET_STR: &str = "Item Class: Helmets
Rarity: Rare
Iron Will
Iron Cap
--------
Armour: 60
--------
Requires: Level 20, 30 Str
--------
Item Level: 25
--------
+12 to Strength
+40 to Armour
";

    #[test]
    fn fits_the_build_or_not() {
        let s = stats();
        let v = |w: &[&str]| w.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let (want, not) = (v(&["es", "int", "minion", "spirit"]), v(&["str", "dex", "attack", "melee", "projectile"]));
        let good = fit(&parse(HELMET_INT).unwrap(), &s, &want, &not).unwrap();
        assert_eq!(good["verdict"], "good", "{good}");
        assert!(good["good"].as_array().unwrap().iter().any(|t| t == "es") && good["good"].as_array().unwrap().iter().any(|t| t == "int"));
        let bad = fit(&parse(HELMET_STR).unwrap(), &s, &want, &not).unwrap();
        assert_eq!(bad["verdict"], "bad", "{bad}");
        assert!(bad["bad"].as_array().unwrap().iter().any(|t| t == "str"));
        assert!(bad["bad"].as_array().unwrap().iter().all(|t| t != "need:str"), "Stärke once, not twice");
        let req_only = parse(&HELMET_STR.replace("+12 to Strength\n", "")).unwrap();
        assert!(fit(&req_only, &s, &want, &not).unwrap()["bad"].as_array().unwrap().iter().any(|t| t == "need:str"), "a Str helmet for a witch");
        // Life and resistances only: good for everyone.
        let ring = parse("Item Class: Rings
Rarity: Rare
X
Ruby Ring
--------
Item Level: 20
--------
+30 to maximum Life
+20% to Fire Resistance
").unwrap();
        assert_eq!(fit(&ring, &s, &want, &not).unwrap()["verdict"], "good");
        assert!(fit(&parse("Item Class: Stackable Currency
Rarity: Currency
Exalted Orb
--------
Stack Size: 1/20
").unwrap(), &s, &want, &not).is_none());
    }

    #[test]
    fn compared_with_the_one_worn() {
        let s = stats();
        let v = |w: &[&str]| w.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let (want, not) = (v(&["evasion", "dex", "projectile", "attack"]), v(&["str", "int", "spell", "minion"]));
        let worn = parse(BOOTS_EN).unwrap();
        let better = parse("Item Class: Boots
Rarity: Rare
Gale Step
Laced Boots
--------
Evasion Rating: 90
--------
Requires: Level 22, 31 Dex
--------
Item Level: 30
--------
+34 to maximum Life
+24% to Cold Resistance
30% increased Movement Speed
+11 to Dexterity
").unwrap();
        let c = compare(&better, &worn, &s, &want, &not, false);
        assert_eq!(c["verdict"], "better", "{c}");
        let diffs = c["diffs"].as_array().unwrap();
        assert!(diffs.iter().any(|d| d["shown"]["line"] == "+34 to maximum Life" && d["shown"]["diff"] == 6.0 && d["up"] == true), "{c}");
        assert!(diffs.iter().all(|d| d["shown"]["line"] != "+24% to Cold Resistance"), "the same: not shown");
        let worse = compare(&worn, &better, &s, &want, &not, false);
        assert_eq!(worse["verdict"], "worse");
        let lost = parse("Item Class: Boots
Rarity: Rare
No Speed
Laced Boots
--------
Item Level: 30
--------
+28 to maximum Life
+24% to Cold Resistance
+11 to Dexterity
+20% to Fire Resistance
").unwrap();
        let l = compare(&lost, &worn, &s, &want, &not, false);
        assert!(l["diffs"].as_array().unwrap().iter().any(|d| d["shown"]["only"] == "worn" && d["up"] == false), "{l}");
    }

    /// 2.1.35: a weapon set holds a main hand and an off hand; two-handed
    /// weapons take both, a bow leaves the off hand to its quiver.
    #[test]
    fn weapon_sets_have_a_main_and_an_off_hand() {
        let it = |c: &str| parse(&format!("Item Class: {c}\nRarity: Rare\nX\nY\n--------\nItem Level: 40\n--------\n+10 to Intelligence\n")).unwrap();
        assert_eq!((it("Wands").slot_key(1), it("Shields").slot_key(1), it("Quivers").slot_key(2)), ("set1:main".into(), "set1:off".into(), "set2:off".into()));
        assert_eq!(it("Rings").slot_key(2), "rings#2");
        assert_eq!(it("Boots").slot_key(1), "boots");
        for (c, h) in [("Wands", Hands::One), ("Einhandschwerter", Hands::One), ("Sceptres", Hands::One), ("Staves", Hands::Two), ("Kampfstäbe", Hands::Two),
            ("Two Hand Maces", Hands::Two), ("Zweihandäxte", Hands::Two), ("Masses à deux mains", Hands::Two), ("Crossbows", Hands::Two), ("Bows", Hands::Bow), ("Bögen", Hands::Bow), ("Arcs", Hands::Bow)] {
            assert_eq!(it(c).hands(), h, "{c}");
        }
    }

    /// 2.1.34 (TEST-24, step 5): every main weapon has weapon set 1 / 2 – also
    /// wands, staves and sceptres (no "attacks per second"); armour never.
    #[test]
    fn every_weapon_has_two_sets() {
        for c in ["Wands", "Zauberstäbe", "Baguettes", "Staves", "Stäbe", "Bâtons", "Quarterstaves", "Kampfstäbe", "Two Hand Maces", "Zweihandstreitkolben",
            "Masses à deux mains", "Bows", "Bögen", "Arcs", "Crossbows", "Sceptres", "Zepter", "Spears", "Speere", "One Hand Swords", "Einhandschwerter", "Flails", "Daggers"] {
            assert!(is_weapon_class(&c.to_lowercase()), "{c}");
            let it = parse(&format!("Item Class: {c}\nRarity: Rare\nX\nY\n--------\nItem Level: 40\n--------\n+10 to Intelligence\n")).unwrap();
            assert_eq!(it.twice(), Some(Twice::Set), "{c}");
        }
        for c in ["Body Armours", "Körperrüstungen", "Armures", "Helmets", "Helme", "Casques", "Gloves", "Handschuhe", "Gants", "Boots", "Stiefel", "Bottes",
            "Belts", "Gürtel", "Ceintures", "Amulets", "Amulette", "Amulettes", "Carquois", "Rings", "Anneaux"] {
            assert!(!is_weapon_class(&c.to_lowercase()), "{c}");
        }
    }

    /// 2.1.32 (TEST-23, step 5): magic boots with 20 % movement speed, item
    /// level 30, against worn rare boots with more stats but no movement
    /// speed: in the campaign "Anziehen!", in the endgame the count decides.
    /// And "something valuable" is kept, never "sell it to a vendor".
    #[test]
    fn boots_with_movement_speed_win_in_the_campaign() {
        let s = stats();
        let none: Vec<String> = Vec::new();
        let fast = parse("Gegenstandsklasse: Stiefel
Seltenheit: Magisch
Flinke Geschnürte Stiefel des Fuchses
--------
Ausweichwert: 40
--------
Gegenstandsstufe: 30
--------
20% erhöhte Bewegungsgeschwindigkeit
+9 zu Geschick
").unwrap();
        let worn = parse("Gegenstandsklasse: Stiefel
Seltenheit: Selten
Grabes Tritt
Geschnürte Stiefel
--------
Ausweichwert: 72
--------
Gegenstandsstufe: 27
--------
+28 zu maximalem Leben
+24% zu Kältewiderstand
+18% zu Feuerwiderstand
+11 zu Geschick
+12 zu Intelligenz
").unwrap();
        let c = compare(&fast, &worn, &s, &none, &none, true);
        assert_eq!(c["verdict"], "better", "{c}");
        assert!(c["losses"].as_u64().unwrap() > c["gains"].as_u64().unwrap(), "more lost than won – still better: {c}");
        assert_eq!(c["move"]["new"], 20.0);
        assert_eq!(c["move"]["lost"], false);
        // The other way round: more stats but no movement speed – keep yours.
        let slow = compare(&worn, &fast, &s, &none, &none, true);
        assert_eq!((slow["verdict"].as_str(), slow["move"]["lost"].as_bool()), (Some("worse"), Some(true)), "{slow}");
        // No "-0" (TEST-24): the boots without movement speed are 0, not -0.
        assert_eq!(slow["move"]["new"].to_string(), "0.0", "{slow}");
        // In the endgame: the count decides.
        assert!(compare(&fast, &worn, &s, &none, &none, false)["move"].is_null());
        // Not boots: no rule.
        let helmet = parse(&BOOTS_DE.replace("Stiefel\n", "Helme\n")).unwrap();
        assert!(compare(&helmet, &worn, &s, &none, &none, true)["move"].is_null());
        // On its own: valuable → keep (wear or trade), never "sell to a vendor".
        let card = card_json(&fast, &s, "de");
        assert_eq!((card["verdict"].as_str(), card["why"].as_str()), (Some("keep"), Some("someGood")), "{card}");
        assert_eq!(card["valuable"], json!(["moveSpeed"]));
    }
}
