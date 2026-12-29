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
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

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
    let mut s = strip_ranges(line.trim());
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

/// 2.1.46 (Loyd live: "Erhaltet 15(10-18) Leben pro getötetem Gegner" read as 12.5 – "Mehr Leben
/// (13 statt 5)"): the roll's range the game copies after a value ("15(10-18)") is not a value.
pub fn strip_ranges(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(i) = rest.find('(') {
        let inner_end = rest[i..].find(')').map(|e| i + e);
        let after_digit = rest[..i].chars().last().is_some_and(|c| c.is_ascii_digit());
        match inner_end {
            Some(e) if after_digit && {
                let inner = &rest[i + 1..e];
                inner.contains('-') && inner.chars().all(|c| c.is_ascii_digit() || c == '-' || c == '.' || c == ',' || c == ' ')
            } => {
                out.push_str(&rest[..i]);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push_str(&rest[..=i]);
                rest = &rest[i + 1..];
            }
        }
    }
    out.push_str(rest);
    out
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
    /// 2.1.38: what the item does besides its property lines, compared with the
    /// piece worn: a weapon's damage per second ("dps"), the skill it grants
    /// ("skill:<name>", its level), a flask's recovery ("flask:amount",
    /// "flask:speed") and uses ("uses"), a charm's duration ("charm:duration").
    pub props: Vec<Prop>,
}

/// 2.1.54 (A4, a viewer's wish): runes and soul cores falsify a comparison – a resistance from a rune can be
/// moved to any item. The game marks their lines „(rune)“ / „(added rune)“ (also in German and French).
pub fn is_rune_line(line: &str) -> bool {
    let l = line.trim_end().to_lowercase();
    l.ends_with("(rune)") || l.ends_with("(added rune)")
}

/// 2.1.54: count rune lines in the comparison? Off unless the player turns it on (`loyd.poe2.runesInCompare`).
static RUNES_COUNT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub const RUNES_KEY: &str = "loyd.poe2.runesInCompare";

pub fn set_runes_count(on: bool) {
    RUNES_COUNT.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn runes_count() -> bool {
    RUNES_COUNT.load(std::sync::atomic::Ordering::Relaxed)
}

/// 2.1.54: the item's sockets („Sockets: S S“ / „Fassungen: S S“ / „Châsses : S S“) and how many look free
/// (sockets minus rune lines – a soul core can give two lines, so „free“ is at least this many, never more).
pub fn sockets(item: &Item) -> Option<(u32, u32)> {
    let total = item.text.lines().find_map(|l| {
        let low = l.trim().to_lowercase();
        let rest = ["sockets", "fassungen", "châsses", "chasses"].iter().find_map(|p| low.strip_prefix(p))?;
        let rest = rest.trim_start().strip_prefix(':')?;
        Some(rest.split(|c: char| c.is_whitespace() || c == '-').filter(|t| !t.is_empty()).count() as u32)
    })?;
    if total == 0 {
        return None;
    }
    let runes = item.mods.iter().filter(|l| is_rune_line(l)).count() as u32;
    Some((total, total.saturating_sub(runes)))
}

/// 2.1.54 (PoE2 1.0, option „English item names“ in a German or French game): the names of the
/// trade site per language – base types, unique names, exchange items – to tell the language of an
/// item's NAME apart from the language of its labels and properties.
const TRADE_ITEMS: &str = include_str!("../../../../src/data/poe2/trade-items.json");
use super::data::TRADE_STATIC;

fn known_names() -> &'static [(&'static str, std::collections::HashSet<String>); 3] {
    static N: std::sync::OnceLock<[(&'static str, std::collections::HashSet<String>); 3]> = std::sync::OnceLock::new();
    N.get_or_init(|| {
        let items: serde_json::Value = serde_json::from_str(TRADE_ITEMS).unwrap_or_default();
        let ex: serde_json::Value = serde_json::from_str(TRADE_STATIC).unwrap_or_default();
        ["en", "de", "fr"].map(|l| {
            let mut set: std::collections::HashSet<String> = std::collections::HashSet::new();
            for k in ["types", "uniques"] {
                set.extend(items[l][k].as_array().into_iter().flatten().filter_map(|v| v.as_str()).map(str::to_lowercase));
            }
            set.extend(ex[l].as_object().into_iter().flatten().map(|(n, _)| n.to_lowercase()));
            (l, set)
        })
    })
}

/// 2.1.54: the language the item's name (and base) is written in – the labels' language unless the name is
/// only known in another one (PoE2 1.0: English item names in a German game, or the other way round).
/// A magic item's name holds its base („Laced Boots of the Fox“): its longest known base counts.
pub fn names_lang(item: &Item) -> String {
    let words: Vec<String> = [Some(item.name.as_str()), item.base.as_deref()].into_iter().flatten().map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect();
    if words.is_empty() {
        return item.lang.clone();
    }
    let all = known_names();
    let exact = |l: &str| all.iter().find(|(k, _)| *k == l).is_some_and(|(_, s)| words.iter().any(|w| s.contains(w)));
    if exact(&item.lang) {
        return item.lang.clone();
    }
    if let Some((l, _)) = all.iter().find(|(l, _)| *l != item.lang && exact(l)) {
        return l.to_string();
    }
    if item.rarity == Rarity::Magic {
        // The longest base inside the name, in any language; the labels' language wins a tie.
        let name = &words[0];
        let best = |l: &str| all.iter().find(|(k, _)| *k == l).and_then(|(_, s)| s.iter().filter(|b| b.len() >= 4 && name.contains(b.as_str())).map(String::len).max()).unwrap_or(0);
        let own = best(&item.lang);
        if let Some((l, n)) = ["en", "de", "fr"].iter().filter(|l| **l != item.lang).map(|l| (*l, best(l))).max_by_key(|(_, n)| *n) {
            if n > own {
                return l.to_string();
            }
        }
    }
    item.lang.clone()
}

/// 2.1.38: one of an item's own values (see `Item::props`), with the line it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Prop {
    pub key: String,
    pub value: f64,
    pub line: String,
}

/// 2.1.38: what kind of flask or charm (life and mana flasks have a place each,
/// charms up to three) – compared with the one worn, never by the build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flask {
    Life,
    Mana,
    Charm,
}

/// A place that comes twice (2.1.31): two rings, or a hand in two weapon sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Twice {
    Ring,
    Set,
    /// 2.1.38: charms – up to three places.
    Charm,
}

impl Twice {
    pub fn places(self) -> u8 {
        if self == Twice::Charm { 3 } else { 2 }
    }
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
        if self.flask() == Some(Flask::Charm) {
            Some(Twice::Charm)
        } else if c == "rings" || c == "ringe" || c.contains("anneau") || c == "ring" {
            Some(Twice::Ring)
        } else if self.hand || ["shield", "schild", "bouclier", "buckler", "quiver", "köcher", "carquois", "foci", "focus", "fokus", "foki", "foyer"].iter().any(|w| c.contains(w)) || is_weapon_class(&c) {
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
            Some(Twice::Charm) => format!("{}#{}", self.slot(), n.clamp(1, 3)),
            None => self.slot(),
        }
    }

    /// 2.1.38: a life or mana flask, or a charm, by the game's item class (DE/EN/FR).
    pub fn flask(&self) -> Option<Flask> {
        let c = self.class.to_lowercase();
        // 2.1.38c: a druid's talisman is a weapon (it has attacks per second), not a charm.
        if !self.hand && ["charm", "talisman", "charme"].iter().any(|w| c.contains(w)) {
            Some(Flask::Charm)
        } else if ["flask", "fläschchen", "flacon", "flasche"].iter().any(|w| c.contains(w)) {
            Some(if c.contains("mana") { Flask::Mana } else { Flask::Life })
        } else {
            None
        }
    }

    /// 2.1.38c: the kind of weapon (main hand), by the game's item class in DE/EN/FR:
    /// "wand", "staff", "quarterstaff", "sceptre", "bow", "crossbow", "spear", "mace",
    /// "flail", "dagger", "claw", "sword", "axe", "talisman".
    pub fn weapon_kind(&self) -> Option<&'static str> {
        if !self.weapon() {
            return None;
        }
        weapon_kind_of(&self.class)
    }

    /// 2.1.38: a weapon in the main hand ("Besser als deine jetzige Waffe").
    pub fn weapon(&self) -> bool {
        self.twice() == Some(Twice::Set) && !self.off_hand()
    }

    /// 2.1.39: a weapon for one hand – it can be held in the off hand too (two weapons in a set).
    pub fn one_handed_weapon(&self) -> bool {
        self.weapon() && self.hands() == Hands::One
    }

    /// 2.1.39: a quiver (only with a bow).
    pub fn quiver(&self) -> bool {
        let c = self.class.to_lowercase();
        ["quiver", "köcher", "carquois"].iter().any(|w| c.contains(w))
    }

    /// 2.1.39: the key for a hand chosen by the player: a one-handed weapon may go to the
    /// off hand ("set1:off"); shields, quivers, foci always do; everything else as `slot_key`.
    pub fn slot_key_in(&self, n: u8, hand: Option<&str>) -> String {
        if hand == Some("off") && self.one_handed_weapon() {
            format!("set{}:off", n.clamp(1, 2))
        } else {
            self.slot_key(n)
        }
    }

    /// 2.1.38: an empty place – what an item is compared with when nothing is worn there.
    pub fn nothing(like: &Item) -> Item {
        Item { class: like.class.clone(), rarity: Rarity::Normal, name: String::new(), base: None, level: None, unidentified: false, corrupted: false, mods: Vec::new(), lang: like.lang.clone(), needs: Vec::new(), defence: Vec::new(), text: String::new(), hand: like.hand, props: Vec::new() }
    }

    /// 2.1.47 (Loyd live: a two-handed staff "besser als deine Waffe", though it takes the main hand AND
    /// the sceptre): what a two-hander replaces – the main hand and the off hand together, one piece
    /// with the lines, defences and values of both.
    pub fn with_off_hand(main: Option<&Item>, off: &Item) -> Item {
        let mut it = main.cloned().unwrap_or_else(|| Item::nothing(off));
        it.mods.extend(off.mods.iter().cloned());
        for (k, v) in &off.defence {
            match it.defence.iter_mut().find(|(x, _)| x == k) {
                Some(d) => d.1 += v,
                None => it.defence.push((k.clone(), *v)),
            }
        }
        for p in &off.props {
            match it.props.iter_mut().find(|x| x.key == p.key) {
                Some(x) if p.key == "spirit" => x.value += p.value,
                Some(_) => {}
                None => it.props.push(p.clone()),
            }
        }
        it
    }

    /// 2.1.47: what an off hand is, for "Du verlierst dein …": "sceptre", "shield", "focus", "quiver",
    /// else "weapon".
    pub fn off_kind(&self) -> &'static str {
        let c = self.class.to_lowercase();
        if self.quiver() {
            "quiver"
        } else if ["foci", "focus", "fokus", "foki", "foyer"].iter().any(|w| c.contains(w)) {
            "focus"
        } else if ["shield", "schild", "bouclier", "buckler"].iter().any(|w| c.contains(w)) {
            "shield"
        } else if weapon_kind_of(&self.class) == Some("sceptre") {
            "sceptre"
        } else {
            "weapon"
        }
    }

    /// A shield, quiver or focus: the off hand of a weapon set.
    pub fn off_hand(&self) -> bool {
        let c = self.class.to_lowercase();
        ["shield", "schild", "bouclier", "buckler", "quiver", "köcher", "carquois", "foci", "focus", "fokus", "foki", "foyer"].iter().any(|w| c.contains(w))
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
            // 2.3.1: a druid's talisman (a weapon with attacks per second) takes both hands (`hands_of_kind`).
            || self.hand && c.contains("talisman")
            || any(&["staff", "staves", "quarterstaff", "quarterstaves", "stab", "stäbe", "kampfstab", "kampfstäbe", "bâton", "bâtons", "crossbow", "crossbows", "armbrust", "armbrüste", "arbalète", "arbalètes"])
        {
            Hands::Two
        } else {
            Hands::One
        }
    }
}

/// 2.1.53: how many hands a weapon kind takes (`weapon_kind_of`; Path of Building Bases: bow, crossbow, staff,
/// quarterstaff, talisman two-handed; a bow holds a quiver).
pub fn hands_of_kind(kind: &str) -> Hands {
    match kind {
        // A build's word „two-hand-swords“, „Zweihandäxte“.
        k if k.contains("two-hand") || k.contains("two hand") || k.contains("zweihand") => Hands::Two,
        "bow" => Hands::Bow,
        "crossbow" | "staff" | "quarterstaff" | "talisman" => Hands::Two,
        _ => Hands::One,
    }
}

/// 2.3.1: a main hand and an off hand no set can hold together (a two-hander leaves none, a bow only a quiver).
pub fn clash(main: &Item, off: &Item) -> bool {
    match main.hands() {
        Hands::Two => true,
        Hands::Bow => !off.quiver(),
        Hands::One => off.quiver(),
    }
}

/// 2.1.53: an off-hand piece the main hand does not allow: "bow" (a bow holds only a quiver), "two" (a
/// two-hander leaves no off hand), "noBow" (a quiver only with a bow). None: allowed or the main hand unknown.
pub fn off_hand_blocked(main: Option<Hands>, item: &Item) -> Option<&'static str> {
    if !item.off_hand() {
        return None;
    }
    match main? {
        Hands::Bow if !item.quiver() => Some("bow"),
        Hands::Two => Some("two"),
        Hands::One if item.quiver() => Some("noBow"),
        _ => None,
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

/// 2.1.51b: the game's warning lines in a copied item („Du kannst diesen Gegenstand nicht benutzen. Seine
/// Eigenschaften werden ignoriert.“ – a weapon in the other set, requirements not met): never the name.
const WARNINGS: [&str; 6] = [
    "you cannot use this item",
    "du kannst diesen gegenstand nicht benutzen",
    "vous ne pouvez pas utiliser cet objet",
    "tu ne peux pas utiliser cet objet",
    "this item cannot be used",
    "dieser gegenstand kann nicht benutzt werden",
];

/// The copied text without the game's warning lines; a section that held only them goes too.
fn without_warnings(text: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut dropped = false;
    for line in text.lines() {
        let low = line.trim().to_lowercase();
        if WARNINGS.iter().any(|w| low.starts_with(w)) {
            dropped = true;
            continue;
        }
        if line.trim() == "--------" && out.last().is_some_and(|l| l.trim() == "--------") {
            continue;
        }
        out.push(line);
    }
    // The warning was the head's last line: the name follows in the next section – one head again.
    if dropped {
        if let Some(sep) = out.iter().position(|l| l.trim() == "--------") {
            if out[..sep].iter().filter(|l| !l.trim().is_empty()).count() <= 2 {
                out.remove(sep);
            }
        }
    }
    out.join("\n")
}
const ARMOUR: [&str; 3] = ["armour", "rüstung", "armure"];
const EVASION: [&str; 3] = ["evasion rating", "ausweichwert", "évasion"];
const ES: [&str; 3] = ["energy shield", "energieschild", "bouclier d'énergie"];
/// 2.1.39: a sceptre's spirit ("Spirit: 100", "Wille: 117", "Esprit : 100").
const SPIRIT: [&str; 3] = ["spirit", "wille", "esprit"];
const HAND: [&str; 6] = ["attacks per second", "angriffe pro sekunde", "attaques par seconde", "block chance", "blockchance", "chances de blocage"];
/// 2.1.38: a weapon's damage lines (any element) – their middle times the attacks per second.
const DAMAGE: [&str; 18] = [
    "physical damage", "elemental damage", "chaos damage", "fire damage", "cold damage", "lightning damage",
    "physischer schaden", "elementarschaden", "chaosschaden", "feuerschaden", "kälteschaden", "blitzschaden",
    "dégâts physiques", "dégâts élémentaires", "dégâts de chaos", "dégâts de feu", "dégâts de froid", "dégâts de foudre",
];

/// 2.1.38: a number as the game writes it in one word ("3.00", "3,00", "60").
fn word_number(w: &str) -> Option<f64> {
    let t = w.trim_matches(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','));
    if !t.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    t.replace(',', ".").parse().ok()
}

/// 2.1.38: "Grants Skill: Level 5 Spark" (DE "Gewährt Fertigkeit: Stufe 5 …", FR
/// "… compétence : Niveau 5 …") → ("spark", 5). By its words, the label's exact
/// wording in German and French is not pinned down.
pub fn granted_skill(line: &str) -> Option<(String, u32)> {
    let (l, v) = line.split_once(':')?;
    let l = l.to_lowercase();
    let skill = ["skill", "fertigkeit", "compétence"].iter().any(|w| l.contains(w));
    let grants = ["grant", "gewähr", "verleih", "confère", "octroie", "accorde", "donne"].iter().any(|w| l.contains(w));
    if !skill || !grants {
        return None;
    }
    let words: Vec<&str> = v.split_whitespace().collect();
    let (level, name) = match words.as_slice() {
        [w, n, rest @ ..] if w.chars().all(char::is_alphabetic) && n.parse::<u32>().is_ok() && !rest.is_empty() => (n.parse().unwrap_or(1), rest.join(" ")),
        _ => (1, words.join(" ")),
    };
    let name = name.trim().to_lowercase();
    (!name.is_empty()).then_some((name, level))
}

/// 2.1.38: an item's own values from its property lines (before "Item Level").
fn props_of(lines: &[&str], flask: Option<Flask>) -> Vec<Prop> {
    let mut out: Vec<Prop> = Vec::new();
    let (mut damage, mut aps, mut dmg_line) = (0.0, None::<f64>, String::new());
    for l in lines {
        if let Some((name, level)) = granted_skill(l) {
            out.push(Prop { key: format!("skill:{name}"), value: level as f64, line: l.to_string() });
            continue;
        }
        if let Some(v) = labelled(l, &DAMAGE) {
            for part in v.split(',') {
                let nums: Vec<f64> = part.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse::<f64>().ok()).collect();
                damage += match nums.as_slice() { [a, b, ..] => (a + b) / 2.0, [a] => *a, _ => 0.0 };
            }
            if dmg_line.is_empty() {
                dmg_line = l.to_string();
            }
            continue;
        }
        if let Some(v) = labelled(l, &HAND[..3]) {
            aps = v.split_whitespace().next().and_then(word_number);
            continue;
        }
        // 2.1.39 (TEST-37, sceptre "Wille: 117"): a sceptre's spirit – for minions and auras.
        if let Some(v) = labelled(l, &SPIRIT).and_then(first_number) {
            out.push(Prop { key: "spirit".into(), value: v, line: l.to_string() });
            continue;
        }
        let Some(kind) = flask else { continue };
        let low = l.to_lowercase();
        let words: Vec<&str> = l.split_whitespace().collect();
        let nums: Vec<(usize, f64)> = words.iter().enumerate().filter_map(|(i, w)| word_number(w).map(|n| (i, n))).collect();
        let secs = |i: usize| words.get(i + 1).is_some_and(|w| { let w = w.to_lowercase(); w.starts_with("sec") || w.starts_with("sek") });
        if ["charge", "ladung"].iter().any(|w| low.contains(w)) {
            // "Consumes 10 of 60 Charges on use": uses = 60 / 10 (not "Currently has 60 Charges").
            if let [(_, used), (_, max), ..] = nums.as_slice() {
                if *used > 0.0 {
                    out.push(Prop { key: "uses".into(), value: max / used, line: l.to_string() });
                }
            }
            continue;
        }
        let duration = nums.iter().find(|(i, _)| secs(*i)).map(|(_, n)| *n);
        let amount = nums.iter().find(|(i, _)| !secs(*i)).map(|(_, n)| *n);
        match (kind, amount, duration) {
            (Flask::Life | Flask::Mana, Some(a), d) if ["life", "leben", "vie", "mana"].iter().any(|w| low.contains(w)) => {
                out.push(Prop { key: "flask:amount".into(), value: a, line: l.to_string() });
                if let Some(d) = d.filter(|d| *d > 0.0) {
                    out.push(Prop { key: "flask:speed".into(), value: a / d, line: l.to_string() });
                }
            }
            (Flask::Charm, None, Some(d)) => out.push(Prop { key: "charm:duration".into(), value: d, line: l.to_string() }),
            _ => {}
        }
    }
    if damage > 0.0 {
        out.push(Prop { key: "dps".into(), value: (damage * aps.unwrap_or(1.0) * 10.0).round() / 10.0, line: dmg_line });
    }
    out
}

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

/// 2.1.38c: a weapon kind from an item class or a build's word ("Zepter", "Sceptres",
/// "sceptres", "two-hand-maces", "Kampfstäbe", "Bâtons" …); None for anything else.
pub fn weapon_kind_of(word: &str) -> Option<&'static str> {
    let w = word.to_lowercase();
    let has = |l: &[&str]| l.iter().any(|x| w.contains(x));
    Some(if has(&["quarterstav", "quarterstaff", "kampfstab", "kampfstäbe", "bâton de combat", "bâtons de combat", "bâton long", "bâtons longs"]) {
        "quarterstaff"
    } else if has(&["crossbow", "armbrust", "armbrüste", "arbalète"]) {
        "crossbow"
    } else if has(&["zauberstab", "zauberstäbe", "wand", "baguette"]) {
        "wand"
    } else if has(&["sceptre", "zepter"]) {
        "sceptre"
    } else if has(&["stave", "staff", "stab", "stäbe", "bâton"]) {
        "staff"
    } else if has(&["bow", "bogen", "bögen"]) || w.split(|c: char| !c.is_alphabetic()).any(|x| x == "arc" || x == "arcs") {
        "bow"
    } else if has(&["spear", "speer", "lance"]) {
        "spear"
    } else if has(&["flail", "flegel", "fléau"]) {
        "flail"
    } else if has(&["mace", "streitkolben", "masse", "club", "hammer"]) {
        "mace"
    } else if has(&["dagger", "dolch", "dague", "knife"]) {
        "dagger"
    } else if has(&["claw", "klaue", "griffe"]) {
        "claw"
    } else if has(&["sword", "schwert", "épée"]) {
        "sword"
    } else if has(&["axe", "axt", "äxte", "hache"]) {
        "axe"
    } else if has(&["talisman"]) {
        "talisman"
    } else {
        return None;
    })
}

/// "Label: value" with a label of `labels` (any case, NBSP/space before ':').
fn labelled<'a>(line: &'a str, labels: &[&str]) -> Option<&'a str> {
    let (l, v) = line.split_once(':')?;
    let l = l.trim_matches(|c: char| c.is_whitespace() || c == '\u{a0}').to_lowercase();
    labels.contains(&l.as_str()).then(|| v.trim_matches(|c: char| c.is_whitespace() || c == '\u{a0}'))
}

/// 2.1.39: one property line split into (sign, value, range, template) when it has exactly one
/// number ("+22(20-25) zu maximalem Mana" → ("+", 22, Some((20, 25)), "#… zu maximalem mana")).
fn one_value(line: &str) -> Option<(String, f64, Option<(f64, f64)>, String)> {
    let mut body = line.trim().to_string();
    while body.ends_with(')') {
        match body.rfind(" (") {
            Some(i) if body[i + 2..].chars().all(|c| c.is_alphabetic() || c == ')') => body.truncate(i),
            _ => break,
        }
    }
    let start = body.find(|c: char| c.is_ascii_digit())?;
    let numlen = body[start..].find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).unwrap_or(body.len() - start);
    let value: f64 = body[start..start + numlen].replace(',', ".").parse().ok()?;
    let sign = if body[..start].ends_with('+') { "+" } else if body[..start].ends_with('-') { "-" } else { "" };
    let mut rest = &body[start + numlen..];
    let mut range = None;
    if let Some(r) = rest.strip_prefix('(') {
        let end = r.find(')')?;
        let (a, b) = r[..end].split_once('-')?;
        range = Some((a.trim().replace(',', ".").parse().ok()?, b.trim().replace(',', ".").parse().ok()?));
        rest = &r[end + 1..];
    }
    if rest.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let before = &body[..start - sign.len()];
    Some((sign.to_string(), value, range, format!("{before}#{rest}").to_lowercase()))
}

/// 2.1.39: the same property twice (implicit and explicit, a rune) as one line with the sum, as
/// the game shows it; lines with two numbers ("3 to 7") stay as they are.
pub fn merge_same(mods: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut parts: Vec<Option<(String, f64, Option<(f64, f64)>, String)>> = Vec::new();
    for m in mods {
        // 2.1.54 (A4): a rune's line stays its own (it is told apart and can be left out of the comparison).
        let p = if is_rune_line(&m) { None } else { one_value(&m) };
        let same = p.as_ref().and_then(|(s, _, _, t)| parts.iter().position(|q| q.as_ref().is_some_and(|(qs, _, _, qt)| qs == s && qt == t)));
        match (same, p) {
            (Some(i), Some((sign, v, r, t))) => {
                let (_, ov, or, _) = parts[i].clone().expect("part");
                let sum = ov + v;
                let range = match (or, r) { (Some((a, b)), Some((c, d))) => Some((a + c, b + d)), _ => None };
                // A note ("(implicit)") on one of them only: the plain one's words.
                let first = if out[i].trim_end().ends_with(')') && !m.trim_end().ends_with(')') { m.clone() } else { out[i].clone() };
                let shown = |x: f64| if x.fract().abs() < 1e-9 { format!("{}", x as i64) } else { format!("{x}") };
                let start = first.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
                let numlen = first[start..].find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).unwrap_or(first.len() - start);
                let mut tail = first[start + numlen..].to_string();
                if tail.starts_with('(') {
                    if let Some(e) = tail.find(')') {
                        tail = tail[e + 1..].to_string();
                    }
                }
                let rng = range.map(|(a, b)| format!("({}-{})", shown(a), shown(b))).unwrap_or_default();
                out[i] = format!("{}{}{}{}", &first[..start], shown(sum), rng, tail);
                parts[i] = Some((sign, sum, range, t));
            }
            (_, p) => {
                out.push(m);
                parts.push(p);
            }
        }
    }
    out
}

/// 2.1.39: a line that is a property (not a heading, a quote, a state or a hint).
fn is_property_line(l: &str) -> bool {
    let low = l.trim().to_lowercase();
    !(low.is_empty()
        || low.starts_with('{')
        || low.starts_with('"')
        || low.starts_with('“')
        || low.starts_with('„')
        || low.starts_with('«')
        || low.starts_with("- ")
        || low.starts_with("– ")
        || CORRUPTED.contains(&low.as_str())
        || UNIDENTIFIED.iter().any(|u| low.starts_with(u)))
}

/// 2.1.39 (TEST-37, a sceptre's "Gewährt Fertigkeit: Stufe 5 Skelettkrieger" for a skeleton
/// build): the skill an item grants and its level, as the item says it ("Skelettkrieger", 5).
pub fn granted(item: &Item) -> Option<(String, u32)> {
    granted_words(&item.props.iter().find(|p| p.key.starts_with("skill:"))?.line)
}

/// The same from its line alone, the name as the game writes it.
fn granted_words(line: &str) -> Option<(String, u32)> {
    let (_, level) = granted_skill(line)?;
    let v = line.split_once(':').map_or(line, |(_, v)| v).trim();
    let words: Vec<&str> = v.split_whitespace().collect();
    let name = match words.as_slice() {
        [w, n, rest @ ..] if w.chars().all(char::is_alphabetic) && n.parse::<u32>().is_ok() && !rest.is_empty() => rest.join(" "),
        _ => v.to_string(),
    };
    Some((name, level))
}

/// 2.1.39: a granted skill fits the build – one of its gems (`uses`, every language), or a minion
/// skill (skeletons, zombies, spectres …) for a build that wants minions.
pub fn granted_fits(name: &str, uses: &[String], want: &[String]) -> bool {
    let n = name.trim().to_lowercase();
    if uses.iter().any(|u| *u == n) {
        return true;
    }
    const MINION: [&str; 12] = ["skelett", "skeletal", "skeleton", "squelett", "zombie", "spectre", "spectr", "gespenst", "schemen", "ghoul", "ghul", "revenant"];
    want.iter().any(|w| w == "minion") && MINION.iter().any(|m| n.contains(m))
}

/// 2.1.39: a line about what happens to you ("… on you", "auf Euch", "sur vous").
fn on_you(line: &str) -> bool {
    let l = line.to_lowercase();
    ["on you", "against you", "auf euch", "auf dich", "gegen euch", "sur vous", "sur toi", "contre vous"].iter().any(|w| l.contains(w))
}

/// 2.1.39: an armour piece's own defence line ("30% increased Energy Shield and Evasion",
/// "+15 to maximum Energy Shield"): the game has put it into the piece's values already
/// (Energy Shield: 21) – counted there, not a second time.
pub fn local_defence(item: &Item, line: &str, stats: &Stats) -> bool {
    if item.defence.is_empty() {
        return false;
    }
    let tags = stats.tags(line, &item.lang);
    let l = line.to_lowercase();
    let other = ["recharge", "aufladung", "regenera", "récupér", "recover", "wiederherst", "leech", "raub", "vol ", "on you", "auf euch", "sur vous"];
    !tags.is_empty() && tags.iter().all(|t| ["es", "evasion", "armour"].contains(&t.as_str())) && !other.iter().any(|w| l.contains(w))
}

/// 2.1.39: a property that does nothing for the build: "bleed" (it makes you bleed
/// enemies, the build does not attack), or "tag" with the thing it is about that the
/// build does not use ("dex"); None when it helps or nothing is known.
pub fn useless(line: &str, stats: &Stats, game: &str, want: &[String], not: &[String]) -> Option<(&'static str, String)> {
    if want.is_empty() {
        return None;
    }
    let tags = stats.tags(line, game);
    if tags.iter().any(|t| want.contains(t)) {
        return None;
    }
    let on_you = on_you(line);
    let attacks = want.iter().any(|w| ["attack", "melee", "projectile"].contains(&w.as_str()));
    if tags.iter().any(|t| t == "bleed") && !on_you && !attacks {
        return Some(("bleed", "bleed".into()));
    }
    tags.iter().find(|t| not.contains(t)).map(|t| ("tag", t.clone()))
}

/// The item in a copied text; None for anything else (the clipboard holds
/// many things, only a PoE2 item text is read).
pub fn parse(text: &str) -> Option<Item> {
    if text.len() > 20_000 || !text.contains("--------") {
        return None;
    }
    // 2.1.51b (TEST-51: weapon set II was kept as „Du kannst diesen Gegenstand nicht benutzen …“).
    let text = &without_warnings(text);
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
    let mut before: Vec<&str> = Vec::new();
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
                before.push(l);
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
    // Property lines: after "Item Level", not "Label: value".
    // 2.1.39 (Loyd's stream: "Bluten, das Ihr verursacht, ist verschlimmert" was missing –
    // a property without a number): every line of a property section, also without a
    // number. A section is one when a line in it has a number or the game's "{ … }"
    // heading (Ctrl+Alt+C); a unique's words in quotes, "Corrupted", "Right click to
    // drink" and the like stand in sections of their own and stay out.
    let mods = after_level
        .map(|from| {
            sections[from.min(sections.len())..]
                .iter()
                .filter(|sec| sec.iter().any(|l| l.starts_with('{') || (l.chars().any(|c| c.is_ascii_digit()) && !l.contains(": ") && !l.contains(" : "))))
                .flatten()
                .filter(|l| !l.contains(": ") && !l.contains(" : ") && is_property_line(l))
                .map(|l| l.to_string())
                .collect()
        })
        .unwrap_or_default();
    // 2.1.39 (TEST-37: a sceptre's two mana properties "+22" and "+23"; the game shows "+45"):
    // the same property twice is one line with the sum (and the summed range).
    let mods = merge_same(mods);
    let mut it = Item { class, rarity, name, base, level, unidentified, corrupted, mods, lang, needs, defence, text: text.to_string(), hand, props: Vec::new() };
    // The item level's own line is no property; the rest before it are.
    before.retain(|l| labelled(l, &ITEM_LEVEL).is_none());
    it.props = props_of(&before, it.flask());
    // The granted skill stands after "Item Level" in the game's text (a "Label: value" line, no mod).
    if !it.props.iter().any(|p| p.key.starts_with("skill:")) {
        for l in after_level.map_or(&[][..], |from| &sections[from.min(sections.len())..]).iter().flatten() {
            if let Some((name, level)) = granted_skill(l) {
                it.props.push(Prop { key: format!("skill:{name}"), value: level as f64, line: l.to_string() });
            }
        }
    }
    // A charm's or flask's lines after the item level can hold its recovery too.
    if it.flask().is_some() && !it.props.iter().any(|p| p.key.starts_with("flask:") || p.key == "charm:duration") {
        let after: Vec<&str> = it.mods.iter().map(String::as_str).collect();
        let more = props_of(&after, it.flask());
        let more: Vec<Prop> = more.into_iter().filter(|p| !it.props.iter().any(|q| q.key == p.key)).collect();
        it.props.extend(more);
    }
    Some(it)
}

/// How high a property's value must be: (good for wearing at item level 40 and up, really high – worth keeping or
/// selling). Loyd's game test of 26.12.: „1 bis 6 Blitzschaden“ and „3 Mana pro getötetem Gegner“ on a spear of item level 2
/// were called „Wertvolle Eigenschaften“ – only the kind of a property counted, never its value. None: never counted by itself.
fn bars(key: &str, line: &str) -> Option<(f64, f64)> {
    Some(match key {
        "life" => (20.0, 90.0),
        "lifePct" => (4.0, 8.0),
        "mana" => (25.0, 110.0),
        "es" => (15.0, 60.0),
        "armour" | "evasion" => (30.0, 150.0),
        "esPct" | "armourPct" | "evasionPct" => (25.0, 80.0),
        "fireRes" | "coldRes" | "lightningRes" => (12.0, 36.0),
        "allRes" => (5.0, 14.0),
        "chaosRes" => (7.0, 20.0),
        "str" | "dex" | "int" => (10.0, 30.0),
        "allAttr" => (4.0, 14.0),
        "moveSpeed" => (5.0, 30.0),
        "spirit" => (10.0, 40.0),
        "attackSpeed" => (6.0, 18.0),
        "castSpeed" => (8.0, 24.0),
        // „+3.5% zur kritischen Trefferchance“ is the weapon's own base – another scale than „35% increased“.
        "critChance" if line_value(line) < 6.0 => (1.0, 3.5),
        "critChance" => (10.0, 32.0),
        "critDamage" => (10.0, 32.0),
        "addedDamage" => (8.0, 40.0),
        "addedAttackDamage" => (4.0, 16.0),
        "physPct" => (40.0, 130.0),
        "spellDamage" => (20.0, 85.0),
        "elemDamage" => (14.0, 60.0),
        "rarity" => (8.0, 20.0),
        "lifeLeech" => (4.0, 8.0),
        "block" => (10.0, 25.0),
        "skillLevels" => (1.0, 2.0),
        _ => return None,
    })
}

/// A property's value counts as good (2), really high (3) or not at all (0), at the item's level: low items have low
/// values, a good one for them is less – never less than half. „Really high“ is the same at every level.
fn grade(key: &str, line: &str, level: Option<u32>) -> u8 {
    let Some((good, high)) = bars(key, line) else { return 0 };
    let v = line_value(line);
    let f = if key == "skillLevels" { 1.0 } else { (level.unwrap_or(40) as f64 / 40.0).clamp(0.5, 1.0) };
    if v >= high { 3 } else if v >= good * f { 2 } else { 0 }
}

/// Properties one of which alone makes a piece worth something when its value is really high.
const ALONE: [&str; 5] = ["skillLevels", "physPct", "addedDamage", "moveSpeed", "spirit"];

/// What the window shows, in `lang` (the overlay's language): the item, each
/// property with its explanation, the rating and its reason.
pub fn card_json(item: &Item, stats: &Stats, lang: &str) -> Value {
    let mods: Vec<(String, Option<(String, String, u8)>)> = item.mods.iter().map(|m| (m.clone(), stats.explain(m, &item.lang, lang))).collect();
    // The rating counts official texts only (a family's words are a guess).
    let exact: Vec<(String, String, u8)> = item.mods.iter().filter_map(|m| stats.exact(m, lang)).collect();
    // 2.3.1: only with a value that is good for the item's level (`grade`).
    let grades: Vec<u8> = item.mods.iter().filter(|m| stats.exact(m, lang).is_some()).zip(&exact).map(|(m, (k, _, _))| if is_rune_line(m) { 0 } else { grade(k, m, item.level) }).collect();
    let score: f32 = exact.iter().zip(&grades).filter(|(_, g)| **g > 0).map(|((_, _, w), _)| match w {
        3 => 1.0,
        2 => 0.5,
        _ => 0.0,
    }).sum();
    let best: Vec<String> = exact.iter().zip(&grades).filter(|((_, _, w), g)| *w >= 3 && **g > 0).map(|((k, _, _), _)| k.clone()).collect();
    // „Wertvoll“: only really high values – two of them, or one that is worth it alone; a gem's or a unique's price is asked.
    let high: Vec<&str> = exact.iter().zip(&grades).filter(|((_, _, w), g)| *w >= 2 && **g == 3).map(|((k, _, _), _)| k.as_str()).collect();
    let precious = item.wearable() && !item.unidentified && matches!(item.rarity, Rarity::Magic | Rarity::Rare) && (high.len() >= 2 || high.iter().any(|k| ALONE.contains(k)));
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
            "rune": is_rune_line(line),
        })).collect::<Vec<_>>(),
        "sockets": sockets(item).map(|(t, f)| json!({ "total": t, "free": f })),
        "runesCounted": runes_count(),
        "verdict": verdict,
        "why": why,
        "valuable": best,
        "precious": precious,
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
    // 2.1.46: a minion build – what its minions get first ("Diener + Energieschild").
    if want.iter().any(|w| w == "minion") {
        good.sort_by_key(|t| t != "minion");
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
    let line = strip_ranges(line);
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
///
/// 2.1.38 (TEST: a wand with +18 % spell damage, +19 mana and +1 to lightning
/// spells against a worn wand with nothing was "Nein, verkaufen" – and the
/// other way round too): the same answer whichever of the two is checked
/// (`compare(a, b)` is `compare(b, a)` turned round); an empty place is
/// `Item::nothing`; what the build does not want counts a little (more than
/// nothing), not zero; a weapon's damage per second and the skill it grants
/// count (`uses`: the build's skills, lower case, any language).
pub fn compare(new: &Item, worn: &Item, stats: &Stats, want: &[String], not: &[String], move_first: bool) -> Value {
    compare_with(new, worn, stats, want, not, move_first, &[])
}

/// How much the build's "not" still counts (a little better than nothing).
const NOT_WEIGHT: f64 = 0.25;

pub fn compare_with(new: &Item, worn: &Item, stats: &Stats, want: &[String], not: &[String], move_first: bool, uses: &[String]) -> Value {
    type Lines = std::collections::BTreeMap<String, (f64, String)>;
    let lines = |it: &Item| -> Lines {
        let mut m = Lines::new();
        for l in &it.mods {
            // 2.1.39: the piece's own defence % is in its values already – not counted twice.
            if local_defence(it, l, stats) {
                continue;
            }
            // 2.1.54 (A4): a rune's line only when the player wants them counted.
            if is_rune_line(l) && !runes_count() {
                continue;
            }
            let e = m.entry(norm(l)).or_insert((0.0, l.clone()));
            e.0 += line_value(l);
        }
        for (k, v) in &it.defence {
            m.insert(format!("defence:{k}"), (*v, k.clone()));
        }
        for p in &it.props {
            m.insert(format!("prop:{}", p.key), (p.value, p.line.clone()));
        }
        m
    };
    let (a, b) = (lines(new), lines(worn));
    // 2.1.46 (Loyd live, Skelett-Scharfschütze): for a minion build the minions' values count most –
    // "+1 zur Stufe aller Kreaturen-Fertigkeiten" first, spirit, the minions' damage, speed and life;
    // more spell damage does next to nothing for it.
    let minions = want.iter().any(|w| w == "minion");
    let weight = |key: &str, line: &str, it: &Item| -> f64 {
        if let Some(k) = key.strip_prefix("defence:") {
            return if want.iter().any(|w| w == k) { 3.0 } else { 1.0 };
        }
        if let Some(p) = key.strip_prefix("prop:") {
            return match p {
                "dps" if want.iter().any(|w| w == "attack") => 3.0,
                "dps" if not.iter().any(|w| w == "attack") => NOT_WEIGHT,
                "dps" => 1.5,
                // The skill the build uses counts most; another one is still a skill.
                s if s.starts_with("skill:") => if uses.iter().any(|u| u == &s["skill:".len()..]) || (minions && granted_fits(&s["skill:".len()..], &[], want)) { 3.0 } else { 1.0 },
                "flask:amount" => 3.0,
                "charm:duration" => 2.0,
                "uses" => 1.5,
                // 2.1.39: spirit carries minions and auras.
                "spirit" if want.iter().any(|w| w == "minion" || w == "spirit") => 3.0,
                _ => 1.0,
            };
        }
        let tags = stats.tags(line, &it.lang);
        // 2.1.39: also what does nothing for the build (bleeding for a witch).
        if tags.iter().any(|t| not.contains(t)) || useless(line, stats, &it.lang, want, not).is_some() {
            return NOT_WEIGHT;
        }
        let w = stats.explain(line, &it.lang, "en").map_or(1, |(_, _, w)| w.max(1)) as f64;
        if minions {
            if minion_levels(line, stats, &it.lang) {
                return 4.5;
            }
            if tags.iter().any(|t| t == "minion") {
                return (w * 1.5).max(3.0);
            }
            if tags.iter().any(|t| t == "spell") && !want.iter().any(|t| t == "spell") {
                return NOT_WEIGHT;
            }
        }
        if tags.iter().any(|t| want.contains(t)) { w * 1.5 } else { w }
    };
    let mut diffs: Vec<(f64, Value)> = Vec::new();
    let mut score = 0.0;
    // How many lines got better or worse (the one-line summary, TEST-18);
    // lines the build does not want do not count.
    let (mut gains, mut losses) = (0u32, 0u32);
    // 2.1.39: the reason in words – what counts, with its numbers; what the build hardly needs.
    let wants_def = want.iter().any(|w| ["es", "evasion", "armour"].contains(&w.as_str()));
    let mut reasons: Vec<(f64, f64, Value)> = Vec::new();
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
        if w > NOT_WEIGHT {
            if d > 0.0 { gains += 1 } else { losses += 1 }
        }
        let share = if va > 0.0 && vb > 0.0 { d / va.max(vb) } else { d.signum() };
        score += w * share;
        let shown = match k.strip_prefix("defence:") {
            Some(def) => json!({ "defence": def, "diff": d.round() }),
            None if k == "prop:dps" => json!({ "prop": "dps", "diff": d.round() }),
            None if va > 0.0 && vb > 0.0 => json!({ "line": la, "was": lb, "diff": (d * 10.0).round() / 10.0 }),
            None => json!({ "line": line, "only": if va > 0.0 { "new" } else { "worn" } }),
        };
        diffs.push((w * share.abs(), json!({ "up": d > 0.0, "shown": shown, "w": w })));
        let def = k.strip_prefix("defence:");
        let name: Option<String> = match def {
            Some(dk) => Some(dk.to_string()),
            None if k == "prop:dps" => Some("dps".into()),
            None if minions && minion_levels(line, stats, &it.lang) => Some("minionLevels".into()),
            None if k.starts_with("prop:") || on_you(line) => None,
            None => stats.tags(line, &it.lang).first().map(|t| if t == "res" { res_kind(line).map_or_else(|| t.clone(), |r| format!("res:{r}")) } else { t.clone() }),
        };
        let meh = w <= NOT_WEIGHT || def.is_some_and(|dk| wants_def && !want.iter().any(|x| x == dk));
        let both = va > 0.0 && vb > 0.0 && (def.is_some() || !k.starts_with("prop:") || k == "prop:dps");
        let r = |v: f64| (v * 10.0).round() / 10.0;
        // 2.3.1: spirit and a granted skill by their name, whole („Gewährt Fertigkeit: Stufe 5 Skelettkrieg“ was cut off).
        let gift = match k.strip_prefix("prop:") {
            Some("spirit") => json!({ "spirit": true }),
            Some(p) if p.starts_with("skill:") => granted_words(line).map_or(Value::Null, |(n, l)| json!({ "skill": n, "level": l, "old": (vb > 0.0 && va > 0.0).then_some(vb) })),
            _ => Value::Null,
        };
        reasons.push((w, share.abs(), json!({ "up": d > 0.0, "name": name, "gift": gift, "gone": !(va > 0.0 && vb > 0.0), "line": line, "new": both.then(|| r(va)), "old": both.then(|| r(vb)), "meh": meh })));
    }
    // The ones that count most first, at most eight.
    diffs.sort_by(|x, y| y.0.total_cmp(&x.0));
    // 2.1.38: a flask or charm is better by any clear step (a charm 4 s instead of 3 s).
    let step = if new.flask().is_some() { 0.2 } else { 0.8 };
    let mut verdict = if score >= step { "better" } else if score <= -step { "worse" } else { "same" };
    // 2.1.38: an empty place – anything that gives something is better than nothing.
    let empty = |it: &Item| it.mods.is_empty() && it.defence.is_empty() && it.props.is_empty();
    if empty(worn) && !empty(new) {
        verdict = "better";
        score = score.max(1.0);
    } else if empty(new) && !empty(worn) {
        verdict = "worse";
        score = score.min(-1.0);
    }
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
    // 2.1.39: what matters most first; at most two gains, two losses, three "hardly needed".
    reasons.sort_by(|x, y| y.0.total_cmp(&x.0).then(y.1.total_cmp(&x.1)));
    let pick = |up: bool, min: f64| reasons.iter().filter(|(w, _, v)| v["up"] == up && v["meh"] == false && *w >= min).take(2).map(|(_, _, v)| v.clone()).collect::<Vec<_>>();
    let mut meh: Vec<String> = Vec::new();
    for (_, _, v) in &reasons {
        if let Some(n) = v["name"].as_str().filter(|_| v["meh"] == true) {
            if !meh.iter().any(|m| m == n) && meh.len() < 3 {
                meh.push(n.to_string());
            }
        }
    }
    let reason = json!({ "up": pick(true, 1.0), "down": pick(false, 1.5), "meh": meh });
    // 2.1.54 (A4): the runes of both apart, and the free sockets (a plus: room for a rune).
    let runes = |it: &Item| it.mods.iter().filter(|l| is_rune_line(l)).cloned().collect::<Vec<_>>();
    let sock = |it: &Item| sockets(it).map(|(t, f)| json!({ "total": t, "free": f }));
    let rune_part = json!({ "new": runes(new), "worn": runes(worn), "counted": runes_count(), "newSockets": sock(new), "wornSockets": sock(worn) });
    json!({ "verdict": verdict, "gains": gains, "losses": losses, "score": (score * 10.0).round() / 10.0, "move": mv, "diffs": diffs.into_iter().take(8).map(|(_, v)| v).collect::<Vec<_>>(), "reason": reason, "newRarity": new.rarity.key(), "wornRarity": worn.rarity.key(), "runes": rune_part })
}

/// 2.1.46: "+1 zur Stufe aller Kreaturen-Fertigkeiten" – levels for every minion skill.
pub fn minion_levels(line: &str, stats: &Stats, lang: &str) -> bool {
    stats.exact(line, lang).is_some_and(|(k, _, _)| k == "skillLevels") && stats.tags(line, lang).iter().any(|t| t == "minion")
}

/// 2.1.46 (Loyd live: the worn sceptre made better with an orb – new name, "Besser als deine jetzige
/// Waffe – anlegen"): the same piece after an orb. Same item class and item level, the same skill
/// granted, and every line it had with an own roll (not a rune or implicit) still there, more lines now.
/// A plain (normal) piece is never taken for one – two drops of one base would look the same.
pub fn upgraded_from(new: &Item, worn: &Item) -> bool {
    let own = |it: &Item| it.mods.iter().map(|m| strip_ranges(m.trim())).filter(|m| !m.trim_end().ends_with(')')).collect::<Vec<_>>();
    let (n, w) = (own(new), own(worn));
    let skill = |it: &Item| granted(it).map(|(s, l)| (s.to_lowercase(), l));
    new.text.trim() != worn.text.trim()
        && new.class == worn.class
        && new.level.is_some()
        && new.level == worn.level
        && !w.is_empty()
        && n.len() > w.len()
        && w.iter().all(|m| n.contains(m))
        && skill(new) == skill(worn)
        && !new.unidentified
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
    // 2.1.38: the place was empty (nothing kept there) – compared with nothing.
    // 2.3.2: a ring no better than the one known, the other hand unknown – no sure answer either.
    let empty = worn["empty"].as_bool().unwrap_or(false) || (worn["unknown"].is_number() && cmp != Some("better"));
    let flask = card["flask"].is_string();
    // 2.1.38c: the weapon's kind must be one the build (or, without one, the class) uses –
    // unless it grants a skill the build uses.
    let weapon_no = card["weaponFits"] == false && !card["skillForBuild"].is_string();
    // 2.1.46: a focus or shield where the minion build holds its sceptre.
    let off_no = card["offNeeds"].is_string();
    // 2.1.47: a two-hander takes the sceptre the minion build needs (its spirit holds the minions).
    let lost_needed = card["worn"]["lostOff"]["needed"].as_bool().unwrap_or(false);
    let mv = &worn["compare"]["move"];
    let move_gain = mv.is_object() && !mv["lost"].as_bool().unwrap_or(false);
    let move_boots = b("boots") && b("campaign") && card["valuable"].as_array().is_some_and(|v| v.iter().any(|x| x == "moveSpeed"));
    let price_ok = price["state"] == "ok";
    // 2.1.48b (Loyd's test: "Median ~5 Erhabene (unsicher, 1 Angebot)" over "beim Händler verkaufen"): a
    // trade price of 1 Exalted or more is never "to a vendor" – also with few offers or similar items only.
    let some = price_ok && super::price::worth(&price["typical"], super::price::FEW_OFFERS);
    let weak = some && !price["worth"].as_bool().unwrap_or(false);
    let worth = price_ok && price["worth"].as_bool().unwrap_or(false) || some;
    let unique = s("rarity") == Some("unique");
    let not_worse = cmp != Some("worse");
    let bad_fit = matches!(fit, "bad" | "part");
    // Without a build: the class's usual wants decide what may be worn (never shown on top).
    let eff = if top.is_some() { fit } else { card["classFit"]["verdict"].as_str().unwrap_or("") };
    // 2.1.38c (TEST: a spear for a minion witch was "Anlegen – der Platz ist frei"):
    // a free place only for a piece that fits (no attribute or property against it);
    // worn only when it does not go against the build or class at all.
    let has_against = |v: &Value| v["bad"].as_array().is_some_and(|b| !b.is_empty());
    let against = if top.is_some() { has_against(&card["fit"]) } else { has_against(&card["classFit"]) };
    // A weapon of a kind the build uses (or one we cannot tell): its kind decides, not its
    // stats – a plain wand fills an empty hand of a wand build.
    let weapon_kind_ok = b("weapon") && !weapon_no;
    let may_wear = !weapon_no && !off_no && !lost_needed && (weapon_kind_ok || (eff != "bad" && !(empty && against)));
    // (recommendation, head, reason, the build's words after it, the price in the head)
    let (v, head, mut why, fits, with_price): (&str, &str, &str, bool, bool) = if base == "identify" || !b("wearable") {
        (base, base, s("why").unwrap_or(""), false, false)
    } else if same {
        // Worn now: kept until something better comes – never sold or thrown away.
        ("keepWorn", "keepWorn", "worn", true, false)
    } else if off_no {
        if top.is_some() {
            top = Some("bad");
        }
        // 2.1.53: why – a minion build's sceptre, a bow's quiver, a two-hander, a quiver without a bow.
        let why = match card["offNeeds"].as_str() {
            Some("bow") => "offBow",
            Some("two") => "offTwo",
            Some("noBow") => "offNoBow",
            _ => "offSceptre",
        };
        if worth { ("trade", "trade", why, false, true) } else { ("sell", "sell", why, false, false) }
    } else if lost_needed {
        if top.is_some() {
            top = Some("bad");
        }
        if worth { ("trade", "trade", "lostSceptre", false, true) } else { ("sell", "sell", "lostSceptre", false, false) }
    } else if weapon_no {
        // The wrong kind of weapon: never worn, said why (the build's kinds below).
        if top.is_some() {
            top = Some("bad");
        }
        if worth { ("trade", "trade", "weaponNoFit", false, true) } else { ("sell", "sell", "weaponNoFit", false, false) }
    } else if empty && !flask && base != "trash" {
        // 2.1.50 (NACHTEST 50b-1, "Himmlische Spule" without a build: an iron ring's attack damage made it
        // "against" a witch's class – "Verkaufen" on top): nothing kept for the place is never a sure answer.
        // Always the question; whether it fits (the build) stands under it, the price in its own box.
        // "Verkaufen" only when sure: a kept piece is better, or the item is little good for anyone.
        // A piece that may be worn: "für jetzt ja" under the question (as before); one against the build: "✗".
        if may_wear && matches!(top, Some("part" | "bad")) {
            top = Some("now");
        }
        (if may_wear { "wear" } else { "keep" }, "wearEmpty", "wearEmptyWhy", false, false)
    } else if move_gain && may_wear {
        // More movement speed in the campaign wins; it counts for every build.
        if top == Some("bad") {
            top = Some("part");
        }
        if top == Some("part") {
            top = Some("now");
        }
        ("wear", if empty { "wearEmpty" } else { "wear" }, "moveWins", false, false)
    } else if cmp == Some("better") && may_wear {
        // 2.1.38: better than what you wear now → wear it, even if it is not
        // ideal for the build in the long run (then what to look for) – never
        // "sell" (TEST: a wand better than the worn one was "Nein, verkaufen").
        // Top and recommendation agree: "≈ Teilweise" never over "Anlegen" – for now
        // it is the better piece ("✓ Für jetzt ja").
        if matches!(top, Some("part") | Some("bad")) {
            top = Some("now");
        }
        let head = if empty { "wearEmpty" } else if b("weapon") { "wearBetterWeapon" } else if flask { "wearBetterFlask" } else { "wearBetter" };
        let why = if empty { "wearEmptyWhy" } else if bad_fit { "wearNotIdeal" } else if flask { "flaskBetter" } else { "wearWhy" };
        ("wear", head, why, false, false)
    } else if (cmp == Some("better") || move_gain) && !flask {
        // 2.1.38c: better in numbers, but against the build or the class (a Str armour
        // for a witch, a free place for a piece that does not fit): not worn.
        if top == Some("part") {
            top = Some("bad");
        }
        let why = if b("hasBuild") { if worth { "tradeWhyNo" } else { "fitSell" } } else { "classSell" };
        if worth { ("trade", "trade", why, true, true) } else { ("sell", "sell", why, true, false) }
    } else if flask {
        // 2.1.38: flasks and charms by what they do, not by the build.
        if cmp == Some("same") {
            ("keep", "flaskSame", "flaskSameWhy", false, false)
        } else if worth {
            ("trade", "trade", "flaskWorse", false, true)
        } else {
            ("sell", "sell", "flaskWorse", false, false)
        }
    } else if cmp == Some("same") && !worth && fit != "good" {
        // About as good as yours: no need to swap.
        ("sell", "sell", "sameSell", true, false)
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
        // 2.1.48: the price is asked only on a click – without it, nothing said about the trade site.
        ("keepSpare", "keepSpare", if price_ok { "keepSpareWhy" } else { "keepSpareAsk" }, true, false)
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
    // 2.1.48b: an unsure price (few offers, similar items): "Für deinen Build nichts – im Handel ~X wert (unsicher)".
    if weak && v == "trade" && matches!(why, "tradeWhyNo" | "tradeWhy" | "fitSell" | "classSell") {
        why = if b("hasBuild") { "tradeSome" } else { "tradeSomeNoBuild" };
    }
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

    fn made(class: &str, rarity: &str, level: u32, mods: &str) -> Item {
        let two = if rarity == "Rare" { "Dread Track\n" } else { "" };
        parse(&format!("Item Class: {class}\nRarity: {rarity}\n{two}Test Piece\n--------\nItem Level: {level}\n--------\n{mods}\n")).unwrap()
    }

    /// Loyd's game test of 26.12. (picture 5): „Wertvolle Eigenschaften – evtl. aufheben oder verkaufen“ over a spear of item
    /// level 2 with 1 to 6 lightning damage – and below it „lohnt sich selten“. „Wertvoll“ only with really high values.
    #[test]
    fn worth_something_only_with_really_high_values() {
        let s = stats();
        // The game's own text of that spear (Ctrl+Alt+C form).
        let spear = parse("Gegenstandsklasse: Speere\nSeltenheit: Magisch\nSummender Hartholz-Speer der Aufnahme\n--------\nPhysischer Schaden: 5-9\nBlitzschaden: 1-6 (lightning)\nKritische Trefferchance: 5.00%\nAngriffe pro Sekunde: 1.60\n--------\nGegenstandsstufe: 2\n--------\nGewährt Fertigkeit: Speerwurf\n--------\n{ Präfix-Modifikator \"Summender\" (Level: 10) — Schaden, Elementar, Blitz, Angriff }\nFügt 1 bis 6(4-6) Blitzschaden hinzu\n{ Suffix-Modifikator \"der Aufnahme\" (Level: 8) — Mana }\nErhaltet 3(2-3) Mana pro getötetem Gegner\n").unwrap();
        let c = card_json(&spear, &s, "de");
        assert_eq!((c["precious"].as_bool(), c["verdict"].as_str(), c["valuable"].as_array().map(Vec::len)), (Some(false), Some("trash"), Some(0)), "{c}");
        let weak: [(&str, &str, u32, &str); 24] = [
            ("Spears", "Magic", 2, "Adds 1 to 6 Lightning Damage"),
            ("Bows", "Magic", 11, "Adds 3 to 5 Cold Damage"),
            ("Swords", "Magic", 60, "Adds 6 to 10 Physical Damage"),
            ("Rings", "Magic", 5, "+8 to maximum Life"),
            ("Rings", "Magic", 80, "+22 to maximum Life"),
            ("Boots", "Magic", 40, "10% increased Movement Speed"),
            ("Gloves", "Magic", 30, "+7% to Fire Resistance"),
            ("Gloves", "Magic", 70, "+18% to Cold Resistance\n+30 to Accuracy Rating"),
            ("Maces", "Magic", 15, "25% increased Physical Damage"),
            ("Axes", "Rare", 25, "48% increased Physical Damage\n+12 to Strength"),
            ("Helmets", "Rare", 20, "+14 to maximum Life\n+9% to Lightning Resistance\n+18 to maximum Mana"),
            ("Body Armours", "Rare", 65, "+35 to maximum Life\n+15% to Fire Resistance\n+20 to Stun Threshold"),
            ("Amulets", "Magic", 12, "+12 to maximum Mana\n+6 to Intelligence"),
            ("Amulets", "Rare", 45, "+1 to Level of all Spell Skills\n+30 to maximum Mana"),
            ("Belts", "Magic", 33, "+16 to Strength\n+25 to maximum Life"),
            ("Wands", "Magic", 9, "16% increased Spell Damage"),
            ("Wands", "Rare", 40, "35% increased Spell Damage\n9% increased Cast Speed"),
            ("Quivers", "Magic", 22, "Adds 1 to 4 Physical Damage to Attacks"),
            ("Shields", "Magic", 18, "+20 to Armour"),
            ("Boots", "Rare", 50, "15% increased Movement Speed\n+10% to Chaos Resistance"),
            ("Rings", "Rare", 55, "9% increased Rarity of Items found\n+20% to Fire Resistance"),
            ("Sceptres", "Magic", 25, "+15 to Spirit"),
            ("Bows", "Magic", 70, "+1.5% to Critical Hit Chance"),
            ("Daggers", "Magic", 3, "Gain 3 Mana per enemy killed\n5% increased Light Radius"),
        ];
        for (class, rarity, level, mods) in weak {
            let c = card_json(&made(class, rarity, level, mods), &s, "de");
            assert_eq!(c["precious"], false, "{class} {level}: {mods}\n{c}");
        }
        let strong: [(&str, &str, u32, &str); 24] = [
            ("Bows", "Magic", 78, "155% increased Physical Damage"),
            ("Crossbows", "Rare", 75, "Adds 30 to 55 Physical Damage\n+12 to Dexterity"),
            ("Spears", "Magic", 80, "Adds 5 to 180 Lightning Damage"),
            ("Boots", "Magic", 82, "35% increased Movement Speed"),
            ("Boots", "Rare", 70, "30% increased Movement Speed\n+60 to maximum Life"),
            ("Amulets", "Magic", 77, "+3 to Level of all Minion Skills"),
            ("Amulets", "Rare", 60, "+2 to Level of all Spell Skills\n+40 to maximum Mana"),
            ("Wands", "Magic", 81, "+5 to Level of all Spell Skills"),
            ("Sceptres", "Rare", 80, "+52 to Spirit\n+20 to Intelligence"),
            ("Body Armours", "Rare", 78, "+140 to maximum Life\n+42% to Fire Resistance"),
            ("Helmets", "Rare", 80, "+110 to maximum Life\n+38% to Cold Resistance\n+36% to Lightning Resistance"),
            ("Rings", "Rare", 75, "+95 to maximum Life\n26% increased Rarity of Items found"),
            ("Rings", "Rare", 79, "+16% to all Elemental Resistances\n+130 to maximum Mana"),
            ("Gloves", "Rare", 80, "Adds 12 to 22 Physical Damage to Attacks\n20% increased Attack Speed"),
            ("Belts", "Rare", 74, "+120 to maximum Life\n+24% to Chaos Resistance"),
            ("Staves", "Rare", 80, "110% increased Spell Damage\n30% increased Cast Speed"),
            ("Quivers", "Rare", 76, "Adds 14 to 24 Physical Damage to Attacks\n38% increased Critical Hit Chance"),
            ("Shields", "Rare", 77, "95% increased Armour\n+100 to maximum Life"),
            ("Amulets", "Rare", 78, "+45 to Spirit\n+30 to Strength"),
            ("Gloves", "Magic", 81, "+100 to maximum Life\n+44% to Lightning Resistance"),
            ("Bows", "Rare", 80, "+4.4% to Critical Hit Chance\n22% increased Attack Speed"),
            ("Body Armours", "Rare", 82, "100% increased Energy Shield\n+80 to maximum Energy Shield"),
            ("Swords", "Rare", 79, "170% increased Physical Damage\nAdds 20 to 38 Physical Damage"),
            ("Two Hand Maces", "Magic", 68, "Adds 45 to 80 Fire Damage"),
        ];
        for (class, rarity, level, mods) in strong {
            let c = card_json(&made(class, rarity, level, mods), &s, "de");
            assert_eq!(c["precious"], true, "{class} {level}: {mods}\n{c}");
        }
        // The page says it only then, and never „lohnt sich selten“ under it.
        let page = include_str!("item.html");
        assert!(page.contains("const valuable = !!it.precious || r.v === \"trade\";") && page.contains("s.item.precious ? t.pMagicHigh : t.pMagic"));
        assert_eq!(page.matches("Wertvolle Eigenschaften").count(), 1);
    }

    /// The same picture: „Weniger Wille + Gewährt Fertigkeit: Stufe 5 Skelettkrieg.“ – a name is never cut, and what is
    /// lost as a whole is said by its name.
    #[test]
    fn a_lost_skill_is_named_whole() {
        let s = stats();
        let sceptre = parse("Gegenstandsklasse: Zepter\nSeltenheit: Selten\nRunen-Weber\nRasselndes Zepter\n--------\nWille: 117\n--------\nErfordert: Stufe 1\n--------\nGegenstandsstufe: 15\n--------\nGewährt Fertigkeit: Stufe 5 Skelettkrieger\n--------\n+45 zu maximalem Mana\n").unwrap();
        let spear = parse("Gegenstandsklasse: Speere\nSeltenheit: Magisch\nSummender Speer\n--------\nPhysischer Schaden: 5-9\nAngriffe pro Sekunde: 1.60\n--------\nGegenstandsstufe: 2\n--------\nFügt 1 bis 6 Blitzschaden hinzu\n").unwrap();
        let want = ["minion".to_string(), "spirit".to_string()];
        let c = compare(&spear, &sceptre, &s, &want, &[], false);
        assert_eq!(c["verdict"], "worse");
        let down = c["reason"]["down"].as_array().unwrap();
        let skill = down.iter().find(|x| x["gift"]["skill"].is_string()).unwrap_or_else(|| panic!("{c}"));
        assert_eq!((skill["gift"]["skill"].as_str(), skill["gift"]["level"].as_u64(), skill["gone"].as_bool()), (Some("Skelettkrieger"), Some(5), Some(true)));
        assert!(down.iter().any(|x| x["gift"]["spirit"] == true && x["gone"] == true), "{c}");
        let page = include_str!("item.html");
        for w in ["rLose: \"Du verlierst\"", "rLose: \"You lose\"", "rLose: \"Tu perds\""] {
            assert!(page.contains(w), "{w}");
        }
        assert!(!page.contains("|| \"\").slice(0, 40)") && !page.contains("|| \"\").slice(0, 30)"), "never cut in a word");
    }

    /// 2.1.51b (TEST-51): weapon set II was kept as „Du kannst diesen Gegenstand nicht benutzen. Seine
    /// Eigenschaften werden ignoriert.“ – the game's warning line is never the name (DE/EN/FR, at the
    /// top or as a section of its own).
    #[test]
    fn the_games_warning_line_is_never_the_name() {
        let de = "Gegenstandsklasse: Zauberstäbe\nSeltenheit: Selten\nDu kannst diesen Gegenstand nicht benutzen. Seine Eigenschaften werden ignoriert.\nDüsterer Stab\nZauberstab der Asche\n--------\nGegenstandsstufe: 22\n--------\n+1 zu Stufe aller Zauberfertigkeiten\n";
        let it = parse(de).unwrap();
        assert_eq!((it.name.as_str(), it.base.as_deref()), ("Düsterer Stab", Some("Zauberstab der Asche")));
        let own = "Gegenstandsklasse: Zauberstäbe\nSeltenheit: Selten\nDüsterer Stab\nZauberstab der Asche\n--------\nDu kannst diesen Gegenstand nicht benutzen. Seine Eigenschaften werden ignoriert.\n--------\nGegenstandsstufe: 22\n--------\n+1 zu Stufe aller Zauberfertigkeiten\n";
        let en = "Item Class: Wands\nRarity: Rare\nYou cannot use this item. Its stats will be ignored\n--------\nGloom Twig\nAttuned Wand\n--------\nItem Level: 22\n";
        let fr = "Classe d'objet: Baguettes\nRareté: Rare\nVous ne pouvez pas utiliser cet objet. Ses propriétés seront ignorées.\nBrindille sombre\nBaguette\n--------\nNiveau de l'objet: 22\n";
        for (t, name) in [(own, "Düsterer Stab"), (en, "Gloom Twig"), (fr, "Brindille sombre")] {
            assert_eq!(parse(t).unwrap().name, name);
        }
        assert_eq!(parse(own).unwrap().level, Some(22), "the sections after it as before");
        assert!(!parse(de).unwrap().text.contains("nicht benutzen"), "not kept either");
    }

    // Item texts as the game copies them (shapes: the game's client strings;
    // property texts: GGG's trade site in each language).
    const BOOTS_EN: &str = "Item Class: Boots\r\nRarity: Rare\r\nDread Trail\r\nLaced Boots\r\n--------\r\nEvasion Rating: 72 (augmented)\r\n--------\r\nRequires: Level 22, 31 Dex\r\n--------\r\nItem Level: 27\r\n--------\r\n+28 to maximum Life\r\n+24% to Cold Resistance\r\n20% increased Movement Speed\r\n+11 to Dexterity\r\n";
    const BOOTS_DE: &str = "Gegenstandsklasse: Stiefel\nSeltenheit: Selten\nGrabes Pfad\nGeschnürte Stiefel\n--------\nAusweichwert: 72 (augmentiert)\n--------\nErfordert: Stufe 22, 31 Ges\n--------\nGegenstandsstufe: 27\n--------\n+28 zu maximalem Leben\n+24% zu Kältewiderstand\n20% erhöhte Bewegungsgeschwindigkeit\n+11 zu Geschick\n";
    const BOOTS_FR: &str = "Classe d'objet: Bottes\nRareté: Rare\nSentier funeste\nBottes lacées\n--------\nÉvasion: 72 (augmenté)\n--------\nPrérequis: Niveau 22, 31 Dex\n--------\nNiveau de l'objet: 27\n--------\n+28 de Vie maximale\n+24% à la Résistance au froid\n20% d'Augmentation de la Vitesse de déplacement\n+11 de Dextérité\n";

    // 2.1.38 (TEST, Skelett-Build Infernalistin): a worn wand without stats against
    // one with +18 % spell damage, +19 mana, +1 to lightning spells and another skill.
    const WAND_PLAIN: &str = "Gegenstandsklasse: Zauberstäbe\nSeltenheit: Normal\nVerkümmerter Zauberstab\n--------\nErfordert: Stufe 1, 11 Int\n--------\nGegenstandsstufe: 5\n--------\nGewährt Fertigkeit: Stufe 1 Chaosblitz\n";
    const WAND_SPARK: &str = "Gegenstandsklasse: Zauberstäbe\nSeltenheit: Magisch\nZauberstab der Funken\n--------\nErfordert: Stufe 8, 22 Int\n--------\nGegenstandsstufe: 12\n--------\nGewährt Fertigkeit: Stufe 3 Funken\n--------\n18% erhöhter Zauberschaden\n+19 zu maximalem Mana\n+1 auf die Stufe aller Blitz-Zauberfertigkeiten\n";
    const LIFE_BIG: &str = "Item Class: Life Flasks\nRarity: Normal\nMedium Life Flask\n--------\nRecovers 140 Life over 3.00 Seconds\nConsumes 10 of 60 Charges on use\nCurrently has 60 Charges\n--------\nRequires: Level 10\n--------\nItem Level: 12\n--------\nRight click to drink. Can only hold charges while in belt. Refill at Wells or by killing monsters.\n";
    const LIFE_SMALL: &str = "Item Class: Life Flasks\nRarity: Normal\nLesser Life Flask\n--------\nRecovers 80 Life over 3.00 Seconds\nConsumes 10 of 60 Charges on use\nCurrently has 60 Charges\n--------\nItem Level: 3\n--------\nRight click to drink. Can only hold charges while in belt. Refill at Wells or by killing monsters.\n";
    const LIFE_DE: &str = "Gegenstandsklasse: Lebensfläschchen\nSeltenheit: Magisch\nMittleres Lebensfläschchen des Arztes\n--------\nStellt über 3,00 Sekunden 140 Leben wieder her\nVerbraucht 10 von 60 Ladungen bei Benutzung\n--------\nGegenstandsstufe: 12\n--------\n25% erhöhte Wiederherstellungsmenge\n";
    const CHARM_LONG: &str = "Item Class: Charms\nRarity: Normal\nThawing Charm\n--------\nLasts 4.00 Seconds\nConsumes 20 of 40 Charges on use\nCurrently has 40 Charges\n--------\nItem Level: 10\n--------\nUsed when you become Frozen\n";
    const CHARM_SHORT: &str = "Item Class: Charms\nRarity: Normal\nThawing Charm\n--------\nLasts 3.00 Seconds\nConsumes 20 of 40 Charges on use\nCurrently has 40 Charges\n--------\nItem Level: 5\n--------\nUsed when you become Frozen\n";

    fn minion_build() -> (Vec<String>, Vec<String>) {
        let v = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        (v(&["es", "int", "minion", "spirit"]), v(&["str", "dex", "attack", "melee", "projectile"]))
    }

    /// The card as mod.rs builds it, for one item against the piece worn (None: an empty place).
    fn rec_for(new: &Item, worn: Option<&Item>, price: &Value) -> Value {
        let s = stats();
        let (want, not) = minion_build();
        let flask = new.flask().is_some();
        let mut card = card_json(new, &s, "de");
        let nothing = Item::nothing(new);
        let cmp = compare_with(new, worn.unwrap_or(&nothing), &s, &want, &not, true, &["funken".to_string()][..0]);
        card["hasBuild"] = json!(!flask);
        card["weapon"] = json!(new.weapon());
        card["flask"] = if flask { json!("x") } else { json!(null) };
        if !flask {
            card["fit"] = fit(new, &s, &want, &not).unwrap_or_default();
        }
        card["worn"] = json!({ "same": false, "empty": worn.is_none(), "compare": cmp });
        recommend(&card, price)
    }

    #[test]
    fn a_granted_skill_is_read_in_three_languages() {
        assert_eq!(granted_skill("Grants Skill: Level 5 Spark"), Some(("spark".into(), 5)));
        assert_eq!(granted_skill("Gewährt Fertigkeit: Stufe 1 Chaosblitz"), Some(("chaosblitz".into(), 1)));
        assert_eq!(granted_skill("Octroie la compétence : Niveau 3 Étincelles"), Some(("étincelles".into(), 3)));
        assert_eq!(granted_skill("Physical Damage: 5-10"), None);
        let w = parse(WAND_SPARK).unwrap();
        assert!(w.weapon() && w.props.iter().any(|p| p.key == "skill:funken" && p.value == 3.0), "{:?}", w.props);
    }

    /// 2.1.38: always against the piece in the same place, the same answer
    /// whichever of the two is checked; better than yours → wear, never sell.
    #[test]
    fn the_better_wand_wins_whichever_is_checked() {
        let s = stats();
        let (want, not) = minion_build();
        let (plain, spark) = (parse(WAND_PLAIN).unwrap(), parse(WAND_SPARK).unwrap());
        let up = compare(&spark, &plain, &s, &want, &not, true);
        let down = compare(&plain, &spark, &s, &want, &not, true);
        assert_eq!((up["verdict"].as_str(), down["verdict"].as_str()), (Some("better"), Some("worse")), "{up} {down}");
        assert_eq!(up["score"].as_f64().unwrap(), -down["score"].as_f64().unwrap(), "one answer, turned round");
        for price in [json!(null), json!({ "state": "ok", "worth": true }), json!({ "state": "ok", "worth": false })] {
            // Spark checked, the plain one worn: wear it – "Besser als deine jetzige Waffe".
            let r = rec_for(&spark, Some(&plain), &price);
            assert_eq!((r["v"].as_str(), r["head"].as_str()), (Some("wear"), Some("wearBetterWeapon")), "{r}");
            assert_ne!(r["top"], "bad", "never ✗ Nein over an Anziehen");
            // The other way round: the plain one checked, Spark worn – never wear it.
            let r = rec_for(&plain, Some(&spark), &price);
            assert!(["sell", "trash", "trade"].contains(&r["v"].as_str().unwrap()), "{r}");
        }
        // The same piece again (another copy): about the same – no swap.
        let same = compare(&spark, &parse(WAND_SPARK).unwrap(), &s, &want, &not, true);
        assert_eq!(same["verdict"], "same");
        let r = rec_for(&spark, Some(&parse(WAND_SPARK).unwrap()), &json!(null));
        assert_ne!(r["v"], "wear");
    }

    /// 2.1.50 (NACHTEST 50b-1): nothing kept for the place – always the question on top, with or
    /// without a build, whatever the class or price says; Loyd's ring from the test.
    #[test]
    fn nothing_kept_is_always_the_question() {
        let ring = "Gegenstandsklasse: Ringe\nSeltenheit: Selten\nHimmlische Spule\nEisenring\n--------\nAnforderungen:\nStufe: 7\n--------\nGegenstandsstufe: 7\n--------\nFügt Angriffen 1 bis 4 physischen Schaden hinzu (implicit)\n--------\n+16 zu maximalem Leben\n+9% zu Feuerwiderstand\n";
        let it = parse(ring).unwrap();
        let s = stats();
        let nothing = Item::nothing(&it);
        let cmp = compare_with(&it, &nothing, &s, &[], &[], true, &[]);
        for cls in ["", "witch", "sorceress", "warrior"] {
            for price in [json!(null), json!({ "state": "ok", "worth": false }), json!({ "state": "ok", "worth": true, "typical": { "amount": 5.0, "name": "Exalted" } })] {
                let mut card = card_json(&it, &s, "de");
                card["hasBuild"] = json!(false);
                if !cls.is_empty() {
                    let cv = super::super::builds::Values::of_class(cls);
                    card["classFit"] = fit(&it, &s, &cv.want, &cv.not).unwrap_or_default();
                }
                card["worn"] = json!({ "same": false, "empty": true, "compare": cmp });
                let r = recommend(&card, &price);
                assert_eq!(r["head"], "wearEmpty", "no build, class {cls:?}, price {price}: {r}");
                assert!(r["v"] != "sell" && r["v"] != "trade" && r["v"] != "trash");
            }
        }
        // With a build that does not want it: still the question ("✗ Passt nicht" stands under it).
        let (want, not) = (vec!["es".to_string(), "int".to_string()], vec!["attack".to_string()]);
        let mut card = card_json(&it, &s, "de");
        card["hasBuild"] = json!(true);
        card["fit"] = fit(&it, &s, &want, &not).unwrap_or_default();
        card["worn"] = json!({ "same": false, "empty": true, "compare": cmp });
        assert_eq!(recommend(&card, &json!(null))["head"], "wearEmpty");
        // And the window: the question first, the price never in that line.
        let page = include_str!("item.html");
        assert!(page.find("if (r.head === \"wearEmpty\")").unwrap() < page.find("if (r.v === \"trade\")").unwrap());
    }

    /// An empty place counts as nothing: anything that gives something is better –
    /// 2.1.38c: but only a piece that fits (Dex boots for a minion witch: no).
    #[test]
    fn an_empty_place_is_nothing() {
        for text in [WAND_PLAIN, WAND_SPARK, LIFE_SMALL, CHARM_SHORT] {
            let it = parse(text).unwrap();
            let r = rec_for(&it, None, &json!({ "state": "ok", "worth": false }));
            assert_eq!((r["v"].as_str(), r["head"].as_str()), (Some("wear"), Some("wearEmpty")), "{text} {r}");
        }
        let r = rec_for(&parse(BOOTS_DE).unwrap(), None, &json!({ "state": "ok", "worth": false }));
        assert_ne!(r["v"], "wear", "Dex boots on a free place for an Int build: {r}");
    }

    /// 2.1.38: flasks and charms against the ones worn, not by the build: more per
    /// sip / longer = better; sold only when worse than the one worn.
    #[test]
    fn flasks_and_charms_against_the_ones_worn() {
        let s = stats();
        let (big, small, de) = (parse(LIFE_BIG).unwrap(), parse(LIFE_SMALL).unwrap(), parse(LIFE_DE).unwrap());
        assert_eq!(big.flask(), Some(Flask::Life));
        assert!(big.props.iter().any(|p| p.key == "flask:amount" && p.value == 140.0), "{:?}", big.props);
        assert!(big.props.iter().any(|p| p.key == "uses" && p.value == 6.0), "{:?}", big.props);
        assert!(de.props.iter().any(|p| p.key == "flask:amount" && p.value == 140.0), "German: {:?}", de.props);
        assert!(de.props.iter().any(|p| p.key == "flask:speed" && (p.value - 46.7).abs() < 0.1), "3,00 Sekunden: {:?}", de.props);
        assert_eq!(compare(&big, &small, &s, &[], &[], false)["verdict"], "better");
        assert_eq!(compare(&small, &big, &s, &[], &[], false)["verdict"], "worse");
        assert_eq!(compare(&de, &big, &s, &[], &[], false)["verdict"], "better", "the same flask with more recovered");
        let (long, short) = (parse(CHARM_LONG).unwrap(), parse(CHARM_SHORT).unwrap());
        assert_eq!(long.twice(), Some(Twice::Charm));
        assert_eq!(long.slot_key(3), "charms#3");
        assert_eq!(compare(&long, &short, &s, &[], &[], false)["verdict"], "better");
        assert_eq!(compare(&short, &long, &s, &[], &[], false)["verdict"], "worse");
        for price in [json!(null), json!({ "state": "ok", "worth": false })] {
            let r = rec_for(&big, Some(&small), &price);
            assert_eq!((r["v"].as_str(), r["head"].as_str()), (Some("wear"), Some("wearBetterFlask")), "{r}");
            assert!(r["top"].is_null(), "not by the build");
            assert_eq!(rec_for(&small, Some(&big), &price)["v"], "sell", "worse than yours: sell");
            assert_eq!(rec_for(&small, Some(&parse(LIFE_SMALL).unwrap()), &price)["v"], "keep", "the same: no swap, not sold");
            assert_eq!(rec_for(&long, Some(&short), &price)["v"], "wear");
            assert_eq!(rec_for(&short, Some(&long), &price)["v"], "sell");
        }
        // Never "Nein" by the build for a flask (it was "✗ Nein" for every flask before).
        assert!(rec_for(&big, Some(&small), &json!(null))["fits"] == false);
    }

    /// 2.1.38c: weapon kinds from item classes (DE/EN/FR) and the builds' words.
    #[test]
    fn weapon_kinds_in_three_languages() {
        for (w, k) in [("Zepter", "sceptre"), ("Sceptres", "sceptre"), ("sceptres", "sceptre"), ("Zauberstäbe", "wand"), ("Wands", "wand"), ("Baguettes", "wand"),
            ("Stäbe", "staff"), ("staves", "staff"), ("Kampfstäbe", "quarterstaff"), ("Quarterstaves", "quarterstaff"), ("Speere", "spear"), ("Spears", "spear"),
            ("Lances", "spear"), ("Bögen", "bow"), ("Arcs", "bow"), ("Armbrüste", "crossbow"), ("Crossbows", "crossbow"), ("Zweihandstreitkolben", "mace"),
            ("two-hand-maces", "mace"), ("Hammer", "mace"), ("Talismans", "talisman")] {
            assert_eq!(weapon_kind_of(w), Some(k), "{w}");
        }
        assert_eq!(weapon_kind_of("Carquois"), None, "a quiver is no bow");
        assert_eq!(weapon_kind_of("Ringe"), None);
        // A druid's talisman is a weapon, not a charm.
        let t = parse("Item Class: Talismans\nRarity: Normal\nOak Talisman\n--------\nPhysical Damage: 10-20\nAttacks per Second: 1.20\n--------\nItem Level: 5\n--------\n").unwrap();
        assert_eq!((t.flask(), t.weapon_kind()), (None, Some("talisman")));
    }

    /// 2.1.38c: top and recommendation for every case of a weapon: kind fits or not,
    /// a skill the build uses, a free place, with and without a build.
    #[test]
    fn weapon_kind_and_free_place_rules() {
        let card = |build: bool, fits: Option<bool>, skill: bool, empty: bool, cmp: &str, fit_v: &str, against: bool| {
            let fit = json!({ "verdict": fit_v, "good": [], "bad": if against { json!(["need:str"]) } else { json!([]) }, "all": [] });
            let mut c = json!({ "verdict": "keep", "why": "someGood", "wearable": true, "hasBuild": build, "weapon": fits.is_some(), "rarity": "magic",
                "worn": { "same": false, "empty": empty, "compare": { "verdict": cmp } } });
            if build { c["fit"] = fit } else { c["classFit"] = fit }
            if let Some(f) = fits { c["weaponFits"] = json!(f); }
            if skill { c["skillForBuild"] = json!("Stufe 3 Funken"); }
            c
        };
        let mut n = 0;
        for build in [true, false] {
            for fits in [None, Some(true), Some(false)] {
                for skill in [false, true] {
                    for empty in [false, true] {
                        for cmp in ["better", "same", "worse"] {
                            for fit_v in ["good", "part", "bad"] {
                                for against in [false, true] {
                                    for price in [json!(null), json!({ "state": "ok", "worth": true })] {
                                        let c = card(build, fits, skill, empty, cmp, fit_v, against);
                                        let r = recommend(&c, &price);
                                        let (v, top) = (r["v"].as_str().unwrap(), r["top"].as_str());
                                        let case = format!("{c} → {r}");
                                        if v == "wear" {
                                            assert!(matches!(top, None | Some("good") | Some("now")), "{case}");
                                            assert!(fits != Some(false) || skill, "wrong kind never worn: {case}");
                                            // A weapon of a kind the build uses: its kind decides; anything else:
                                            // never against the build/class, a free place only when it fits.
                                            if fits.is_none() {
                                                assert!(fit_v != "bad", "against the build/class never worn: {case}");
                                                assert!(!(empty && against), "a free place only for a fitting piece: {case}");
                                            }
                                        }
                                        if fits == Some(false) && !skill {
                                            assert!(["sell", "trade"].contains(&v), "{case}");
                                        }
                                        if build && top == Some("part") {
                                            assert_ne!(v, "wear", "{case}");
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
        assert!(n > 800);
        // The weapon's skill is used by the build: worn when better.
        assert_eq!(recommend(&card(true, Some(false), true, false, "better", "part", false), &json!(null))["v"], "wear");
    }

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
    fn every_property_key_has_a_name_in_each_language() {
        // 2.1.48c (Loyd: "gelockerte Suche: Leben, Feuerwiderstand, addedAttackDamage"): every key the stats can give
        // has a shown name in de, en and fr – the window never shows an inner key.
        let v: Value = serde_json::from_str(BUILT_IN).unwrap();
        let mut keys: Vec<String> = vec!["skillLevels".into()];
        for part in ["entries", "families"] {
            for e in v[part].as_array().unwrap() {
                keys.push(e["key"].as_str().unwrap().to_string());
            }
        }
        let page = include_str!("item.html");
        for mark in [" k: { life: \"Leben\",", " k: { life: \"life\",", " k: { life: \"vie\","] {
            let at = page.find(mark).unwrap_or_else(|| panic!("{mark}"));
            let block = &page[at..at + page[at..].find(" }").unwrap()];
            for k in &keys {
                assert!(block.contains(&format!(" {k}: \"")) || block.contains(&format!("{{ {k}: \"")), "{k}: no name in {mark}");
            }
        }
        assert!(!page.contains("t.k[k] || k"), "never the key as a fallback");
        // What a build wants ("tag"): a name in each language too.
        let tags: Vec<&String> = v["tagWords"].as_object().unwrap().keys().filter(|k| !k.starts_with('_')).collect();
        for l in ["\n  de: {", "\n  en: {", "\n  fr: {"] {
            let at = page.find(l).unwrap();
            let t = at + page[at..].find(" tag: {").unwrap();
            let block = &page[t..t + page[t..].find(" }").unwrap()];
            for k in &tags {
                assert!(block.contains(&format!(" {k}: \"")) || block.contains(&format!("{{ {k}: \"")), "tag {k}: no name in {l}");
            }
        }
    }

    #[test]
    fn a_trade_price_is_never_to_a_vendor() {
        // 2.1.48b (Loyd: Klage-Ansporn, "Median ~5 Erhabene (unsicher, 1 Angebot)" and "beim Händler verkaufen").
        let card = json!({ "verdict": "trash", "why": "littleGood", "wearable": true, "hasBuild": true, "rarity": "rare", "fit": { "verdict": "bad" }, "worn": {} });
        let one = json!({ "state": "ok", "worth": false, "unsure": true, "total": 1, "typical": { "amount": 5, "currency": "exalted" } });
        let r = recommend(&card, &one);
        assert_eq!((r["v"].as_str(), r["why"].as_str(), r["price"].as_bool()), (Some("trade"), Some("tradeSome"), Some(true)), "{r}");
        let no_build = json!({ "verdict": "trash", "why": "littleGood", "wearable": true, "hasBuild": false, "rarity": "rare", "fit": {}, "classFit": { "verdict": "bad" }, "worn": {} });
        assert_eq!(recommend(&no_build, &one)["why"], "tradeSomeNoBuild");
        let sure = json!({ "state": "ok", "worth": true, "total": 30, "typical": { "amount": 5, "currency": "exalted" } });
        assert_eq!(recommend(&card, &sure)["why"], "tradeWhyNo", "a sure price: the known words");
        // Under 1 Exalted, or no price: to a vendor (or away) – never "im Handel".
        for p in [json!({ "state": "ok", "worth": false, "total": 1, "typical": { "amount": 0.5, "currency": "exalted" } }), json!({ "state": "ask" }), json!(null)] {
            assert_ne!(recommend(&card, &p)["v"], "trade", "{p}");
        }
        for k in ["tradeSome:", "tradeSomeNoBuild:", "uOne:", "uN:", "pEmpty:", "pLoosen:", "pRelaxed:"] {
            assert_eq!(include_str!("item.html").matches(k).count(), 3, "{k} in de, en, fr");
        }
    }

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
                                        // 2.1.38: better than the piece worn → wear it, never sell –
                                        // 2.1.38c: unless it goes against the build.
                                        if cmp == Some("better") && !same && fit != Some("bad") {
                                            assert_eq!(v, "wear", "better than yours: wear it – {case}");
                                        }
                                        // 2.1.38c: top and recommendation always agree.
                                        if v == "wear" {
                                            assert!(matches!(top, None | Some("good") | Some("now")), "never ≈/✗ over Anlegen – {case}");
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

    /// 2.1.39 (TEST-37, sceptre: "+22" and "+23" to maximum Mana, the game shows "+45"): one line
    /// with the sum and the summed range; different properties and two-number lines stay.
    #[test]
    fn the_same_property_twice_is_one_line() {
        let m = merge_same(vec!["+22(20-25) zu maximalem Mana".into(), "+23(20-25) zu maximalem Mana".into(), "+10 zu Intelligenz".into()]);
        assert_eq!(m, ["+45(40-50) zu maximalem Mana", "+10 zu Intelligenz"]);
        let m = merge_same(vec!["+22 to maximum Mana (implicit)".into(), "+23 to maximum Mana".into()]);
        assert_eq!(m, ["+45 to maximum Mana"]);
        let m = merge_same(vec!["Adds 3 to 7 Fire Damage".into(), "Adds 3 to 7 Fire Damage".into(), "10% increased Spell Damage".into(), "-5% to Fire Resistance".into(), "+5% to Fire Resistance".into()]);
        assert_eq!(m.len(), 5, "two-number lines and different signs stay: {m:?}");
        let it = parse("Gegenstandsklasse: Zepter
Seltenheit: Selten
Runen-Weber
Zepter
--------
Gegenstandsstufe: 12
--------
+22 zu maximalem Mana
+23 zu maximalem Mana
").unwrap();
        assert_eq!(it.mods, ["+45 zu maximalem Mana"]);
    }

    /// 2.1.39 (TEST-37, a not identified Stachelkeule): "Erst identifizieren" only – the item
    /// window says so (no "nichts zu erklären", no 📌: not wearable until identified).
    #[test]
    fn not_identified_says_identify_only() {
        let s = stats();
        let it = parse("Gegenstandsklasse: Einhandstreitkolben
Seltenheit: Selten
Stachelkeule
--------
Gegenstandsstufe: 12
--------
Nicht identifiziert
").unwrap();
        assert!(it.unidentified && !it.wearable() && it.mods.is_empty());
        let c = card_json(&it, &s, "de");
        assert_eq!((c["verdict"].as_str(), c["wearable"].as_bool()), (Some("identify"), Some(false)));
        let page = include_str!("item.html");
        assert!(page.contains("it.verdict !== \"identify\") ul.append(el(\"li\", \"x\", t.none))") && page.contains("t.idFirst"));
    }

    /// 2.1.39 (Loyd's stream, "Schürze von Emiran": 3 of 4 properties shown): every
    /// property, also one without a number; headings, the quote and "Verderbt" stay out;
    /// a bleed line says it does nothing for a witch, the bleed on you helps everyone.
    #[test]
    fn every_property_also_without_a_number() {
        let s = stats();
        let de = "Gegenstandsklasse: Körperrüstungen\nSeltenheit: Einzigartig\nSchürze von Emiran\nEremiten-Gewandung\n--------\nAusweichwert: 21 (augmentiert)\nEnergieschild: 21 (augmentiert)\n--------\nGegenstandsstufe: 2\n--------\n{ Einzigartige Eigenschaft — Verteidigung }\n30(30-50)% erhöhter Energieschild und Ausweichen\n+20(10-20) zu Geschick\nBluten, das Ihr verursacht, ist verschlimmert\n43(60-40)% verkürzte Dauer von Bluten auf Euch\n--------\n\"Bereite die Streckbank vor, Junge. Und sei vorsichtig mit den Haken!\"\n– Die letzten Worte des Foltermeisters\n--------\nVerderbt\n";
        let it = parse(de).unwrap();
        assert_eq!(it.mods.len(), 4, "{:?}", it.mods);
        assert!(it.mods.iter().any(|m| m == "Bluten, das Ihr verursacht, ist verschlimmert"));
        assert!(it.corrupted);
        let en = "Item Class: Body Armours\nRarity: Unique\nApron of Emiran\nHermit Garb\n--------\nEvasion Rating: 21\n--------\nItem Level: 2\n--------\n+20 to Dexterity\nBleeding you inflict is Aggravated\n--------\n\"Prepare the rack, boy.\"\n";
        assert_eq!(parse(en).unwrap().mods, ["+20 to Dexterity", "Bleeding you inflict is Aggravated"]);
        let fr = "Classe d'objet: Armures\nRareté: Unique\nTablier d'Emiran\nX\n--------\nNiveau de l'objet: 2\n--------\n+20 à la Dextérité\nLe Saignement que vous infligez est aggravé\n--------\n";
        assert_eq!(parse(fr).unwrap().mods.len(), 2);
        // A flask's hint in its own section is no property.
        let flask = "Item Class: Life Flasks\nRarity: Normal\nLesser Life Flask\n--------\nRecovers 50 Life over 3 Seconds\n--------\nItem Level: 2\n--------\nRight click to drink. Can only hold charges while in belt.\n--------\n";
        assert!(parse(flask).unwrap().mods.is_empty());
        // For a witch (spells, minions): the bleed does nothing, Dexterity hardly; the bleed on you is fine.
        let want: Vec<String> = ["es", "int", "spell", "minion"].map(String::from).to_vec();
        let not: Vec<String> = ["str", "dex", "attack"].map(String::from).to_vec();
        assert_eq!(useless("Bluten, das Ihr verursacht, ist verschlimmert", &s, "de", &want, &not).map(|x| x.0), Some("bleed"));
        assert_eq!(useless("Bleeding you inflict is Aggravated", &s, "en", &want, &not).map(|x| x.0), Some("bleed"));
        assert_eq!(useless("Le Saignement que vous infligez est aggravé", &s, "fr", &want, &not).map(|x| x.0), Some("bleed"));
        assert_eq!(useless("43(60-40)% verkürzte Dauer von Bluten auf Euch", &s, "de", &want, &not), None);
        assert_eq!(useless("+20(10-20) zu Geschick", &s, "de", &want, &not), Some(("tag", "dex".to_string())));
        assert_eq!(useless("30(30-50)% erhöhter Energieschild und Ausweichen", &s, "de", &want, &not), None, "energy shield helps");
        let warrior: Vec<String> = ["armour", "str", "melee", "attack"].map(String::from).to_vec();
        assert_eq!(useless("Bleeding you inflict is Aggravated", &s, "en", &warrior, &[]), None, "an attacker bleeds them");
    }

    /// 2.1.39 (Loyd's stream: "Bessere Werte: 2, schlechtere: 2 → anziehen!" confused):
    /// the reason with numbers – more energy shield (28 instead of 21) and cold
    /// resistance; evasion, dexterity and bleeding hardly matter for an Infernalist; the
    /// apron's "30 % erhöhter Energieschild und Ausweichen" is in its 21 already (not
    /// counted twice); the same answer whichever of the two is checked.
    #[test]
    fn the_reason_with_numbers() {
        let s = stats();
        let apron = parse("Gegenstandsklasse: Körperrüstungen\nSeltenheit: Einzigartig\nSchürze von Emiran\nEremiten-Gewandung\n--------\nAusweichwert: 21 (augmentiert)\nEnergieschild: 21 (augmentiert)\n--------\nGegenstandsstufe: 2\n--------\n30(30-50)% erhöhter Energieschild und Ausweichen\n+20(10-20) zu Geschick\nBluten, das Ihr verursacht, ist verschlimmert\n43(60-40)% verkürzte Dauer von Bluten auf Euch\n--------\n\"Bereite die Streckbank vor.\"\n").unwrap();
        let robe = parse("Gegenstandsklasse: Körperrüstungen\nSeltenheit: Magisch\nZerrissene Robe der Robbe\n--------\nEnergieschild: 28\n--------\nGegenstandsstufe: 2\n--------\n+10% zu Kältewiderstand\n--------\n").unwrap();
        assert!(local_defence(&apron, "30(30-50)% erhöhter Energieschild und Ausweichen", &s));
        assert!(!local_defence(&robe, "+10% zu Kältewiderstand", &s));
        let want: Vec<String> = ["es", "int", "spell", "minion", "life", "res"].map(String::from).to_vec();
        let not: Vec<String> = ["str", "dex", "attack", "melee", "projectile"].map(String::from).to_vec();
        let c = compare(&robe, &apron, &s, &want, &not, false);
        assert_eq!(c["verdict"], "better", "{c}");
        let up = c["reason"]["up"].as_array().unwrap();
        let es = up.iter().find(|x| x["name"] == "es").unwrap_or_else(|| panic!("{c}"));
        assert_eq!((es["new"].as_f64(), es["old"].as_f64()), (Some(28.0), Some(21.0)));
        assert!(up.iter().any(|x| x["name"] == "res:cold"), "{c}");
        let meh: Vec<&str> = c["reason"]["meh"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert!(meh.contains(&"evasion") && meh.contains(&"dex"), "{meh:?}");
        assert!(c["reason"]["down"].as_array().unwrap().is_empty(), "nothing that counts is lost: {c}");
        assert!(!c["diffs"].to_string().contains("erhöhter Energieschild"), "the local % is in the 21 already");
        assert_eq!((c["newRarity"].as_str(), c["wornRarity"].as_str()), (Some("magic"), Some("unique")));
        // The other way round: the same answer.
        let back = compare(&apron, &robe, &s, &want, &not, false);
        assert_eq!(back["verdict"], "worse");
        assert!(back["reason"]["down"].as_array().unwrap().iter().any(|x| x["name"] == "es" && x["new"] == 21.0 && x["old"] == 28.0), "{back}");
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

    /// 2.1.54 (A4): rune lines apart – off by default they do not count in the comparison; on, they do. Empty
    /// sockets are shown as a plus. German and French texts too (the game writes „(rune)“ there as well).
    #[test]
    fn runes_apart_in_the_comparison() {
        let s = stats();
        let worn = parse("Item Class: Boots\nRarity: Rare\nA\nLaced Boots\n--------\nSockets: S S \n--------\nItem Level: 40\n--------\n+30% to Fire Resistance (rune)\n+12% to Cold Resistance (rune)\n--------\n+20 to maximum Life\n").unwrap();
        let new = parse("Item Class: Boots\nRarity: Rare\nB\nLaced Boots\n--------\nSockets: S S \n--------\nItem Level: 40\n--------\n+40 to maximum Life\n").unwrap();
        assert_eq!((sockets(&worn), sockets(&new)), (Some((2, 0)), Some((2, 2))));
        set_runes_count(false);
        let c = compare_with(&new, &worn, &s, &[], &[], false, &[]);
        assert_eq!(c["verdict"], "better", "without the runes: +40 life against +20: {c}");
        assert_eq!(c["runes"]["worn"].as_array().unwrap().len(), 2);
        assert_eq!((c["runes"]["counted"].as_bool(), c["runes"]["newSockets"]["free"].as_u64()), (Some(false), Some(2)));
        let card = card_json(&worn, &s, "de");
        assert_eq!((card["mods"][0]["rune"].as_bool(), card["mods"][2]["rune"].as_bool()), (Some(true), Some(false)));
        // Counted: the resistances of the runes weigh in.
        set_runes_count(true);
        let c2 = compare_with(&new, &worn, &s, &[], &[], false, &[]);
        assert!(c2["losses"].as_u64().unwrap() >= 2, "the runes' resistances now lost: {c2}");
        set_runes_count(false);
        // German and French labels.
        let de = parse("Gegenstandsklasse: Stiefel\nSeltenheit: Selten\nA\nGeschnürte Stiefel\n--------\nFassungen: S S S\n--------\nGegenstandsstufe: 40\n--------\n+30% zu Feuerwiderstand (rune)\n--------\n+20 zu maximalem Leben\n").unwrap();
        assert_eq!(sockets(&de), Some((3, 2)));
        let fr = parse("Classe d'objet: Bottes\nRareté: Rare\nA\nBottes\n--------\nChâsses: S\n--------\nNiveau de l'objet: 40\n--------\n+20 à la Vie maximale\n").unwrap();
        assert_eq!(sockets(&fr), Some((1, 1)));
        assert!(is_rune_line("+10% to Lightning Resistance (added rune)") && !is_rune_line("+10% to Lightning Resistance (implicit)"));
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

