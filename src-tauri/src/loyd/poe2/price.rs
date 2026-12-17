//! Preis-Check: with the item check (side button / Ctrl+C over an item, only
//! with PoE2 in front) a price from GGG's official trade site, asked
//! straight from the player's computer (never through loyd.gg):
//! "💰 ca. 3–5 Exalted · 12 Angebote", or for currency the trade site's
//! exchange ("1 Divine ≈ 165 Exalted").
//!
//! - 2.1.48 (Loyd): only on the player's own action – the button "💰 Was ist das wert?" in the
//!   item window, or the price key (Ctrl+D, `keys::Action::PriceCheck`). Ctrl+C alone is the item
//!   check, no price. One action, one price: a search and one fetch of its first ten offers (or one
//!   exchange request; with it, once in 30 minutes, the Divine rate). Nothing in the background, no
//!   live search, nothing asked again by itself, no buying or whispering. Results are kept 30
//!   minutes (the same item again: no new request, TEST-17).
//! - The trade site's limits are kept with room to spare: every rule it names in
//!   X-Rate-Limit-Rules (Ip, Account, Client) with its -State, at most half of each rule, 1.5 s
//!   between requests, a 429's Retry-After waited out – and a 429 again and again waits longer
//!   (60 s, 120 s, 240 s … up to 15 minutes). When a request would go over: "Preis in 20 s", no
//!   request, nothing piled up.
//! - The search, like the known price checkers: the item's explicit
//!   properties with some room (from 90 % of the value), the base type; a
//!   unique by its name. German and French items: the game's texts matched
//!   against the trade site's own texts in that language
//!   (src/data/poe2/trade-stats.json), searched on de./fr.pathofexile.com.
//! - User-Agent with the app's name, version and contact, as GGG's developer
//!   rules ask.
//!
//! loyd.gg isn't affiliated with or endorsed by Grinding Gear Games.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde_json::{Value, json};

use super::items::{Item, Rarity, norm};

/// Settings: the price check (on unless "false"), the league ("" = the
/// current one, found on the trade site).
pub const KEY: &str = "loyd.poe2.price";
pub const LEAGUE_KEY: &str = "loyd.poe2.league";
pub const CONTACT: &str = "loyd@lyaison.com";
const STATS: &str = include_str!("../../../../src/data/poe2/trade-stats.json");
const STATIC: &str = include_str!("../../../../src/data/poe2/trade-static.json");
const KEEP: Duration = Duration::from_secs(30 * 60);
/// The league list is asked again after this (launch day: a new league comes).
const LEAGUE_FRESH: Duration = Duration::from_secs(3 * 3600);

/// The league the price check uses now (set, or the current one asked from
/// GGG), for the race against Loyd; empty when not known yet.
pub fn league_now(dir: &Path, set: Option<String>) -> String {
    if let Some(l) = set.filter(|l| !l.trim().is_empty()) {
        return l.trim().to_string();
    }
    if let Some((_, l)) = checker().lock().league.clone() {
        return l;
    }
    std::fs::read_to_string(dir.join("poe2-leagues.json")).ok().and_then(|t| current_league(&serde_json::from_str(&t).unwrap_or_default())).unwrap_or_default()
}

/// The trade site does not know the league (it ended, a new one began):
/// asked anew at the next check.
pub fn forget_league(dir: &Path) {
    checker().lock().league = None;
    let _ = std::fs::remove_file(dir.join("poe2-leagues.json"));
}
const GAP: Duration = Duration::from_millis(1500);
/// 2.1.48: the longest pause after 429s one after another (seconds).
const BACKOFF_MAX: u64 = 900;

/// 2.1.48: how long to wait after a 429: what the site says, but at least 60 s, doubled for each
/// 429 in a row (`strikes`, 1 = the first), never more than 15 minutes unless the site says so.
pub fn backoff(strikes: u32, retry_after: Option<u64>) -> u64 {
    let grown = 60u64.saturating_mul(1u64 << strikes.saturating_sub(1).min(10)).min(BACKOFF_MAX);
    retry_after.unwrap_or(0).max(grown)
}

/// 2.1.48: all of the site's rules from its headers: X-Rate-Limit-Rules names them ("Ip",
/// "Ip,Account"), each has X-Rate-Limit-<Rule> and -<Rule>-State; joined in the same order.
pub fn rules_from(header: &dyn Fn(&str) -> Option<String>) -> (Option<String>, Option<String>) {
    let names = header("x-rate-limit-rules").unwrap_or_else(|| "Ip".into());
    let (mut rules, mut state) = (Vec::new(), Vec::new());
    for n in names.split(',').map(|n| n.trim().to_ascii_lowercase()).filter(|n| !n.is_empty()) {
        let Some(r) = header(&format!("x-rate-limit-{n}")) else { continue };
        // A state that does not match its rules counts as nothing used (never a wrong count).
        let s = header(&format!("x-rate-limit-{n}-state"))
            .filter(|s| s.split(',').count() == r.split(',').count())
            .unwrap_or_else(|| r.split(',').map(|x| format!("0:{}:0", x.split(':').nth(1).unwrap_or("1").trim())).collect::<Vec<_>>().join(","));
        rules.push(r);
        state.push(s);
    }
    if rules.is_empty() { (None, None) } else { (Some(rules.join(",")), Some(state.join(","))) }
}
const MAX_FILTERS: usize = 6;

pub fn user_agent(version: &str) -> String {
    format!("loyd-overlay/{version} (contact: {CONTACT})")
}

/// The trade site for a language.
pub fn host(lang: &str) -> &'static str {
    match lang {
        "de" => "https://de.pathofexile.com",
        "fr" => "https://fr.pathofexile.com",
        _ => "https://www.pathofexile.com",
    }
}

// ---------------------------------------------------------------- the texts

struct Index {
    /// (lang, kind, pattern) → stat number. Kind: e explicit, i implicit,
    /// r rune; upper case the local one (on weapons and armour).
    stats: HashMap<(String, char, String), String>,
    /// (lang, name) → exchange id.
    items: HashMap<(String, String), String>,
    /// (lang, id) → name.
    names: HashMap<(String, String), String>,
}

fn index() -> &'static Index {
    static I: std::sync::OnceLock<Index> = std::sync::OnceLock::new();
    I.get_or_init(|| {
        let mut stats = HashMap::new();
        let v: Value = serde_json::from_str(STATS).unwrap_or_default();
        for lang in ["en", "de", "fr"] {
            for row in v.get(lang).and_then(Value::as_array).into_iter().flatten() {
                let (Some(k), Some(n), Some(t)) = (row.get(0).and_then(Value::as_str), row.get(1).and_then(Value::as_str), row.get(2).and_then(Value::as_str)) else { continue };
                let Some(k) = k.chars().next() else { continue };
                stats.entry((lang.to_string(), k, norm(t))).or_insert_with(|| n.to_string());
            }
        }
        let mut items = HashMap::new();
        let mut names = HashMap::new();
        let v: Value = serde_json::from_str(STATIC).unwrap_or_default();
        for lang in ["en", "de", "fr"] {
            for (name, id) in v.get(lang).and_then(Value::as_object).into_iter().flatten() {
                if let Some(id) = id.as_str() {
                    items.insert((lang.to_string(), name.to_lowercase()), id.to_string());
                    names.entry((lang.to_string(), id.to_string())).or_insert_with(|| name.clone());
                }
            }
        }
        Index { stats, items, names }
    })
}

/// A currency's short name ("3–5 Exalted"), in `lang`.
pub fn currency_name(id: &str, lang: &str) -> String {
    let short = match (id, lang) {
        ("exalted", "de") => "Erhabene",
        ("exalted", "fr") => "Exaltés",
        ("exalted", _) => "Exalted",
        ("divine", "de") => "Göttliche",
        ("divine", "fr") => "Divins",
        ("divine", _) => "Divine",
        ("chaos", _) => "Chaos",
        ("vaal", _) => "Vaal",
        ("annul", "de") => "Annullierung",
        ("annul", _) => "Annul",
        ("regal", "de") => "Königliche",
        ("regal", "fr") => "Régales",
        ("regal", _) => "Regal",
        ("alch", "de") => "Alchemie",
        ("alch", "fr") => "Alchimie",
        ("alch", _) => "Alchemy",
        ("mirror", _) => "Mirror",
        _ => "",
    };
    if !short.is_empty() {
        return short.to_string();
    }
    index().names.get(&(lang.to_string(), id.to_string())).or_else(|| index().names.get(&("en".to_string(), id.to_string()))).cloned().unwrap_or_else(|| id.to_string())
}

// ---------------------------------------------------------------- the query

/// What to ask the trade site.
#[derive(Debug, Clone, PartialEq)]
pub enum Query {
    /// An item search (search, then fetch), on the site of `lang`.
    Search { lang: String, body: Value },
    /// The exchange: how much `have` for one `want`.
    Exchange { lang: String, want: String, have: String },
}

impl Query {
    fn cache_key(&self, league: &str) -> String {
        match self {
            Query::Search { lang, body } => format!("s|{league}|{lang}|{body}"),
            Query::Exchange { lang, want, have } => format!("x|{league}|{lang}|{want}|{have}"),
        }
    }
}

/// A property line's kind by its note: implicit, rune, enchant (not
/// searched), else explicit (also fractured, desecrated, crafted).
fn line_kind(line: &str) -> char {
    let l = line.to_lowercase();
    let tail = l.rfind(" (").map(|i| &l[i..]).unwrap_or("");
    if ["implicit", "implizit", "implicite"].iter().any(|x| tail.contains(x)) {
        'i'
    } else if ["rune", "augment"].iter().any(|x| tail.contains(x)) {
        'r'
    } else if ["enchant", "verzaubert"].iter().any(|x| tail.contains(x)) {
        'n'
    } else {
        'e'
    }
}

/// The numbers of a line; the value the trade site compares (two numbers:
/// their average, "Adds 3 to 7"). 2.1.49: a roll's range the game copies ("28(25-30)") is no value.
fn value_of(line: &str) -> Option<f64> {
    let line = super::items::strip_ranges(line);
    let mut nums = Vec::new();
    let mut cur = String::new();
    for c in line.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() || (c == '.' && !cur.is_empty()) {
            cur.push(c);
        } else if !cur.is_empty() {
            if let Ok(n) = cur.trim_end_matches('.').parse::<f64>() {
                nums.push(n);
            }
            cur.clear();
        }
    }
    match nums.as_slice() {
        [] => None,
        [a] => Some(*a),
        [a, b, ..] => Some((a + b) / 2.0),
    }
}

/// From 90 % of the value (whole numbers from 5 up, else one decimal).
fn min_of(v: f64) -> f64 {
    if v >= 5.0 { (v * 0.9).floor() } else { (v * 9.0).floor() / 10.0 }
}

/// 2.1.49: up to 110 % of the value (Loyd: "±10 % Spielraum").
fn max_of(v: f64) -> f64 {
    if v >= 5.0 { (v * 1.1).ceil() } else { (v * 11.0).ceil() / 10.0 }
}

/// 2.1.49: the roll's range the game copies after the first value ("+28(25-30) to maximum Life").
pub fn range_of(line: &str) -> Option<(f64, f64)> {
    let i = line.find('(')?;
    if !line[..i].chars().last().is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    let inner = &line[i + 1..i + line[i..].find(')')?];
    let (a, b) = inner.split_once('-')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

/// 2.1.49: one line of the search, as the item window shows it – on or off, from a minimum (and up
/// to a maximum), changed by the player with − / + before asking.
#[derive(Debug, Clone, PartialEq)]
pub struct Filter {
    /// The trade site's id ("explicit.stat_…", "pseudo.pseudo_total_life") or "ilvl" / "quality".
    pub id: String,
    pub text: String,
    pub value: f64,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// 2.1.50 (Loyd, NACHTEST): the upper limit is off at first ("– ∞"); one click switches this one on.
    pub cap: f64,
    pub on: bool,
    pub weight: u8,
}

impl Filter {
    /// How much one − / + changes the minimum.
    pub fn step(&self) -> f64 {
        if self.value < 5.0 { 0.1 } else { (self.value * 0.05).round().max(1.0) }
    }

    pub fn json(&self) -> Value {
        json!({ "id": self.id, "text": self.text, "value": self.value, "min": self.min, "max": self.max, "on": self.on, "pct": self.text.contains('%') })
    }

    /// A press in the item window: "on" (on/off), "down" / "up" (the minimum − / +), "max" (the upper
    /// limit on/off). 2.1.50 (NACHTEST, + did nothing): the window sent "min+", and a "+" in a query is
    /// a space – "up" / "down" need no escaping; the old names (and "min ") still work.
    pub fn change(&mut self, op: &str) {
        let r = |x: f64| (x * 10.0).round() / 10.0;
        match op {
            "on" => self.on = !self.on,
            "down" | "min-" => self.min = Some(r((self.min.unwrap_or(self.value) - self.step()).max(0.0))),
            "up" | "min+" | "min " => self.min = Some(r(self.min.unwrap_or(self.value) + self.step()).min(self.max.unwrap_or(f64::MAX))),
            "max" => self.max = if self.max.is_some() { None } else { Some(self.cap.max(self.min.unwrap_or(0.0))) },
            _ => {}
        }
    }
}

/// 2.1.49: stats summed as the trade site's pseudo totals (any of their lines on the item: one
/// search line for the sum, like the known price checkers).
const LIFE: &str = "3299347043";
const ELE: [(&str, f64); 4] = [("3372524247", 1.0), ("4220027924", 1.0), ("1671376347", 1.0), ("2901986750", 3.0)];
const CHAOS: &str = "2923486259";

fn words(lang: &str, key: &str) -> &'static str {
    match (key, lang) {
        ("life", "de") => "Leben gesamt",
        ("life", "fr") => "Vie maximale totale",
        ("life", _) => "Total maximum Life",
        ("ele", "de") => "Elementar-Widerstände gesamt",
        ("ele", "fr") => "Résistance élémentaire totale",
        ("ele", _) => "Total Elemental Resistance",
        ("chaos", "de") => "Chaos-Widerstand gesamt",
        ("chaos", "fr") => "Résistance au chaos totale",
        ("chaos", _) => "Total Chaos Resistance",
        ("ilvl", "de") => "Gegenstandsstufe",
        ("ilvl", "fr") => "Niveau de l’objet",
        ("ilvl", _) => "Item Level",
        ("quality", "de") => "Qualität",
        ("quality", "fr") => "Qualité",
        (_, _) => "Quality",
    }
}

/// A "Label: 20" line of the item's text (item level, quality), any of the game's languages.
fn text_number(item: &Item, labels: &[&str]) -> Option<f64> {
    item.text.lines().find_map(|l| {
        let l = l.trim();
        let rest = labels.iter().find_map(|p| l.strip_prefix(p))?;
        let digits: String = rest.trim_start_matches([' ', ':', '+', ' ']).chars().take_while(|c| c.is_ascii_digit()).collect();
        digits.parse().ok()
    })
}

/// 2.1.49: the search's lines for an identified rare: its explicit properties (±10 %, within the
/// roll's range when the game copied it), life and resistances as totals, item level and quality
/// (off at first). The weightiest `MAX_FILTERS` are on.
pub fn filters_for(item: &Item, weight: &dyn Fn(&str) -> u8) -> Vec<Filter> {
    let lang = item.lang.as_str();
    let local = !global_class(&item.class);
    let mut out: Vec<Filter> = Vec::new();
    let (mut life, mut ele, mut chaos) = ((0.0, 0u8, false), (0.0, 0u8, false), (0.0, 0u8, false));
    for line in &item.mods {
        let kind = line_kind(line);
        if kind == 'n' {
            continue;
        }
        let n = norm(line);
        let key = |k: char| index().stats.get(&(lang.to_string(), k, n.clone())).cloned();
        let up = kind.to_ascii_uppercase();
        let Some(stat) = (if local { key(up).or_else(|| key(kind)) } else { key(kind).or_else(|| key(up)) }) else { continue };
        let Some(v) = value_of(line) else { continue };
        let w = weight(line);
        // Totals: every source counts (implicit, rune), as on the trade site.
        if stat == LIFE {
            life = (life.0 + v, life.1.max(w), true);
            continue;
        }
        if let Some((_, times)) = ELE.iter().find(|(s, _)| *s == stat) {
            ele = (ele.0 + v * times, ele.1.max(w), true);
            continue;
        }
        if stat == CHAOS {
            chaos = (chaos.0 + v, chaos.1.max(w), true);
            continue;
        }
        if kind != 'e' {
            continue;
        }
        let id = format!("explicit.stat_{stat}");
        if out.iter().any(|f| f.id == id) {
            continue;
        }
        let (mut min, mut max) = (min_of(v), max_of(v));
        if let Some((lo, hi)) = range_of(line) {
            min = min.max(lo.min(v));
            max = max.min(hi.max(v));
        }
        out.push(Filter { id, text: super::items::strip_ranges(line).trim().to_string(), value: v, min: Some(min), max: None, cap: max, on: false, weight: w });
    }
    for (sum, key, id, pct) in [(life, "life", "pseudo.pseudo_total_life", ""), (ele, "ele", "pseudo.pseudo_total_elemental_resistance", "%"), (chaos, "chaos", "pseudo.pseudo_total_chaos_resistance", "%")] {
        if sum.2 {
            let v = sum.0;
            out.push(Filter { id: id.into(), text: format!("{}: +{}{pct}", words(lang, key), v), value: v, min: Some(min_of(v)), max: None, cap: max_of(v), on: false, weight: sum.1.saturating_add(1) });
        }
    }
    out.sort_by(|a, b| b.weight.cmp(&a.weight));
    for f in out.iter_mut().take(MAX_FILTERS) {
        f.on = true;
    }
    if let Some(l) = item.level.map(f64::from).or_else(|| text_number(item, &["Item Level", "Gegenstandsstufe", "Niveau de l'objet", "Niveau de l’objet"])) {
        out.push(Filter { id: "ilvl".into(), text: format!("{}: {l}", words(lang, "ilvl")), value: l, min: Some(l), max: None, cap: l, on: false, weight: 0 });
    }
    if let Some(q) = text_number(item, &["Quality", "Qualität", "Qualité"]).filter(|q| *q > 0.0) {
        out.push(Filter { id: "quality".into(), text: format!("{}: +{q}%", words(lang, "quality")), value: q, min: Some(q), max: None, cap: q, on: false, weight: 0 });
    }
    out
}

/// 2.1.49: the search from the lines as set (an identified rare); other items as `query_for`.
pub fn query_with(item: &Item, filters: &[Filter]) -> Result<Query, &'static str> {
    match item.rarity {
        Rarity::Rare if !item.unidentified => search_with(item, filters),
        _ => query_for(item, &|_| 1),
    }
}

fn search_with(item: &Item, filters: &[Filter]) -> Result<Query, &'static str> {
    let base = item.base.clone().ok_or("unknown")?;
    let value = |f: &Filter| {
        let mut v = json!({});
        if let Some(m) = f.min {
            v["min"] = json!(m);
        }
        if let Some(m) = f.max {
            v["max"] = json!(m);
        }
        v
    };
    let stats: Vec<Value> = filters.iter().filter(|f| f.on && f.id.contains('.')).map(|f| json!({ "id": f.id, "value": value(f) })).collect();
    let mut q = json!({ "status": { "option": "online" }, "type": base });
    if !stats.is_empty() {
        q["stats"] = json!([{ "type": "and", "filters": stats }]);
    }
    let misc: serde_json::Map<String, Value> = filters.iter().filter(|f| f.on && !f.id.contains('.')).map(|f| (f.id.clone(), value(f))).collect();
    if !misc.is_empty() {
        q["filters"] = json!({ "misc_filters": { "filters": misc } });
    }
    Ok(Query::Search { lang: super::items::names_lang(item), body: json!({ "query": q, "sort": { "price": "asc" } }) })
}

/// Jewellery and the like: their properties are the global ones.
fn global_class(class: &str) -> bool {
    let c = class.to_lowercase();
    ["ring", "amulet", "belt", "jewel", "charm", "flask", "gürtel", "juwel", "talisman", "fläschchen", "anneau", "bague", "ceinture", "joyau", "charme", "flacon", "relic", "relikt", "relique"]
        .iter()
        .any(|w| c.contains(w))
}

/// The query for an item, or why there is none ("magic", "gem", "unknown").
/// `weight`: how much a property line counts (items.rs), the weightier
/// ones are searched first.
pub fn query_for(item: &Item, weight: &dyn Fn(&str) -> u8) -> Result<Query, &'static str> {
    // 2.1.54: names and bases are searched on the site of the language they are written in (PoE2 1.0 can
    // show English item names in a German or French game); properties stay in the labels' language.
    let lang = super::items::names_lang(item);
    let online = json!({ "option": "online" });
    match item.rarity {
        Rarity::Currency => {
            let id = exchange_id(&lang, &item.name).ok_or("unknown")?;
            Ok(if id == "exalted" {
                Query::Exchange { lang, want: "divine".into(), have: "exalted".into() }
            } else {
                Query::Exchange { lang, want: id, have: "exalted".into() }
            })
        }
        Rarity::Unique => {
            let mut q = json!({ "status": online, "name": item.name });
            if let Some(b) = &item.base {
                q["type"] = json!(b);
            }
            Ok(Query::Search { lang, body: json!({ "query": q, "sort": { "price": "asc" } }) })
        }
        Rarity::Rare if !item.unidentified => search_with(item, &filters_for(item, weight)),
        Rarity::Rare => Err("unidentified"),
        Rarity::Gem => Err("gem"),
        // 2.1.48: fragments, keys, splinters and the like (normal items the trade site's exchange
        // knows by their name): the exchange's rate.
        Rarity::Normal | Rarity::Other if exchange_id(&lang, &item.name).is_some() => {
            Ok(Query::Exchange { want: exchange_id(&lang, &item.name).unwrap_or_default(), lang, have: "exalted".into() })
        }
        Rarity::Magic | Rarity::Normal => Err("magic"),
        Rarity::Other => Err("unknown"),
    }
}

/// The exchange's id for an item's name (never a heading of the list, "sep").
fn exchange_id(lang: &str, name: &str) -> Option<String> {
    let find = |l: &str| index().items.get(&(l.to_string(), name.to_lowercase())).filter(|id| *id != "sep").cloned();
    find(lang).or_else(|| ["en", "de", "fr"].iter().filter(|l| **l != lang).find_map(|l| find(l)))
}

/// 2.1.48b (Loyd's test: rares with six properties – "Gerade bietet niemand so eins an", the trade
/// site itself "Keine Ergebnisse"): the looser search asked in the same press when the first found
/// nothing – the 2–3 weightiest properties (by the item's kind), from 80 %, the same base.
#[derive(Debug, Clone, PartialEq)]
pub struct Relaxed {
    pub body: Value,
    /// What it still asks for: the properties' keys ("life", "moveSpeed"), else their lines.
    pub names: Vec<String>,
}

/// From 80 % of the value (the looser search).
fn loose_min(v: f64) -> f64 {
    if v >= 5.0 { (v * 0.8).floor() } else { (v * 8.0).floor() / 10.0 }
}

/// 2.1.48b: the looser search for an identified rare. `key`: what a line is about ("life",
/// "moveSpeed", "skillLevels" …, items.rs) – boots weigh movement speed more, wands, staves and
/// sceptres their skill levels.
pub fn relaxed_for(item: &Item, weight: &dyn Fn(&str) -> u8, key: &dyn Fn(&str) -> Option<String>) -> Option<Relaxed> {
    if item.rarity != Rarity::Rare || item.unidentified {
        return None;
    }
    let base = item.base.clone()?;
    let lang = item.lang.clone();
    let local = !global_class(&item.class);
    let class = item.class.to_lowercase();
    let boots = ["boots", "stiefel", "bottes"].iter().any(|w| class.contains(w));
    let caster = ["wand", "stab", "stäbe", "staff", "staves", "sceptre", "zepter", "baguette", "bâton", "sceptre"].iter().any(|w| class.contains(w));
    let mut found: Vec<(u8, String, f64, String)> = Vec::new();
    for line in &item.mods {
        if line_kind(line) != 'e' {
            continue;
        }
        let n = norm(line);
        let k = |c: char| index().stats.get(&(lang.clone(), c, n.clone())).cloned();
        let Some(stat) = (if local { k('E').or_else(|| k('e')) } else { k('e').or_else(|| k('E')) }) else { continue };
        let Some(v) = value_of(line) else { continue };
        if found.iter().any(|(_, s, _, _)| *s == stat) {
            continue;
        }
        let what = key(line);
        let boost = match what.as_deref() {
            Some("moveSpeed") if boots => 3,
            Some("skillLevels") if caster => 2,
            _ => 0,
        };
        let name = what.unwrap_or_else(|| super::items::strip_ranges(line).trim().to_string());
        found.push((weight(line).saturating_add(boost), stat, loose_min(v), name));
    }
    // The weightiest three (those that count at all; else the first two).
    found.sort_by(|a, b| b.0.cmp(&a.0));
    let counted = found.iter().filter(|f| f.0 > 0).count();
    found.truncate(if counted >= 2 { counted.min(3) } else { 2 });
    if found.is_empty() {
        return None;
    }
    let filters: Vec<Value> = found.iter().map(|(_, s, min, _)| json!({ "id": format!("explicit.stat_{s}"), "value": { "min": min } })).collect();
    let q = json!({ "status": { "option": "online" }, "type": base, "stats": [{ "type": "and", "filters": filters }] });
    let mut names: Vec<String> = Vec::new();
    for (_, _, _, n) in found {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    Some(Relaxed { body: json!({ "query": q, "sort": { "price": "asc" } }), names })
}

// --------------------------------------------------------------- the limits

/// One limit policy of the trade site (search, fetch, exchange, data).
#[derive(Debug, Clone, Default)]
pub struct Policy {
    /// (max hits, period s) per rule, as the site last said.
    pub rules: Vec<(u32, u64)>,
    /// The site's count per rule when it last answered, and when.
    pub state: Vec<u32>,
    pub state_at: Option<Instant>,
    /// Our own requests.
    pub ours: Vec<Instant>,
    pub blocked_until: Option<Instant>,
}

impl Policy {
    fn with(rules: &[(u32, u64)]) -> Self {
        Policy { rules: rules.to_vec(), ..Default::default() }
    }

    /// How long until one more request keeps within half of every rule (and
    /// the site's own count, and a block); None: now.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        let mut wait = Duration::ZERO;
        if let Some(b) = self.blocked_until.filter(|b| *b > now) {
            wait = wait.max(b - now);
        }
        for (i, &(max, period)) in self.rules.iter().enumerate() {
            let p = Duration::from_secs(period);
            let mut within: Vec<Instant> = self.ours.iter().copied().filter(|t| now.duration_since(*t) < p).collect();
            within.sort();
            let allowed = (max / 2).max(1) as usize;
            if within.len() >= allowed {
                let oldest = within[within.len() - allowed];
                wait = wait.max(p.saturating_sub(now.duration_since(oldest)));
            }
            if let (Some(&hits), Some(at)) = (self.state.get(i), self.state_at) {
                if hits + 1 >= max && now.duration_since(at) < p {
                    wait = wait.max(p - now.duration_since(at));
                }
            }
        }
        (wait > Duration::ZERO).then_some(wait)
    }

    /// The site's answer: its rules, its count, a block (429 Retry-After).
    pub fn note(&mut self, rules: Option<&str>, state: Option<&str>, retry_after: Option<u64>, now: Instant) {
        let parse = |s: &str| -> Vec<(u32, u64, u64)> {
            s.split(',')
                .filter_map(|r| {
                    let mut p = r.split(':').map(|x| x.trim().parse::<u64>().ok());
                    Some((p.next()?? as u32, p.next()??, p.next().flatten().unwrap_or(0)))
                })
                .collect()
        };
        if let Some(r) = rules.map(parse).filter(|r| !r.is_empty()) {
            self.rules = r.iter().map(|(m, p, _)| (*m, *p)).collect();
        }
        if let Some(s) = state.map(parse).filter(|s| !s.is_empty()) {
            self.state = s.iter().map(|(h, _, _)| *h).collect();
            self.state_at = Some(now);
            if let Some(blocked) = s.iter().map(|(_, _, b)| *b).max().filter(|b| *b > 0) {
                self.blocked_until = Some(now + Duration::from_secs(blocked));
            }
        }
        if let Some(r) = retry_after {
            self.blocked_until = Some(now + Duration::from_secs(r.max(1)));
        }
        self.ours.retain(|t| now.duration_since(*t) < Duration::from_secs(6 * 3600));
    }
}

/// The trade site's limits and the answers kept.
pub struct Checker {
    pub policies: HashMap<&'static str, Policy>,
    last: Option<Instant>,
    kept: HashMap<String, (Instant, Value)>,
    league: Option<(Instant, String)>,
    /// 2.1.48: 429s in a row (the pause grows), back to 0 with the next answer that is not one.
    pub strikes: u32,
    /// 2.1.48: Exalted for one Divine, and when (kept 30 minutes) – for "≈ 0,4 Divine".
    pub divine: Option<(Instant, f64)>,
}

impl Default for Checker {
    fn default() -> Self {
        let mut policies = HashMap::new();
        policies.insert("search", Policy::with(&[(5, 10), (15, 60), (30, 300)]));
        policies.insert("fetch", Policy::with(&[(12, 4), (16, 12), (50, 300)]));
        policies.insert("exchange", Policy::with(&[(5, 15), (10, 90), (30, 300)]));
        policies.insert("data", Policy::with(&[(3, 60)]));
        Checker { policies, last: None, kept: HashMap::new(), league: None, strikes: 0, divine: None }
    }
}

impl Checker {
    /// Seconds to wait before `kinds` may go out (rounded up), None: now.
    pub fn wait(&self, kinds: &[&str], now: Instant) -> Option<u64> {
        let mut w = self.last.map(|l| GAP.saturating_sub(now.duration_since(l))).unwrap_or_default();
        for k in kinds {
            if let Some(x) = self.policies.get(k).and_then(|p| p.wait(now)) {
                w = w.max(x);
            }
        }
        // The gap between requests is waited for here, not told.
        (w > GAP).then(|| w.as_secs() + 1)
    }

    fn sent(&mut self, kind: &str, now: Instant) {
        self.last = Some(now);
        if let Some(p) = self.policies.get_mut(kind) {
            p.ours.push(now);
        }
    }

    /// 2.1.48: the Divine rate, if known within the last 30 minutes.
    pub fn divine_rate(&self, now: Instant) -> Option<f64> {
        self.divine.filter(|(at, _)| now.duration_since(*at) < KEEP).map(|(_, r)| r)
    }

    /// 2.1.48: a 429 (the pause grows: `backoff`) or another answer (back to the start); the
    /// seconds to wait after a 429.
    pub fn answered(&mut self, kind: &str, status: u16, retry_after: Option<u64>, now: Instant) -> Option<u64> {
        if status != 429 {
            self.strikes = 0;
            return None;
        }
        self.strikes += 1;
        let secs = backoff(self.strikes, retry_after);
        if let Some(p) = self.policies.get_mut(kind) {
            p.blocked_until = Some(now + Duration::from_secs(secs));
        }
        Some(secs)
    }

    pub fn kept(&self, key: &str, now: Instant) -> Option<Value> {
        self.kept.get(key).filter(|(at, _)| now.duration_since(*at) < KEEP).map(|(_, v)| v.clone())
    }
}

static CHECKER: std::sync::OnceLock<Mutex<Checker>> = std::sync::OnceLock::new();

pub fn checker() -> &'static Mutex<Checker> {
    CHECKER.get_or_init(|| Mutex::new(Checker::default()))
}

/// The current league from the trade site's list: the first that is not
/// Standard, Hardcore, HC, SSF or Ruthless.
/// 2.1.39 (Loyd's stream, "Schürze von Emiran": "Preis gerade nicht abrufbar"): between two
/// leagues (before 1.0) the list holds only Standard and Hardcore – then Standard (the
/// trade site answered every price with an error before, as "no league").
/// 2.1.40: Hardcore, SSF, Ruthless or Standard (alone or mixed, any order): not the launch league.
pub fn special_league(id: &str) -> bool {
    let low = id.to_lowercase();
    let words: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    low.trim() == "standard"
        || words.iter().any(|w| matches!(*w, "hardcore" | "hc" | "ssf" | "ruthless"))
        || low.contains("solo self-found")
        || low.contains("solo self found")
        || words.first() == Some(&"standard")
}

pub fn current_league(list: &Value) -> Option<String> {
    let ids: Vec<&str> = list
        .get("result")?
        .as_array()?
        .iter()
        .filter(|l| l.get("realm").and_then(Value::as_str).is_none_or(|r| r == "poe2"))
        .filter_map(|l| l.get("id").and_then(Value::as_str))
        .collect();
    // 2.1.40 (1.0 launch): the normal launch league – never a special one (Hardcore, HC, SSF, Solo
    // Self-Found, Ruthless, Standard, and any mix of them, also "Hardcore Conquerors of Wraeclast").
    ids.iter()
        .find(|id| !special_league(id))
        .or_else(|| ids.iter().find(|id| id.eq_ignore_ascii_case("standard")))
        .map(|s| s.to_string())
}

/// The price from the first offers: lowest and the fifth (or last) as a
/// range ("3–5 Exalted"), each in the currency it was asked in, and what it
/// mostly goes for ("meist ~2 Erhabene"): the middle of the cheaper half.
pub fn summarize_fetch(fetch: &Value) -> Option<(Value, Value, Value)> {
    let (main, mut prices) = main_prices(fetch)?;
    // 2.1.49: bait prices (far below the rest) left out.
    if let Some(floor) = bait_floor(&prices) {
        prices.retain(|p| *p >= floor);
    }
    let (lo, hi) = (*prices.first()?, *prices.last()?);
    // 2.1.48 (Loyd): the span of the cheapest offers asked, and their median.
    let n = prices.len();
    let median = if n % 2 == 1 { prices[n / 2] } else { (prices[n / 2 - 1] + prices[n / 2]) / 2.0 };
    Some((json!({ "amount": lo, "currency": main }), json!({ "amount": hi, "currency": main }), json!({ "amount": median, "currency": main })))
}

/// 2.1.49: a bait price ("Lockpreis") is one far below what the others ask – under a fifth of
/// their median. Only the cheapest can be one, and at least three offers stay; the floor, or none.
pub fn bait_floor(sorted: &[f64]) -> Option<f64> {
    let n = sorted.len();
    if n < 4 {
        return None;
    }
    let median = if n % 2 == 1 { sorted[n / 2] } else { (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0 };
    let floor = median / 5.0;
    let baits = sorted.iter().take_while(|p| **p < floor).count();
    (baits > 0 && n - baits >= 3).then_some(floor)
}

/// 2.1.49: how many bait prices were left out, and the floor (in the main currency).
pub fn baits(fetch: &Value) -> (usize, Option<(String, f64)>) {
    let Some((main, prices)) = main_prices(fetch) else { return (0, None) };
    match bait_floor(&prices) {
        Some(f) => (prices.iter().filter(|p| **p < f).count(), Some((main, f))),
        None => (0, None),
    }
}

/// The currency most of the first offers ask for, and their prices in it, cheapest first.
fn main_prices(fetch: &Value) -> Option<(String, Vec<f64>)> {
    let prices: Vec<(f64, String)> = fetch
        .get("result")?
        .as_array()?
        .iter()
        .filter_map(|r| {
            let p = r.get("listing")?.get("price")?;
            Some((p.get("amount")?.as_f64()?, p.get("currency")?.as_str()?.to_string()))
        })
        .collect();
    // One currency only (TEST-18: "1 Erhabene – 2 Chaos" confused): the
    // offers' own prices give no safe rate, so the currency most of the
    // first offers ask for (a tie: the cheapest offer's), only those.
    let mut count: Vec<(String, usize)> = Vec::new();
    for (_, c) in &prices {
        match count.iter_mut().find(|(x, _)| x == c) {
            Some(e) => e.1 += 1,
            None => count.push((c.clone(), 1)),
        }
    }
    let top = count.iter().map(|(_, n)| *n).max()?;
    let main = count.iter().find(|(_, n)| *n == top)?.0.clone();
    let mut prices: Vec<f64> = prices.into_iter().filter(|(_, c)| *c == main).map(|(p, _)| p).collect();
    prices.sort_by(|a, b| a.total_cmp(b));
    (!prices.is_empty()).then_some((main, prices))
}

/// 2.1.48: the cheapest offers as the trade site lists them (at most `max`): price, currency and
/// since when listed (ISO time, the page says "vor 3 Std.") – no seller names.
/// 2.1.49: bait prices (`cut`: the main currency and its floor; with the Divine rate also a Divine
/// or Exalted offer far below) are not listed.
pub fn offers_of(fetch: &Value, max: usize, cut: Option<&(String, f64)>, rate: Option<f64>) -> Vec<Value> {
    let in_main = |amount: f64, cur: &str, main: &str| -> Option<f64> {
        if cur == main {
            return Some(amount);
        }
        let r = rate?;
        match (cur, main) {
            ("divine", "exalted") => Some(amount * r),
            ("exalted", "divine") => Some(amount / r),
            _ => None,
        }
    };
    let bait = |o: &Value| cut.is_some_and(|(main, floor)| in_main(o["amount"].as_f64().unwrap_or(0.0), o["currency"].as_str().unwrap_or(""), main).is_some_and(|v| v < *floor));
    fetch
        .get("result")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let l = r.get("listing")?;
            let p = l.get("price")?;
            Some(json!({ "amount": p.get("amount")?.as_f64()?, "currency": p.get("currency")?.as_str()?, "at": l.get("indexed").and_then(Value::as_str) }))
        })
        .filter(|o| !bait(o))
        .take(max)
        .collect()
}

/// 2.1.48: the other of Divine and Exalted ("≈ 0,4 Divine", "≈ 330 Erhabene"), from the rate
/// (Exalted for one Divine); none for other currencies or without a rate.
pub fn other_unit(v: &Value, rate: Option<f64>) -> Option<Value> {
    let rate = rate.filter(|r| *r > 0.0)?;
    let amount = v["amount"].as_f64()?;
    match v["currency"].as_str()? {
        "exalted" => Some(json!({ "amount": (amount / rate * 100.0).round() / 100.0, "currency": "divine" })),
        "divine" => Some(json!({ "amount": (amount * rate).round(), "currency": "exalted" })),
        _ => None,
    }
}

/// Worth selling to players: mostly at least one Exalted (or a better
/// currency), and more than two offers (one odd offer is no market).
pub fn worth(typical: &Value, total: u64) -> bool {
    let amount = typical["amount"].as_f64().unwrap_or(0.0);
    let ok = match typical["currency"].as_str().unwrap_or("") {
        "divine" | "mirror" | "annul" => amount > 0.0,
        "exalted" | "chaos" => amount >= 1.0,
        _ => false,
    };
    ok && total >= 3
}

/// How valuable, roughly, to pick the best find of a session (not shown):
/// the currency's rank, then the amount.
pub fn rank(typical: &Value) -> f64 {
    let amount = typical["amount"].as_f64().unwrap_or(0.0);
    let tier = match typical["currency"].as_str().unwrap_or("") {
        "mirror" => 6.0,
        "divine" => 5.0,
        "annul" => 4.0,
        "chaos" => 3.0,
        "exalted" => 2.0,
        "regal" | "alch" | "vaal" => 1.0,
        _ => 0.0,
    };
    tier * 10_000.0 + amount.min(9_999.0)
}

/// The exchange's rate: the median of the first offers, how much `have`
/// for one `want`.
/// 2.1.39 (TEST-37: "Ungeschnittene Unterstützungsgemme (Stufe 1) ≈ 3 Erhabene" – the offers
/// were 1, 1, 1, 1, 2, 5, 5, 5, 10, 10 …, the middle of ten is far above what it goes for): the
/// typical rate is the middle of the cheapest offers (a third of them, 3 to 5), the dear ones
/// left out; with the number of offers (fewer than 3: unsure).
pub fn summarize_exchange(ex: &Value) -> Option<(f64, usize)> {
    let mut rates: Vec<f64> = ex
        .get("result")?
        .as_object()?
        .values()
        .filter_map(|r| {
            let o = r.get("listing")?.get("offers")?.as_array()?.first()?;
            let pay = o.get("exchange")?.get("amount")?.as_f64()?;
            let get = o.get("item")?.get("amount")?.as_f64()?;
            (get > 0.0).then(|| pay / get)
        })
        .collect();
    rates.sort_by(|a, b| a.total_cmp(b));
    let n = rates.len();
    let k = n.div_ceil(3).clamp(3, 5).min(n);
    let cheap = &rates[..k];
    cheap.get(k / 2).copied().map(|r| (r, n))
}

/// 2.1.39: fewer offers than this – the price is said to be unsure, no plain number.
pub const FEW_OFFERS: u64 = 3;

/// 2.1.39: how long the league list is kept: 3 hours, but only 30 minutes while there is no
/// league of the season (Standard) – on launch day the new league is taken within half an hour.
pub fn league_fresh(league: &str) -> Duration {
    if league.eq_ignore_ascii_case("standard") { Duration::from_secs(30 * 60) } else { LEAGUE_FRESH }
}

/// Only GGG's own trade pages are opened.
pub fn trade_url_ok(url: &str) -> bool {
    ["https://www.pathofexile.com/trade2/", "https://de.pathofexile.com/trade2/", "https://fr.pathofexile.com/trade2/"].iter().any(|p| url.starts_with(p))
}

/// The currencies' names in the answer, in the app's language.
pub fn with_names(mut v: Value, lang: &str) -> Value {
    for k in ["lo", "hi", "typical", "other"] {
        if let Some(c) = v[k]["currency"].as_str().map(str::to_string) {
            v[k]["name"] = json!(currency_name(&c, lang));
        }
    }
    if let Some(list) = v.get_mut("offers").and_then(Value::as_array_mut) {
        for o in list {
            if let Some(c) = o["currency"].as_str().map(str::to_string) {
                o["name"] = json!(currency_name(&c, lang));
            }
        }
    }
    for k in ["want", "have"] {
        if let Some(c) = v[k].as_str().map(str::to_string) {
            v[format!("{k}Name")] = json!(currency_name(&c, lang));
        }
    }
    v
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

// ------------------------------------------------------------ the requests

#[cfg(feature = "loyd-net")]
struct Answer {
    status: u16,
    body: String,
}

#[cfg(feature = "loyd-net")]
fn request(kind: &'static str, url: &str, body: Option<&Value>, ua: &str) -> Result<Answer, String> {
    let now = Instant::now();
    if let Some(w) = checker().lock().wait(&[kind], now) {
        return Err(format!("wait:{w}"));
    }
    // The short gap between two requests.
    let gap = checker().lock().last.map(|l| GAP.saturating_sub(l.elapsed())).unwrap_or_default();
    std::thread::sleep(gap);
    checker().lock().sent(kind, Instant::now());
    tauri::async_runtime::block_on(async {
        let client = reqwest::Client::builder().timeout(Duration::from_secs(10)).user_agent(ua).build().map_err(|e| e.to_string())?;
        let req = match body {
            Some(b) => client.post(url).header("Content-Type", "application/json").body(b.to_string()),
            None => client.get(url),
        };
        let resp = req.send().await.map_err(|e| e.to_string())?;
        let h = |n: &str| resp.headers().get(n).and_then(|v| v.to_str().ok()).map(str::to_string);
        let (rules, state) = rules_from(&h);
        let retry = h("retry-after").and_then(|r| r.parse::<u64>().ok());
        let status = resp.status().as_u16();
        {
            let mut c = checker().lock();
            if let Some(p) = c.policies.get_mut(kind) {
                p.note(rules.as_deref(), state.as_deref(), if status == 429 { None } else { retry }, Instant::now());
            }
            // 2.1.48: a 429 – waited out, longer each time in a row.
            if let Some(secs) = c.answered(kind, status, retry, Instant::now()) {
                crate::loyd::diag::line(&format!("poe2 price: 429, waiting {secs} s"));
                return Err(format!("wait:{secs}"));
            }
        }
        let body = resp.text().await.map_err(|e| e.to_string())?;
        Ok(Answer { status, body })
    })
}

/// The league to ask in: as set, else the current one (asked once a day).
#[cfg(feature = "loyd-net")]
pub fn league(dir: &Path, set: Option<String>, ua: &str) -> Result<String, String> {
    if let Some(l) = set.filter(|l| !l.trim().is_empty()) {
        return Ok(l.trim().to_string());
    }
    if let Some((at, l)) = checker().lock().league.clone() {
        if at.elapsed() < league_fresh(&l) {
            return Ok(l);
        }
    }
    let file = dir.join("poe2-leagues.json");
    let kept = std::fs::read_to_string(&file).ok().and_then(|t| current_league(&serde_json::from_str(&t).unwrap_or_default())).unwrap_or_default();
    let fresh = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|e| e < league_fresh(&kept));
    let text = match std::fs::read_to_string(&file).ok().filter(|_| fresh) {
        Some(t) => t,
        None => {
            let a = request("data", "https://www.pathofexile.com/api/trade2/data/leagues", None, ua)?;
            let _ = crate::atomic_file::write(&file, a.body.as_bytes());
            a.body
        }
    };
    let l = current_league(&serde_json::from_str(&text).unwrap_or_default()).ok_or("no league")?;
    checker().lock().league = Some((Instant::now(), l.clone()));
    Ok(l)
}

/// Ask the trade site (or the answer kept): the JSON the item window shows.
#[cfg(feature = "loyd-net")]
pub fn check(q: &Query, relaxed: Option<&Relaxed>, league: &str, ua: &str) -> Value {
    let key = q.cache_key(league);
    if let Some(v) = checker().lock().kept(&key, Instant::now()) {
        return v;
    }
    let kinds: &[&str] = match q {
        Query::Search { .. } => &["search", "fetch"],
        Query::Exchange { .. } => &["exchange"],
    };
    if let Some(w) = checker().lock().wait(kinds, Instant::now()) {
        return json!({ "state": "wait", "secs": w });
    }
    let out = match run(q, relaxed, league, ua) {
        Ok(v) => v,
        Err(e) if e.starts_with("wait:") => return json!({ "state": "wait", "secs": e[5..].parse::<u64>().unwrap_or(30) }),
        Err(e) => {
            crate::loyd::diag::line(&format!("poe2 price: {e}"));
            // The trade site does not know this league (launch day): ask again next time.
            if e.starts_with("search 400") || e.starts_with("search 404") || e.to_lowercase().contains("league") {
                if let Some(d) = super::app_dir() {
                    forget_league(d);
                }
                // 2.1.45 (launch day): said honestly – no price instead of a wrong one.
                return json!({ "state": "none", "why": "league", "league": league });
            }
            return json!({ "state": "error" });
        }
    };
    checker().lock().kept.insert(key, (Instant::now(), out.clone()));
    out
}

/// One search: its total, its page on the trade site, the first ten ids.
#[cfg(feature = "loyd-net")]
fn search_once(site: &str, league: &str, body: &Value, ua: &str) -> Result<(u64, String, String, Vec<String>), String> {
    let a = request("search", &format!("{site}/api/trade2/search/poe2/{}", enc(league)), Some(body), ua)?;
    let v: Value = serde_json::from_str(&a.body).map_err(|e| format!("search {}: {e}", a.status))?;
    if a.status != 200 {
        return Err(format!("search {}: {}", a.status, v.get("error").map(|e| e.to_string()).unwrap_or_default()));
    }
    let id = v.get("id").and_then(Value::as_str).ok_or("no search id")?.to_string();
    let total = v.get("total").and_then(Value::as_u64).unwrap_or(0);
    let url = format!("{site}/trade2/search/poe2/{}/{}", enc(league), enc(&id));
    let ids: Vec<String> = v.get("result").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).take(10).map(str::to_string).collect();
    Ok((total, url, id, ids))
}

#[cfg(feature = "loyd-net")]
fn run(q: &Query, relaxed: Option<&Relaxed>, league: &str, ua: &str) -> Result<Value, String> {
    match q {
        Query::Search { lang, body } => {
            let site = host(lang);
            let (mut total, mut url, mut id, mut ids) = search_once(site, league, body, ua)?;
            // 2.1.48b: nothing found – once, in the same press, the looser search (the limits as always).
            let mut loose: Option<&Vec<String>> = None;
            if ids.is_empty() {
                if let Some(r) = relaxed {
                    (total, url, id, ids) = search_once(site, league, &r.body, ua)?;
                    loose = Some(&r.names);
                }
            }
            if ids.is_empty() {
                return Ok(json!({ "state": "empty", "url": url, "total": 0, "relaxed": loose }));
            }
            let f = request("fetch", &format!("{site}/api/trade2/fetch/{}?query={}", ids.join(","), enc(&id)), None, ua)?;
            let fv: Value = serde_json::from_str(&f.body).map_err(|e| format!("fetch {}: {e}", f.status))?;
            let (lo, hi, typical) = summarize_fetch(&fv).ok_or("no prices")?;
            // Similar items only: a hint of the value, never "worth selling" by itself.
            let worth = worth(&typical, total) && total >= FEW_OFFERS && loose.is_none();
            // 2.1.48: Divine ↔ Exalted – the rate kept, or asked once with this same press (only when
            // the exchange may be asked right now; else no conversion, never a wait for it).
            let rate = divine_rate_now(lang, league, ua, typical["currency"].as_str());
            let other = other_unit(&typical, rate);
            // 2.1.49: bait prices left out – said how many.
            let (baits, cut) = baits(&fv);
            Ok(json!({ "state": "ok", "lo": lo, "hi": hi, "typical": typical, "other": other, "rate": rate, "offers": offers_of(&fv, 5, cut.as_ref(), rate), "baits": baits, "worth": worth, "total": total, "fetched": ids.len(), "unsure": total < FEW_OFFERS, "relaxed": loose, "url": url }))
        }
        Query::Exchange { lang, want, have } => {
            let site = host(lang);
            let body = json!({ "query": { "status": { "option": "online" }, "have": [have], "want": [want] }, "sort": { "have": "asc" }, "engine": "new" });
            let a = request("exchange", &format!("{site}/api/trade2/exchange/poe2/{}", enc(league)), Some(&body), ua)?;
            let v: Value = serde_json::from_str(&a.body).map_err(|e| format!("exchange {}: {e}", a.status))?;
            let url = v.get("id").and_then(Value::as_str).map(|id| format!("{site}/trade2/exchange/poe2/{}/{}", enc(league), enc(id)));
            Ok(match summarize_exchange(&v) {
                // 2.1.39: 1 Exalted is the least one pays – "günstig (≈ 1 Erhabene)", not a price.
                Some((rate, n)) => {
                    if want == "divine" && have == "exalted" && (n as u64) >= FEW_OFFERS {
                        checker().lock().divine = Some((Instant::now(), rate));
                    }
                    // 2.1.48: a dear one also in Divine ("≈ 1,2 Divine").
                    let other = if have == "exalted" && want != "divine" {
                        other_unit(&json!({ "amount": rate, "currency": "exalted" }), checker().lock().divine_rate(Instant::now())).filter(|o| o["amount"].as_f64().unwrap_or(0.0) >= 0.1)
                    } else {
                        None
                    };
                    json!({ "state": "rate", "want": want, "have": have, "rate": rate, "other": other, "total": v.get("total"), "offers": n, "unsure": (n as u64) < FEW_OFFERS, "floor": have == "exalted" && rate <= 1.0, "url": url })
                }
                None => json!({ "state": "noRate", "url": url }),
            })
        }
    }
}

/// 2.1.48: Exalted for one Divine – kept (30 minutes), else asked from the exchange with the press
/// that needs it, only if the exchange may be asked right now (no wait, no second press).
#[cfg(feature = "loyd-net")]
fn divine_rate_now(lang: &str, league: &str, ua: &str, currency: Option<&str>) -> Option<f64> {
    if !matches!(currency, Some("exalted" | "divine")) {
        return None;
    }
    if let Some(r) = checker().lock().divine_rate(Instant::now()) {
        return Some(r);
    }
    if checker().lock().wait(&["exchange"], Instant::now()).is_some() {
        return None;
    }
    let q = Query::Exchange { lang: lang.to_string(), want: "divine".into(), have: "exalted".into() };
    let v = run(&q, None, league, ua).ok()?;
    checker().lock().kept.insert(q.cache_key(league), (Instant::now(), v));
    checker().lock().divine_rate(Instant::now())
}

#[cfg(not(feature = "loyd-net"))]
pub fn league(_dir: &Path, set: Option<String>, _ua: &str) -> Result<String, String> {
    set.filter(|l| !l.is_empty()).ok_or_else(|| "built without loyd-net".into())
}

#[cfg(not(feature = "loyd-net"))]
pub fn check(_q: &Query, _relaxed: Option<&Relaxed>, _league: &str, _ua: &str) -> Value {
    json!({ "state": "error" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loyd::poe2::items::parse;

    const BOOTS_DE: &str = "Gegenstandsklasse: Stiefel\nSeltenheit: Selten\nGrabes Pfad\nGeschnürte Stiefel\n--------\nAusweichwert: 72 (augmentiert)\n--------\nErfordert: Stufe 22, 31 Ges\n--------\nGegenstandsstufe: 27\n--------\n+28 zu maximalem Leben\n+24% zu Kältewiderstand\n20% erhöhte Bewegungsgeschwindigkeit\n+11 zu Geschick\n";
    const BOOTS_EN: &str = "Item Class: Boots\nRarity: Rare\nDread Trail\nLaced Boots\n--------\nEvasion Rating: 72 (augmented)\n--------\nRequires: Level 22, 31 Dex\n--------\nItem Level: 27\n--------\n+28 to maximum Life\n+24% to Cold Resistance\n20% increased Movement Speed\n+11 to Dexterity\n";

    #[test]
    fn german_and_english_boots_give_the_same_search() {
        let w = |l: &str| if l.contains("Leben") || l.contains("Life") { 3 } else { 1 };
        let de = query_for(&parse(BOOTS_DE).unwrap(), &w).unwrap();
        let en = query_for(&parse(BOOTS_EN).unwrap(), &w).unwrap();
        let (Query::Search { lang: l1, body: b1 }, Query::Search { lang: l2, body: b2 }) = (de, en) else { panic!("searches") };
        assert_eq!((l1.as_str(), l2.as_str()), ("de", "en"));
        assert_eq!(b1["query"]["type"], "Geschnürte Stiefel");
        assert_eq!(b2["query"]["type"], "Laced Boots");
        assert_eq!(b1["query"]["stats"], b2["query"]["stats"], "the same stats in both languages");
        let f = b2["query"]["stats"][0]["filters"].as_array().unwrap();
        assert_eq!(f.len(), 4);
        // 2.1.49: life as the total, ±10 % (Loyd); the cold resistance as the elemental total.
        // 2.1.50 (Loyd, NACHTEST 2): the upper limit off at first – from 90 %, no maximum.
        assert_eq!(f[0], json!({ "id": "pseudo.pseudo_total_life", "value": { "min": 25.0 } }), "life first, from 90 %");
        assert!(f.iter().any(|x| x["id"] == "explicit.stat_2250533757" && x["value"] == json!({ "min": 18.0 })), "movement speed");
        assert!(f.iter().any(|x| x["id"] == "pseudo.pseudo_total_elemental_resistance" && x["value"]["min"] == 21.0));
    }

    #[test]
    fn uniques_by_name_currency_by_exchange_magic_not() {
        let w = |_: &str| 1;
        let unique = "Item Class: Boots\nRarity: Unique\nBushwhack\nLeather Shoes\n--------\nItem Level: 40\n--------\n+30% to Chaos Resistance\n";
        let Ok(Query::Search { body, .. }) = query_for(&parse(unique).unwrap(), &w) else { panic!() };
        assert_eq!((body["query"]["name"].as_str(), body["query"]["type"].as_str()), (Some("Bushwhack"), Some("Leather Shoes")));
        assert!(body["query"].get("stats").is_none());
        let divine = "Item Class: Stackable Currency\nRarity: Currency\nDivine Orb\n--------\nStack Size: 1/20\n--------\nRandomises the numeric values\n";
        assert_eq!(query_for(&parse(divine).unwrap(), &w), Ok(Query::Exchange { lang: "en".into(), want: "divine".into(), have: "exalted".into() }));
        let exalted_de = "Gegenstandsklasse: Stapelbare Währung\nSeltenheit: Währung\nErhabene Sphäre\n--------\nStapelgröße: 3/20\n--------\nx\n";
        assert_eq!(query_for(&parse(exalted_de).unwrap(), &w), Ok(Query::Exchange { lang: "de".into(), want: "divine".into(), have: "exalted".into() }));
        let magic = "Item Class: Rings\nRarity: Magic\nGlowing Ring of Silence\n--------\nItem Level: 12\n--------\n+6 to Accuracy Rating\n";
        assert_eq!(query_for(&parse(magic).unwrap(), &w), Err("magic"));
    }

    /// 2.1.54 (A2, PoE2 1.0 „English item names“): German labels and properties with English names – the
    /// search goes to the English site with the English base, the properties still give the same stat ids;
    /// and the other way round. Currency by its English name in a German game: the exchange.
    #[test]
    fn mixed_language_item_texts() {
        let w = |l: &str| if l.contains("Leben") || l.contains("Life") { 3 } else { 1 };
        let mixed = "Gegenstandsklasse: Stiefel\nSeltenheit: Selten\nDread Trail\nLaced Boots\n--------\nAusweichwert: 72 (augmentiert)\n--------\nErfordert: Stufe 22, 31 Ges\n--------\nGegenstandsstufe: 27\n--------\n+28 zu maximalem Leben\n+24% zu Kältewiderstand\n20% erhöhte Bewegungsgeschwindigkeit\n+11 zu Geschick\n";
        let item = parse(mixed).unwrap();
        assert_eq!((item.lang.as_str(), super::super::items::names_lang(&item).as_str()), ("de", "en"));
        let (Query::Search { lang, body }, Query::Search { body: en, .. }) = (query_for(&item, &w).unwrap(), query_for(&parse(BOOTS_EN).unwrap(), &w).unwrap()) else { panic!("searches") };
        assert_eq!((lang.as_str(), body["query"]["type"].as_str()), ("en", Some("Laced Boots")));
        assert_eq!(body["query"]["stats"], en["query"]["stats"], "German properties, the same stat ids");
        // The other way round: English labels, German names.
        let other = "Item Class: Boots\nRarity: Rare\nGrabes Pfad\nGeschnürte Stiefel\n--------\nItem Level: 27\n--------\n+28 to maximum Life\n";
        let Ok(Query::Search { lang, body }) = query_for(&parse(other).unwrap(), &w) else { panic!() };
        assert_eq!((lang.as_str(), body["query"]["type"].as_str()), ("de", Some("Geschnürte Stiefel")));
        // A unique with its English name in a German game.
        let unique = "Gegenstandsklasse: Stiefel\nSeltenheit: Einzigartig\nBushwhack\nLeather Shoes\n--------\nGegenstandsstufe: 40\n--------\n+30% zu Chaoswiderstand\n";
        let Ok(Query::Search { lang, body }) = query_for(&parse(unique).unwrap(), &w) else { panic!() };
        assert_eq!((lang.as_str(), body["query"]["name"].as_str(), body["query"]["type"].as_str()), ("en", Some("Bushwhack"), Some("Leather Shoes")));
        // Currency: English name, German labels – the exchange knows it.
        let divine = "Gegenstandsklasse: Stapelbare Währung\nSeltenheit: Währung\nDivine Orb\n--------\nStapelgröße: 1/20\n--------\nx\n";
        assert!(matches!(query_for(&parse(divine).unwrap(), &w), Ok(Query::Exchange { want, .. }) if want == "divine"));
        // 1.0.0c: Crimson Copper is now Sanguar Resin (the trade site's id stays).
        let resin = "Gegenstandsklasse: Stapelbare Währung\nSeltenheit: Währung\nSanguar Resin\n--------\nStapelgröße: 1/20\n--------\nx\n";
        assert!(matches!(query_for(&parse(resin).unwrap(), &w), Ok(Query::Exchange { want, .. }) if want == "crimson-copper"));
        // A plain German item stays German.
        assert_eq!(super::super::items::names_lang(&parse(BOOTS_DE).unwrap()), "de");
        // A magic item: its base inside the name.
        let magic = parse("Gegenstandsklasse: Stiefel\nSeltenheit: Magisch\nLaced Boots of the Fox\n--------\nGegenstandsstufe: 12\n--------\n+10 zu Geschick\n").unwrap();
        assert_eq!(super::super::items::names_lang(&magic), "en");
    }

    /// Real requests to GGG's trade site (a few, within its limits): run by
    /// hand, `cargo test live_prices -- --ignored --nocapture`.
    #[cfg(feature = "loyd-net")]
    #[test]
    #[ignore]
    fn live_prices() {
        let dir = std::env::temp_dir().join(format!("loyd-price-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ua = user_agent("test");
        let league = league(&dir, None, &ua).expect("a league");
        println!("league: {league}");
        let w = |l: &str| if l.contains("Leben") || l.contains("Life") { 3 } else { 1 };
        let easy_en = "Item Class: Boots
Rarity: Rare
Dread Trail
Laced Boots
--------
Item Level: 27
--------
+28 to maximum Life
20% increased Movement Speed
";
        let easy_de = "Gegenstandsklasse: Stiefel
Seltenheit: Selten
Grabes Pfad
Geschnürte Stiefel
--------
Gegenstandsstufe: 27
--------
+28 zu maximalem Leben
20% erhöhte Bewegungsgeschwindigkeit
";
        // 2.1.48b: a ring with six properties – the looser search in the same press.
        let ring = parse(RING6).unwrap();
        let key = |l: &str| Some(l.split_whitespace().last().unwrap_or("").to_string());
        let v = check(&query_for(&ring, &w).unwrap(), relaxed_for(&ring, &w, &key).as_ref(), &league, &ua);
        println!("ring6: {}", with_names(v.clone(), "de"));
        for text in [easy_en, easy_de] {
            let q = query_for(&parse(text).unwrap(), &w).unwrap();
            let v = check(&q, None, &league, &ua);
            println!("{}", with_names(v.clone(), "de"));
            assert!(["ok", "empty", "wait"].contains(&v["state"].as_str().unwrap()), "{v}");
        }
        // The same search again: kept, no request.
        let q = query_for(&parse(easy_en).unwrap(), &w).unwrap();
        let before = checker().lock().policies["search"].ours.len();
        let _ = check(&q, None, &league, &ua);
        assert_eq!(checker().lock().policies["search"].ours.len(), before, "kept");
        let divine = "Item Class: Stackable Currency
Rarity: Currency
Divine Orb
--------
Stack Size: 1/20
--------
x
";
        let v = check(&query_for(&parse(divine).unwrap(), &w).unwrap(), None, &league, &ua);
        println!("{}", with_names(v.clone(), "de"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// 2.1.48: every rule the trade site names is kept – Ip, Account, Client – and 429s in a row
    /// wait longer and longer.
    #[test]
    fn every_rule_and_a_growing_pause() {
        let headers: HashMap<&str, &str> = [
            ("x-rate-limit-rules", "Ip,Account"),
            ("x-rate-limit-ip", "8:10:60,15:60:120"),
            ("x-rate-limit-ip-state", "1:10:0,2:60:0"),
            ("x-rate-limit-account", "3:5:60"),
            ("x-rate-limit-account-state", "2:5:0"),
        ]
        .into_iter()
        .collect();
        let h = |n: &str| headers.get(n).map(|s| s.to_string());
        let (rules, state) = rules_from(&h);
        assert_eq!(rules.as_deref(), Some("8:10:60,15:60:120,3:5:60"));
        assert_eq!(state.as_deref(), Some("1:10:0,2:60:0,2:5:0"));
        let t0 = Instant::now();
        let mut p = Policy::default();
        p.note(rules.as_deref(), state.as_deref(), None, t0);
        assert_eq!(p.rules, vec![(8, 10), (15, 60), (3, 5)]);
        assert!(p.wait(t0).is_some(), "the account rule (2 of 3 used): wait, though the IP has room");
        // Only the rules' names: no state → nothing counted as used, still every rule kept.
        let only: HashMap<&str, &str> = [("x-rate-limit-rules", "Client"), ("x-rate-limit-client", "10:5:10")].into_iter().collect();
        let (r, s) = rules_from(&|n: &str| only.get(n).map(|x| x.to_string()));
        assert_eq!((r.as_deref(), s.as_deref()), (Some("10:5:10"), Some("0:5:0")));
        assert_eq!(rules_from(&|_: &str| None), (None, None));
        // 429: 60 s, 120 s, 240 s … at most 15 minutes; the site's Retry-After when it says more.
        assert_eq!((backoff(1, None), backoff(2, None), backoff(3, None)), (60, 120, 240));
        assert_eq!(backoff(9, None), 900);
        assert_eq!(backoff(1, Some(10)), 60, "never less than a minute");
        assert_eq!(backoff(1, Some(1800)), 1800, "the site's own longer wait");
        let mut c = Checker::default();
        assert_eq!(c.answered("search", 429, None, t0), Some(60));
        assert_eq!(c.answered("search", 429, None, t0), Some(120));
        assert!(c.wait(&["search", "fetch"], t0).unwrap() >= 120, "\"Preis in 120 s\" – no request");
        assert_eq!(c.answered("search", 200, None, t0), None);
        assert_eq!(c.strikes, 0, "an answer: back to the start");
    }

    /// 2.1.48: the result – median, span, the cheapest offers with their age, Divine ↔ Exalted.
    #[test]
    fn offers_with_age_and_the_other_unit() {
        let fetch = json!({ "result": [
            { "listing": { "indexed": "2026-12-13T10:00:00Z", "price": { "amount": 2, "currency": "exalted" }, "account": { "name": "someone" } } },
            { "listing": { "indexed": "2026-12-12T10:00:00Z", "price": { "amount": 6, "currency": "exalted" } } },
            { "listing": { "price": { "amount": 9, "currency": "exalted" } } } ] });
        let o = offers_of(&fetch, 5, None, None);
        assert_eq!(o.len(), 3);
        assert_eq!(o[0], json!({ "amount": 2.0, "currency": "exalted", "at": "2026-12-13T10:00:00Z" }), "price and age, never a seller's name");
        assert_eq!(o[2]["at"], Value::Null);
        assert_eq!(offers_of(&fetch, 2, None, None).len(), 2);
        let (lo, hi, med) = summarize_fetch(&fetch).unwrap();
        assert_eq!((lo["amount"].as_f64(), hi["amount"].as_f64(), med["amount"].as_f64()), (Some(2.0), Some(9.0), Some(6.0)));
        let even = json!({ "result": [ { "listing": { "price": { "amount": 2, "currency": "divine" } } }, { "listing": { "price": { "amount": 3, "currency": "divine" } } } ] });
        assert_eq!(summarize_fetch(&even).unwrap().2["amount"].as_f64(), Some(2.5));
        assert_eq!(other_unit(&json!({ "amount": 66, "currency": "exalted" }), Some(165.0)), Some(json!({ "amount": 0.4, "currency": "divine" })));
        assert_eq!(other_unit(&json!({ "amount": 2, "currency": "divine" }), Some(165.0)), Some(json!({ "amount": 330.0, "currency": "exalted" })));
        assert_eq!(other_unit(&json!({ "amount": 2, "currency": "chaos" }), Some(165.0)), None);
        assert_eq!(other_unit(&json!({ "amount": 2, "currency": "exalted" }), None), None, "no rate known: no conversion");
        let named = with_names(json!({ "state": "ok", "other": { "amount": 0.4, "currency": "divine" }, "offers": [{ "amount": 2, "currency": "exalted" }] }), "de");
        assert_eq!((named["other"]["name"].as_str(), named["offers"][0]["name"].as_str()), (Some("Göttliche"), Some("Erhabene")));
        // The rate state keeps its number of offers.
        assert_eq!(with_names(json!({ "state": "rate", "offers": 17 }), "de")["offers"], 17);
    }

    /// 2.1.49 (Loyd): the search – ±10 % within the roll's range, life and resistances as totals,
    /// item level and quality, lines on/off with − / +.
    #[test]
    fn a_better_search_with_lines_to_change() {
        let w = |l: &str| if l.contains("Life") { 3 } else { 1 };
        let text = "Item Class: Helmets
Rarity: Rare
Doom Crown
Iron Hat
--------
Quality: +12% (augmented)
Armour: 80
--------
Item Level: 64
--------
+10 to maximum Life (implicit)
--------
+28(25-30) to maximum Life
+20(15-25)% to Fire Resistance
+10% to all Elemental Resistances
+13% to Chaos Resistance
+15 to Strength
";
        let item = parse(text).unwrap();
        let f = filters_for(&item, &w);
        let by = |id: &str| f.iter().find(|x| x.id == id).cloned().unwrap_or_else(|| panic!("{id}: {f:?}"));
        let life = by("pseudo.pseudo_total_life");
        assert_eq!((life.value, life.min, life.max, life.on), (38.0, Some(34.0), None, true), "implicit and explicit life summed");
        assert_eq!(life.cap, 42.0, "the upper limit: off at first, one click turns on +10 %");
        assert_eq!(by("pseudo.pseudo_total_elemental_resistance").value, 50.0, "20 % fire + 3 × 10 % all");
        assert_eq!(by("pseudo.pseudo_total_chaos_resistance").value, 13.0);
        assert!(!f.iter().any(|x| x.id == "explicit.stat_3299347043"), "no single life line next to the total");
        let st = by("explicit.stat_4080418644");
        assert_eq!((st.min, st.max, st.cap), (Some(13.0), None, 17.0));
        assert!(st.text.contains("Strength") && !st.text.contains('('));
        let (ilvl, q) = (by("ilvl"), by("quality"));
        assert_eq!((ilvl.min, ilvl.on, q.value, q.on), (Some(64.0), false, 12.0, false), "item level and quality: shown, off");
        // The roll's range: never asked outside it (a 28 of 25–30: 25–30, not 25–31).
        let ranged = parse("Item Class: Rings
Rarity: Rare
A
Ruby Ring
--------
Item Level: 20
--------
+28(25-30) to Strength
").unwrap();
        let r = filters_for(&ranged, &w);
        assert_eq!((r[0].value, r[0].min, r[0].max, r[0].cap), (28.0, Some(25.0), None, 30.0));
        assert_eq!(range_of("+28(25-30) to Strength"), Some((25.0, 30.0)));
        assert_eq!(range_of("+28 to Strength (implicit)"), None);
        // On / off, − / +, the upper limit off: the search follows.
        let mut f2 = f.clone();
        let i = f2.iter().position(|x| x.id == "pseudo.pseudo_total_life").unwrap();
        f2[i].change("down");
        assert_eq!(f2[i].min, Some(32.0), "a step of 5 % (2)");
        f2[i].change("up");
        f2[i].change("up");
        assert_eq!(f2[i].min, Some(36.0));
        assert_eq!(f2[i].max, None, "no upper limit at first");
        f2[i].change("max");
        assert_eq!(f2[i].max, Some(42.0), "one click: up to +10 %");
        f2[i].change("max");
        assert_eq!(f2[i].max, None, "and off again");
        let c = f2.iter().position(|x| x.id == "pseudo.pseudo_total_chaos_resistance").unwrap();
        let was = f2[c].on;
        f2[c].change("on");
        assert_ne!(f2[c].on, was);
        let q = f2.iter().position(|x| x.id == "quality").unwrap();
        f2[q].change("on");
        let Ok(Query::Search { body, .. }) = query_with(&item, &f2) else { panic!() };
        let stats = body["query"]["stats"][0]["filters"].as_array().unwrap();
        assert!(stats.contains(&json!({ "id": "pseudo.pseudo_total_life", "value": { "min": 36.0 } })));
        assert_eq!(stats.iter().any(|x| x["id"] == "pseudo.pseudo_total_chaos_resistance"), !was);
        assert_eq!(body["query"]["filters"]["misc_filters"]["filters"]["quality"], json!({ "min": 12.0 }));
        assert!(body["query"]["filters"]["misc_filters"]["filters"].get("ilvl").is_none(), "item level stays off");
        // Small values in tenths.
        let tiny = Filter { id: "x.y".into(), text: String::new(), value: 1.5, min: Some(1.3), max: Some(1.7), cap: 1.7, on: true, weight: 1 };
        assert_eq!(tiny.step(), 0.1);
        assert_eq!((min_of(1.5), max_of(1.5)), (1.3, 1.7));
    }

    /// 2.1.49: bait prices (far below the others) are left out of the span, the median and the list.
    #[test]
    fn bait_prices_left_out() {
        let offer = |a: f64, c: &str| json!({ "listing": { "price": { "amount": a, "currency": c } } });
        let fetch = json!({ "result": [offer(1.0, "exalted"), offer(2.0, "exalted"), offer(10.0, "exalted"), offer(11.0, "exalted"), offer(12.0, "exalted"), offer(14.0, "exalted")] });
        let (lo, hi, med) = summarize_fetch(&fetch).unwrap();
        assert_eq!((lo["amount"].as_f64(), hi["amount"].as_f64(), med["amount"].as_f64()), (Some(10.0), Some(14.0), Some(11.5)));
        let (n, cut) = baits(&fetch);
        assert_eq!(n, 2);
        let list = offers_of(&fetch, 5, cut.as_ref(), None);
        assert_eq!(list.iter().map(|o| o["amount"].as_f64().unwrap()).collect::<Vec<_>>(), vec![10.0, 11.0, 12.0, 14.0]);
        // A Divine offer far below (with the rate): a bait too; a fair one stays.
        let mixed = json!({ "result": [offer(0.01, "divine"), offer(100.0, "exalted"), offer(110.0, "exalted"), offer(120.0, "exalted"), offer(130.0, "exalted"), offer(1.0, "divine")] });
        let (_, cut) = baits(&json!({ "result": [offer(1.0, "exalted"), offer(100.0, "exalted"), offer(110.0, "exalted"), offer(120.0, "exalted"), offer(130.0, "exalted")] }));
        let shown = offers_of(&mixed, 6, cut.as_ref(), Some(165.0));
        assert_eq!(shown.len(), 5, "the 0.01 Divine one (1.65 Exalted) left out, the 1 Divine (165) kept");
        // Prices close together, or too few: nothing left out.
        assert_eq!(bait_floor(&[5.0, 6.0, 7.0, 8.0]), None);
        assert_eq!(bait_floor(&[1.0, 10.0, 11.0]), None, "fewer than four offers");
        assert_eq!(bait_floor(&[1.0, 1.0, 1.0, 10.0, 11.0]), None, "never fewer than three left");
    }

    const RING6: &str = "Item Class: Rings\nRarity: Rare\nHeavenly Coil\nSapphire Ring\n--------\nItem Level: 70\n--------\n+21% to Cold Resistance (implicit)\n--------\n+62 to maximum Life\n+38% to Fire Resistance\n+31% to Lightning Resistance\n+24 to Intelligence\n+87 to Accuracy Rating\n+29 to maximum Mana\n";

    /// 2.1.48b (Loyd's test: rares with six properties found nothing): the looser search keeps the
    /// 2–3 weightiest properties from 80 %, the same base; boots keep their movement speed.
    #[test]
    fn a_looser_search_for_rares_with_many_properties() {
        let w = |l: &str| if l.contains("Life") { 3 } else if l.contains("Resistance") { 2 } else { 1 };
        let key = |l: &str| Some(if l.contains("Life") { "life" } else if l.contains("Fire") { "fireRes" } else if l.contains("Lightning") { "lightningRes" } else if l.contains("Movement") { "moveSpeed" } else { "x" }.to_string());
        let ring = parse(RING6).unwrap();
        let Ok(Query::Search { body: full, .. }) = query_for(&ring, &w) else { panic!() };
        // 2.1.49: life and the three resistances as totals – five lines.
        assert_eq!(full["query"]["stats"][0]["filters"].as_array().unwrap().len(), 5, "the full search");
        let r = relaxed_for(&ring, &w, &key).unwrap();
        let f = r.body["query"]["stats"][0]["filters"].as_array().unwrap();
        assert_eq!(f.len(), 3);
        assert_eq!(f[0], json!({ "id": "explicit.stat_3299347043", "value": { "min": 49.0 } }), "life from 80 %");
        assert_eq!(r.names, ["life", "fireRes", "lightningRes"]);
        assert_eq!(r.body["query"]["type"], "Sapphire Ring", "the same base");
        // Boots: movement speed first, though the general weight says otherwise.
        let boots = parse("Item Class: Boots\nRarity: Rare\nX\nLaced Boots\n--------\nItem Level: 30\n--------\n+40 to maximum Life\n+30% to Fire Resistance\n+20% to Cold Resistance\n20% increased Movement Speed\n+10 to Dexterity\n").unwrap();
        let rb = relaxed_for(&boots, &w, &key).unwrap();
        assert_eq!(rb.names[0], "moveSpeed");
        assert_eq!(rb.names.len(), 3);
        // Nothing to loosen for a unique, currency, a magic item.
        assert!(relaxed_for(&parse("Item Class: Rings\nRarity: Magic\nGlowing Ring\n--------\n+6 to Accuracy Rating\n").unwrap(), &w, &key).is_none());
        // The window: similar items said, never "niemand bietet so eins an" (it said nothing about the value).
        let page = include_str!("item.html");
        assert!(page.contains("pRelaxed.replace(\"{l}\"") && page.contains("? t.pLoosen : t.pOpen"));
        assert!(!page.contains("Gerade bietet niemand so eins an"));
    }

    /// 2.1.48: fragments, keys and splinters (normal items) go to the exchange; a plain base does not.
    #[test]
    fn fragments_and_keys_by_the_exchange() {
        let w = |_: &str| 1;
        let frag = "Item Class: Pinnacle Keys
Rarity: Normal
Ancient Crisis Fragment
--------
x
";
        assert_eq!(query_for(&parse(frag).unwrap(), &w), Ok(Query::Exchange { lang: "en".into(), want: "ancient-crisis-fragment".into(), have: "exalted".into() }));
        let rune = "Item Class: Socketable
Rarity: Currency
Lesser Iron Rune
--------
x
";
        assert!(matches!(query_for(&parse(rune).unwrap(), &w), Ok(Query::Exchange { .. })));
        let plain = "Item Class: Rings
Rarity: Normal
Iron Ring
--------
Item Level: 3
";
        assert_eq!(query_for(&parse(plain).unwrap(), &w), Err("magic"));
        assert_eq!(exchange_id("en", "Reliquary Keys"), None, "a heading of the list is no item");
    }

    #[test]
    fn the_limits_are_kept_with_room() {
        let t0 = Instant::now();
        let mut p = Policy::with(&[(5, 10), (15, 60)]);
        assert_eq!(p.wait(t0), None);
        p.ours.push(t0);
        p.ours.push(t0);
        let w = p.wait(t0).expect("two of five in 10 s: wait");
        assert!(w <= Duration::from_secs(10) && w > Duration::from_secs(9));
        // The site's own count near the limit (others on this IP): wait too.
        let mut q = Policy::with(&[(5, 10)]);
        q.note(Some("5:10:60"), Some("4:10:0"), None, t0);
        assert!(q.wait(t0).is_some());
        // A 429: blocked as long as it says.
        let mut r = Policy::with(&[(5, 10)]);
        r.note(None, None, Some(20), t0);
        assert!(r.wait(t0).unwrap() >= Duration::from_secs(19));
        let mut c = Checker::default();
        c.policies.insert("search", r);
        assert!(c.wait(&["search"], t0).unwrap() >= 19);
    }

    #[test]
    fn prices_and_rates_from_the_answers() {
        let fetch = json!({ "result": [
            { "listing": { "price": { "amount": 1, "currency": "exalted" } } },
            { "listing": { "price": { "amount": 3, "currency": "exalted" } } },
            { "listing": { "price": { "amount": 4, "currency": "exalted" } } },
            { "listing": { "price": { "amount": 5, "currency": "exalted" } } },
            { "listing": { "price": { "amount": 5, "currency": "exalted" } } },
            { "listing": { "price": { "amount": 2, "currency": "divine" } } } ] });
        let (lo, hi, typical) = summarize_fetch(&fetch).unwrap();
        assert_eq!((lo["amount"].as_f64(), hi["amount"].as_f64()), (Some(1.0), Some(5.0)));
        // 2.1.48 (Loyd: the median): 1, 3, 4, 5, 5 Exalted (the Divine one left out) → 4.
        assert_eq!(typical["amount"].as_f64(), Some(4.0), "the median of the offers in the main currency");
        assert!(worth(&typical, 22) && !worth(&typical, 2), "one or two offers are no market");
        // Mixed currencies: only the one most offers ask for (TEST-18).
        let mixed = json!({ "result": [
            { "listing": { "price": { "amount": 1, "currency": "exalted" } } },
            { "listing": { "price": { "amount": 2, "currency": "chaos" } } },
            { "listing": { "price": { "amount": 3, "currency": "chaos" } } },
            { "listing": { "price": { "amount": 4, "currency": "chaos" } } },
            { "listing": { "price": { "amount": 20, "currency": "exalted" } } } ] });
        let (lo, hi, ty) = summarize_fetch(&mixed).unwrap();
        assert_eq!((lo["currency"].as_str(), hi["currency"].as_str(), ty["currency"].as_str()), (Some("chaos"), Some("chaos"), Some("chaos")));
        assert_eq!((lo["amount"].as_f64(), hi["amount"].as_f64()), (Some(2.0), Some(4.0)));
        assert!(!worth(&json!({ "amount": 0.5, "currency": "exalted" }), 22));
        assert!(rank(&json!({ "amount": 1, "currency": "divine" })) > rank(&json!({ "amount": 50, "currency": "exalted" })));
        let ex = json!({ "result": { "a": { "listing": { "offers": [{ "exchange": { "currency": "exalted", "amount": 330 }, "item": { "currency": "divine", "amount": 2 } }] } },
                                     "b": { "listing": { "offers": [{ "exchange": { "currency": "exalted", "amount": 160 }, "item": { "currency": "divine", "amount": 1 } }] } },
                                     "c": { "listing": { "offers": [{ "exchange": { "currency": "exalted", "amount": 170 }, "item": { "currency": "divine", "amount": 1 } }] } } } });
        assert_eq!(summarize_exchange(&ex), Some((165.0, 3)));
        // 2.1.39: the trade site's real answer for "Uncut Support Gem (Level 1)" in Standard (08.12.2026):
        // 1, 1, 1, 1, 2, 5, 5, 5, 10, 10, 15, 20, 20, 20 … Exalted each – it goes for 1 (the floor).
        let real = [1, 1, 1, 1, 2, 5, 5, 5, 10, 10, 15, 20, 20, 20, 25, 30, 50];
        let offers: serde_json::Map<String, Value> = real.iter().enumerate().map(|(i, p)| (format!("o{i}"), json!({ "listing": { "offers": [{ "exchange": { "currency": "exalted", "amount": p }, "item": { "currency": "uncut-support-gem-1", "amount": 1 } }] } }))).collect();
        assert_eq!(summarize_exchange(&json!({ "result": offers })), Some((1.0, 17)));
        // Ten gems for one Exalted: 0.1 each.
        let bulk = json!({ "result": { "a": { "listing": { "offers": [{ "exchange": { "currency": "exalted", "amount": 1 }, "item": { "currency": "x", "amount": 10 } }] } } } });
        assert_eq!(summarize_exchange(&bulk), Some((0.1, 1)));
        // The league list: kept 30 minutes on Standard (launch day), 3 hours in a league.
        assert_eq!(league_fresh("Standard"), Duration::from_secs(1800));
        assert_eq!(league_fresh("Forbidden Rites"), LEAGUE_FRESH);
        let leagues = json!({ "result": [{ "id": "Forbidden Rites", "realm": "poe2" }, { "id": "HC Forbidden Rites", "realm": "poe2" }, { "id": "Standard", "realm": "poe2" }] });
        assert_eq!(current_league(&leagues).as_deref(), Some("Forbidden Rites"));
        // 2.1.39: between two leagues (the trade site's list on 08.12.2026): Standard.
        let between = json!({ "result": [{ "id": "Standard", "realm": "poe2" }, { "id": "Hardcore", "realm": "poe2" }] });
        assert_eq!(current_league(&between).as_deref(), Some("Standard"));
        assert_eq!(current_league(&json!({ "result": [] })), None);
        // 2.1.40 (1.0): special leagues first in the list – the normal launch league is taken.
        let launch = json!({ "result": [
            { "id": "Hardcore Conquerors of Wraeclast", "realm": "poe2" }, { "id": "HC SSF Conquerors of Wraeclast", "realm": "poe2" },
            { "id": "SSF Conquerors of Wraeclast", "realm": "poe2" }, { "id": "Solo Self-Found Conquerors of Wraeclast", "realm": "poe2" },
            { "id": "Ruthless Conquerors of Wraeclast", "realm": "poe2" }, { "id": "Standard SSF", "realm": "poe2" },
            { "id": "Conquerors of Wraeclast", "realm": "poe2" }, { "id": "Standard", "realm": "poe2" }, { "id": "Hardcore", "realm": "poe2" } ] });
        assert_eq!(current_league(&launch).as_deref(), Some("Conquerors of Wraeclast"));
        let only_special = json!({ "result": [{ "id": "Hardcore", "realm": "poe2" }, { "id": "SSF Standard", "realm": "poe2" }, { "id": "Standard", "realm": "poe2" }] });
        assert_eq!(current_league(&only_special).as_deref(), Some("Standard"));
        assert!(!special_league("Conquerors of Wraeclast") && !special_league("Dawn of the Hunt"));
        // 2.1.45: GGG's list as it is on launch day (11.12.2026 15:50) – the new league, HC with "HC".
        let today = json!({ "result": [{ "id": "Conquerors of Wraeclast", "realm": "poe2" }, { "id": "HC Conquerors of Wraeclast", "realm": "poe2" }, { "id": "Standard", "realm": "poe2" }, { "id": "Hardcore", "realm": "poe2" }] });
        assert_eq!(current_league(&today).as_deref(), Some("Conquerors of Wraeclast"));
        // A league the trade site does not know yet: "Liga noch nicht verfügbar", never a wrong price.
        let item = include_str!("item.html");
        assert!(item.contains("league: t.pLeague") && item.contains("pLeague: \"Liga noch nicht verfügbar"));
        assert!(include_str!("price.rs").contains("return json!({ \"state\": \"none\", \"why\": \"league\", \"league\": league });"));
        assert_eq!(enc("Forbidden Rites"), "Forbidden%20Rites");
        assert_eq!(currency_name("exalted", "de"), "Erhabene");
        // 2.1.39 (TEST-38: "≤ 1 Erhabene – fast wertlos"; on a new league 1 Exalted is a lot): neutral words.
        let page = include_str!("item.html");
        for w in ["günstig (≈ 1 {h})", "cheap (≈ 1 {h})", "bon marché (≈ 1 {h})"] {
            assert!(page.contains(w), "{w}");
        }
        let low = page.to_lowercase();
        for w in ["wertlos", "worthless", "sans valeur"] {
            assert!(!low.contains(w), "{w}");
        }
    }
}
