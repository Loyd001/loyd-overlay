//! Preis-Check: with the item check (side button / Ctrl+C over an item, only
//! with PoE2 in front) a price from GGG's official trade site, asked
//! straight from the player's computer (never through loyd.gg):
//! "💰 ca. 3–5 Exalted · 12 Angebote", or for currency the trade site's
//! exchange ("1 Divine ≈ 165 Exalted").
//!
//! - One press, one price: a search and one fetch of its first ten offers
//!   (or one exchange request). Nothing in the background, no live search,
//!   no buying or whispering. Results are kept 30 minutes (the same item
//!   again: no new request, TEST-17).
//! - The trade site's limits (X-Rate-Limit-Ip / -State headers) are kept with
//!   room to spare: at most half of each rule, 1.5 s between requests, and a
//!   429's Retry-After waited out. When a request would go over: "Kurz
//!   warten – Preis in 20 s", no request.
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
/// their average, "Adds 3 to 7").
fn value_of(line: &str) -> Option<f64> {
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
    let lang = item.lang.clone();
    let online = json!({ "option": "online" });
    match item.rarity {
        Rarity::Currency => {
            let id = index().items.get(&(lang.clone(), item.name.to_lowercase())).cloned().ok_or("unknown")?;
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
        Rarity::Rare if !item.unidentified => {
            let base = item.base.clone().ok_or("unknown")?;
            let local = !global_class(&item.class);
            let mut found: Vec<(u8, String, f64)> = Vec::new();
            for line in &item.mods {
                let kind = line_kind(line);
                if kind != 'e' {
                    continue;
                }
                let n = norm(line);
                let key = |k: char| index().stats.get(&(lang.clone(), k, n.clone())).cloned();
                let Some(stat) = (if local { key('E').or_else(|| key('e')) } else { key('e').or_else(|| key('E')) }) else { continue };
                let Some(v) = value_of(line) else { continue };
                if found.iter().any(|(_, s, _)| *s == stat) {
                    continue;
                }
                found.push((weight(line), stat, min_of(v)));
            }
            found.sort_by(|a, b| b.0.cmp(&a.0));
            found.truncate(MAX_FILTERS);
            let filters: Vec<Value> = found.iter().map(|(_, s, min)| json!({ "id": format!("explicit.stat_{s}"), "value": { "min": min } })).collect();
            let mut q = json!({ "status": online, "type": base });
            if !filters.is_empty() {
                q["stats"] = json!([{ "type": "and", "filters": filters }]);
            }
            Ok(Query::Search { lang, body: json!({ "query": q, "sort": { "price": "asc" } }) })
        }
        Rarity::Rare => Err("unidentified"),
        Rarity::Gem => Err("gem"),
        Rarity::Magic | Rarity::Normal => Err("magic"),
        Rarity::Other => Err("unknown"),
    }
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
}

impl Default for Checker {
    fn default() -> Self {
        let mut policies = HashMap::new();
        policies.insert("search", Policy::with(&[(5, 10), (15, 60), (30, 300)]));
        policies.insert("fetch", Policy::with(&[(12, 4), (16, 12), (50, 300)]));
        policies.insert("exchange", Policy::with(&[(5, 15), (10, 90), (30, 300)]));
        policies.insert("data", Policy::with(&[(3, 60)]));
        Checker { policies, last: None, kept: HashMap::new(), league: None }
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
    let prices: Vec<(f64, String)> = prices.into_iter().filter(|(_, c)| *c == main).collect();
    let lo = prices.first()?;
    let hi = prices.get(4.min(prices.len() - 1))?;
    let half = prices.len().div_ceil(2);
    let mid = &prices[(half - 1) / 2];
    Some((json!({ "amount": lo.0, "currency": lo.1 }), json!({ "amount": hi.0, "currency": hi.1 }), json!({ "amount": mid.0, "currency": mid.1 })))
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
    for k in ["lo", "hi", "typical"] {
        if let Some(c) = v[k]["currency"].as_str().map(str::to_string) {
            v[k]["name"] = json!(currency_name(&c, lang));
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
        let (rules, state, retry) = (h("x-rate-limit-ip"), h("x-rate-limit-ip-state"), h("retry-after").and_then(|r| r.parse::<u64>().ok()));
        let status = resp.status().as_u16();
        if let Some(p) = checker().lock().policies.get_mut(kind) {
            p.note(rules.as_deref(), state.as_deref(), if status == 429 { retry.or(Some(60)) } else { retry }, Instant::now());
        }
        let body = resp.text().await.map_err(|e| e.to_string())?;
        if status == 429 {
            return Err(format!("wait:{}", retry.unwrap_or(60)));
        }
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
pub fn check(q: &Query, league: &str, ua: &str) -> Value {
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
    let out = match run(q, league, ua) {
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

#[cfg(feature = "loyd-net")]
fn run(q: &Query, league: &str, ua: &str) -> Result<Value, String> {
    match q {
        Query::Search { lang, body } => {
            let site = host(lang);
            let a = request("search", &format!("{site}/api/trade2/search/poe2/{}", enc(league)), Some(body), ua)?;
            let v: Value = serde_json::from_str(&a.body).map_err(|e| format!("search {}: {e}", a.status))?;
            if a.status != 200 {
                return Err(format!("search {}: {}", a.status, v.get("error").map(|e| e.to_string()).unwrap_or_default()));
            }
            let id = v.get("id").and_then(Value::as_str).ok_or("no search id")?.to_string();
            let total = v.get("total").and_then(Value::as_u64).unwrap_or(0);
            let url = format!("{site}/trade2/search/poe2/{}/{}", enc(league), enc(&id));
            let ids: Vec<&str> = v.get("result").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).take(10).collect();
            if ids.is_empty() {
                return Ok(json!({ "state": "empty", "url": url, "total": 0 }));
            }
            let f = request("fetch", &format!("{site}/api/trade2/fetch/{}?query={}", ids.join(","), enc(&id)), None, ua)?;
            let fv: Value = serde_json::from_str(&f.body).map_err(|e| format!("fetch {}: {e}", f.status))?;
            let (lo, hi, typical) = summarize_fetch(&fv).ok_or("no prices")?;
            let worth = worth(&typical, total) && total >= FEW_OFFERS;
            Ok(json!({ "state": "ok", "lo": lo, "hi": hi, "typical": typical, "worth": worth, "total": total, "unsure": total < FEW_OFFERS, "url": url }))
        }
        Query::Exchange { lang, want, have } => {
            let site = host(lang);
            let body = json!({ "query": { "status": { "option": "online" }, "have": [have], "want": [want] }, "sort": { "have": "asc" }, "engine": "new" });
            let a = request("exchange", &format!("{site}/api/trade2/exchange/poe2/{}", enc(league)), Some(&body), ua)?;
            let v: Value = serde_json::from_str(&a.body).map_err(|e| format!("exchange {}: {e}", a.status))?;
            let url = v.get("id").and_then(Value::as_str).map(|id| format!("{site}/trade2/exchange/poe2/{}/{}", enc(league), enc(id)));
            Ok(match summarize_exchange(&v) {
                // 2.1.39: 1 Exalted is the least one pays – "günstig (≈ 1 Erhabene)", not a price.
                Some((rate, n)) => json!({ "state": "rate", "want": want, "have": have, "rate": rate, "total": v.get("total"), "offers": n, "unsure": (n as u64) < FEW_OFFERS, "floor": have == "exalted" && rate <= 1.0, "url": url }),
                None => json!({ "state": "noRate", "url": url }),
            })
        }
    }
}

#[cfg(not(feature = "loyd-net"))]
pub fn league(_dir: &Path, set: Option<String>, _ua: &str) -> Result<String, String> {
    set.filter(|l| !l.is_empty()).ok_or_else(|| "built without loyd-net".into())
}

#[cfg(not(feature = "loyd-net"))]
pub fn check(_q: &Query, _league: &str, _ua: &str) -> Value {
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
        assert_eq!(f[0], json!({ "id": "explicit.stat_3299347043", "value": { "min": 25.0 } }), "life first, from 90 %");
        assert!(f.iter().any(|x| x["id"] == "explicit.stat_2250533757" && x["value"]["min"] == 18.0), "movement speed");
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
        for text in [easy_en, easy_de] {
            let q = query_for(&parse(text).unwrap(), &w).unwrap();
            let v = check(&q, &league, &ua);
            println!("{}", with_names(v.clone(), "de"));
            assert!(["ok", "empty", "wait"].contains(&v["state"].as_str().unwrap()), "{v}");
        }
        // The same search again: kept, no request.
        let q = query_for(&parse(easy_en).unwrap(), &w).unwrap();
        let before = checker().lock().policies["search"].ours.len();
        let _ = check(&q, &league, &ua);
        assert_eq!(checker().lock().policies["search"].ours.len(), before, "kept");
        let divine = "Item Class: Stackable Currency
Rarity: Currency
Divine Orb
--------
Stack Size: 1/20
--------
x
";
        let v = check(&query_for(&parse(divine).unwrap(), &w).unwrap(), &league, &ua);
        println!("{}", with_names(v.clone(), "de"));
        std::fs::remove_dir_all(&dir).ok();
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
        assert_eq!(typical["amount"].as_f64(), Some(3.0), "six offers: the cheaper three, their middle");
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
