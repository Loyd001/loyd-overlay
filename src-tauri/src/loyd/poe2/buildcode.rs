//! 2.4.0 (groundwork, no surface yet): the player's own build, read from what they paste – a build code (the export
//! text of the planner on the PC: XML → zlib → base64 with "-" and "_") or the text of a `.build` file of the game's
//! own Build Planner (JSON, buildfile.rs). Here it only becomes `Raw`: class, points, gems, gear. What the app makes
//! of it is in ownbuild.rs.
//!
//! - Only on this PC: nothing is sent, nothing asked on the internet. A link is not opened.
//! - The code also carries a hash of the author's account, notes and settings: those parts are skipped while reading
//!   and never kept (`SKIP`). Texts and links another author put into a `.build` file are not taken over either.
//! - Broken or huge input ends in a `Problem`, never in a panic: at most 200 KB of code, 4 MB unpacked (stopped while
//!   unpacking), 60 000 elements, 64 deep, no DOCTYPE or ENTITY.
//! - The limits and rules are loyd.gg's (`/poe2/build-import`, js/poe2-pob.js), so both read a code the same way.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::io::Read;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The longest code or file taken (characters) and the most it may unpack to.
pub const MAX_CODE: usize = 200_000;
pub const MAX_XML: usize = 4 * 1024 * 1024;
const MAX_ELEMENTS: usize = 60_000;
const MAX_DEPTH: usize = 64;
/// More points than any character can have: not a build.
const MAX_POINTS: usize = 400;
const MAX_STAGES: usize = 40;
const MAX_GROUPS: usize = 60;
const MAX_GEAR: usize = 60;

/// Why a text is not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    Empty,
    /// A link instead of the code: never opened.
    Link,
    TooBig,
    Broken,
    /// DOCTYPE, ENTITY …
    Unsafe,
    /// A build of Path of Exile 1.
    PoE1,
    NotABuild,
    /// No class can be told, or neither points nor gems.
    NothingInIt,
}

impl Problem {
    pub const ALL: [Problem; 8] = [Problem::Empty, Problem::Link, Problem::TooBig, Problem::Broken, Problem::Unsafe, Problem::PoE1, Problem::NotABuild, Problem::NothingInIt];

    /// One sentence for the player.
    pub fn words(self, lang: &str) -> &'static str {
        let w: [&str; 3] = match self {
            Problem::Empty => ["Füge zuerst deinen Build-Code ein.", "Paste your build code first.", "Colle d’abord ton code de build."],
            Problem::Link => ["Das ist ein Link. Ich brauche den Code selbst.", "That is a link. I need the code itself.", "C’est un lien. Il me faut le code lui-même."],
            Problem::TooBig => ["Der Code ist zu groß, ich habe ihn nicht gelesen.", "The code is too large, I did not read it.", "Le code est trop grand, je ne l’ai pas lu."],
            Problem::Broken => ["Der Code ist unvollständig. Kopiere ihn bitte noch einmal ganz.", "The code is incomplete. Please copy all of it again.", "Le code est incomplet. Copie-le encore une fois en entier."],
            Problem::Unsafe => ["Diesen Code lese ich zur Sicherheit nicht.", "To be safe, I do not read this code.", "Par sécurité, je ne lis pas ce code."],
            Problem::PoE1 => ["Das ist ein Build für Path of Exile 1.", "This is a build for Path of Exile 1.", "C’est un build pour Path of Exile 1."],
            Problem::NotABuild => ["Darin finde ich keinen Path-of-Exile-2-Build.", "I find no Path of Exile 2 build in it.", "Je n’y trouve pas de build Path of Exile 2."],
            Problem::NothingInIt => ["In diesem Build stehen keine Punkte und keine Gemmen.", "This build has no points and no gems.", "Ce build n’a ni points ni gemmes."],
        };
        match lang { "en" => w[1], "fr" => w[2], _ => w[0] }
    }
}

/// What a text says, cleaned – nothing of who made it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Raw {
    /// From a `.build` file: its order and levels are the author's.
    pub file: bool,
    /// English names ("Witch", "Infernalist"); empty when not said.
    pub class: String,
    pub asc: String,
    pub level: u32,
    pub stages: Vec<Stage>,
    /// The stage the author had open.
    pub active: usize,
    pub sections: Vec<Section>,
    pub gear: Vec<Gear>,
}

/// One state of the passive tree ("Level 30").
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stage {
    pub title: String,
    /// "1_0"; empty: today's.
    pub version: String,
    pub class_id: String,
    /// Numbers as in passivbaum.json, the Ascendancy's too.
    pub points: Vec<u32>,
    /// Points only for weapon set 1, 2 or 3 (the third: Master-at-Arms).
    pub sets: [Vec<u32>; 3],
    /// Attribute points: Strength, Dexterity, Intelligence.
    pub attr: [Vec<u32>; 3],
    /// Points a `.build` file gives back later (its level span ends).
    pub given_back: u32,
}

/// The gems at one time.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Section {
    pub title: String,
    /// From this level (a `.build` file says it).
    pub from: Option<u32>,
    pub active: bool,
    pub groups: Vec<Vec<RawGem>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RawGem {
    pub name: String,
    /// The game's id ("Metadata/Items/Gems/SkillGemArc").
    pub id: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gear {
    pub slot: String,
    /// "UNIQUE", "RARE" …
    pub rarity: String,
    /// A unique's or rare's name.
    pub name: String,
    pub base: String,
}

/// A pasted text read: a code, loyd.gg's own share link (the code stands in it), or a `.build` file.
pub fn read(text: &str) -> Result<Raw, Problem> {
    let t = text.trim().trim_start_matches('\u{feff}').trim();
    if t.is_empty() {
        return Err(Problem::Empty);
    }
    if t.len() > MAX_CODE {
        return Err(Problem::TooBig);
    }
    if t.starts_with('{') {
        return read_file(t);
    }
    // loyd.gg's share link carries the whole code after "#b=": read here, nothing is opened.
    let t = match t.split_once("#b=") {
        Some((site, code)) if site.is_empty() || site.starts_with("https://loyd.gg/") => code,
        _ => t,
    };
    let low = t.get(..12.min(t.len())).unwrap_or("").to_ascii_lowercase();
    // A code has neither ":" nor "." – an address does.
    if low.starts_with("http:") || low.starts_with("https:") || low.starts_with("www.") || (t.len() < 200 && t.contains('.') && t.contains('/')) {
        return Err(Problem::Link);
    }
    read_xml(&unpack(t)?)
}

/// base64 (both alphabets, spaces and line breaks ignored).
fn base64(t: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(t.len() / 4 * 3 + 3);
    let (mut acc, mut bits, mut n, mut end) = (0u32, 0u32, 0usize, false);
    for c in t.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => {
                end = true;
                continue;
            }
            c if c.is_ascii_whitespace() => continue,
            _ => return None,
        };
        if end {
            return None;
        }
        acc = (acc << 6 | v as u32) & 0xff_ffff;
        bits += 6;
        n += 1;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    (n > 0 && n % 4 != 1).then_some(out)
}

/// A code's XML. Unpacking stops at `MAX_XML` (a small code can unpack to gigabytes).
fn unpack(code: &str) -> Result<String, Problem> {
    let bytes = base64(code.trim_matches('?')).ok_or(Problem::Broken)?;
    let mut out = Vec::new();
    flate2::read::ZlibDecoder::new(&bytes[..]).take(MAX_XML as u64 + 1).read_to_end(&mut out).map_err(|_| Problem::Broken)?;
    if out.len() > MAX_XML {
        return Err(Problem::TooBig);
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

/// Parts never kept: the account's hash, the author's notes, other players, the calculator's settings.
const SKIP: [&str; 7] = ["Import", "Notes", "Party", "Config", "Calcs", "TreeView", "PlayerStat"];

#[derive(Default)]
struct Elem {
    tag: String,
    attrs: Vec<(String, String)>,
    kids: Vec<usize>,
    text: String,
}

/// A small XML document (elements in one list, the first is the root).
struct Doc(Vec<Elem>);

/// The five XML names and numbers; anything else stays as it is.
fn plain_text(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        // An entity is short: no search through the whole text for its end.
        let end = rest.bytes().take(12).position(|b| b == b';');
        let c = end.and_then(|e| match &rest[1..e] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            x => x.strip_prefix('#').and_then(|n| match n.strip_prefix(['x', 'X']) {
                Some(h) => u32::from_str_radix(h, 16).ok(),
                None => n.parse().ok(),
            }).and_then(char::from_u32),
        });
        match (c, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn name_end(s: &str) -> usize {
    s.bytes().position(|b| !(b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b':'))).unwrap_or(s.len())
}

fn attributes(mut s: &str) -> Result<Vec<(String, String)>, Problem> {
    let mut out = Vec::new();
    loop {
        s = s.trim_start();
        if s.is_empty() {
            return Ok(out);
        }
        let n = name_end(s);
        if n == 0 {
            return Err(Problem::Broken);
        }
        let name = &s[..n];
        s = s[n..].trim_start().strip_prefix('=').ok_or(Problem::Broken)?.trim_start();
        let q = s.chars().next().filter(|c| matches!(c, '"' | '\'')).ok_or(Problem::Broken)?;
        let end = s[1..].find(q).ok_or(Problem::Broken)?;
        out.push((name.to_string(), plain_text(&s[1..1 + end])));
        s = &s[end + 2..];
    }
}

impl Doc {
    /// One pass, no recursion, nothing from outside.
    fn parse(x: &str) -> Result<Doc, Problem> {
        let mut list: Vec<Elem> = vec![Elem::default()];
        // The open elements: their place in the list, or None inside a skipped part.
        let mut open: Vec<(String, Option<usize>)> = vec![(String::new(), Some(0))];
        let (mut i, mut count) = (0usize, 0usize);
        while i < x.len() {
            let lt = x[i..].find('<').map_or(x.len(), |p| i + p);
            if let Some(Some(at)) = open.last().map(|o| o.1) {
                // Only an item's text is used; white space between elements is not kept.
                if lt > i && !x[i..lt].trim().is_empty() {
                    list[at].text.push_str(&plain_text(&x[i..lt]));
                }
            }
            if lt == x.len() {
                break;
            }
            let rest = &x[lt..];
            let after = |start: usize, end: &str| rest[start..].find(end).map(|p| lt + start + p + end.len()).ok_or(Problem::Broken);
            if rest.starts_with("<!--") {
                i = after(4, "-->")?;
                continue;
            }
            if rest.starts_with("<?") {
                i = after(2, "?>")?;
                continue;
            }
            if rest.starts_with("<![CDATA[") {
                let end = after(9, "]]>")?;
                if let Some(Some(at)) = open.last().map(|o| o.1) {
                    list[at].text.push_str(&x[lt + 9..end - 3]);
                }
                i = end;
                continue;
            }
            if rest.starts_with("<!") {
                return Err(Problem::Unsafe);
            }
            // The tag's end: a ">" outside quotes.
            let mut quote = None;
            let gt = rest.bytes().enumerate().skip(1).find_map(|(p, b)| match quote {
                Some(q) => {
                    if b == q {
                        quote = None;
                    }
                    None
                }
                None if b == b'"' || b == b'\'' => {
                    quote = Some(b);
                    None
                }
                None => (b == b'>' || b == b'<').then_some((p, b)),
            });
            let Some((gt, b'>')) = gt else { return Err(Problem::Broken) };
            let inner = &rest[1..gt];
            i = lt + gt + 1;
            if let Some(tag) = inner.strip_prefix('/') {
                if open.len() < 2 || open.pop().is_none_or(|(t, _)| t != tag.trim()) {
                    return Err(Problem::Broken);
                }
                continue;
            }
            let (body, single) = inner.strip_suffix('/').map_or((inner, false), |b| (b, true));
            let n = name_end(body);
            if n == 0 {
                return Err(Problem::Broken);
            }
            count += 1;
            if count > MAX_ELEMENTS {
                return Err(Problem::TooBig);
            }
            let tag = &body[..n];
            let attrs = attributes(&body[n..])?;
            let parent = open.last().and_then(|o| o.1);
            let at = parent.filter(|_| !SKIP.contains(&tag)).map(|p| {
                list.push(Elem { tag: tag.to_string(), attrs, ..Default::default() });
                let at = list.len() - 1;
                list[p].kids.push(at);
                at
            });
            if !single {
                open.push((tag.to_string(), at));
                if open.len() > MAX_DEPTH {
                    return Err(Problem::Broken);
                }
            }
        }
        if open.len() != 1 {
            return Err(Problem::Broken);
        }
        Ok(Doc(list))
    }

    fn attr(&self, e: usize, k: &str) -> &str {
        self.0[e].attrs.iter().find(|(n, _)| n == k).map_or("", |(_, v)| v.as_str())
    }

    fn all<'a>(&'a self, e: usize, tag: &'a str) -> impl Iterator<Item = usize> + 'a {
        self.0[e].kids.iter().copied().filter(move |k| self.0[*k].tag == tag)
    }

    fn first(&self, e: usize, tag: &str) -> Option<usize> {
        self.0[e].kids.iter().copied().find(|k| self.0[*k].tag == tag)
    }
}

/// A short text: no control characters, at most 80 letters.
/// A title without PoB2's colour codes ("^1", "^xFF9900").
fn title(s: &str) -> String {
    let mut out = String::new();
    let mut parts = s.split('^');
    out.push_str(parts.next().unwrap_or(""));
    for p in parts {
        let hex = p.strip_prefix('x').filter(|h| h.len() >= 6 && h.as_bytes()[..6].iter().all(u8::is_ascii_hexdigit));
        out.push_str(match hex {
            Some(h) => &h[6..],
            None if p.starts_with(|c: char| c.is_ascii_digit()) => &p[1..],
            None => p,
        });
    }
    short(&out)
}

fn short(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(80).collect::<String>().trim().to_string()
}

fn numbers(s: &str) -> Vec<u32> {
    s.split(',').filter_map(|x| x.trim().parse().ok()).take(MAX_POINTS + 1).collect()
}

fn read_xml(xml: &str) -> Result<Raw, Problem> {
    let d = Doc::parse(xml)?;
    let root = *d.0[0].kids.first().ok_or(Problem::NotABuild)?;
    match d.0[root].tag.as_str() {
        "PathOfBuilding2" => {}
        "PathOfBuilding" => return Err(Problem::PoE1),
        _ => return Err(Problem::NotABuild),
    }
    let mut raw = Raw::default();
    if let Some(b) = d.first(root, "Build") {
        raw.class = short(d.attr(b, "className"));
        raw.asc = Some(short(d.attr(b, "ascendClassName"))).filter(|a| !["none", "nil"].contains(&a.to_lowercase().as_str())).unwrap_or_default();
        raw.level = d.attr(b, "level").parse().unwrap_or(0).min(100);
    }
    let mut jewels: Vec<Vec<String>> = Vec::new();
    if let Some(t) = d.first(root, "Tree") {
        for s in d.all(t, "Spec").take(MAX_STAGES) {
            let list = |e: Option<usize>, k: &str| e.map(|e| numbers(d.attr(e, k))).unwrap_or_default();
            let a = d.first(s, "Overrides").and_then(|o| d.first(o, "AttributeOverride"));
            let st = Stage {
                title: title(d.attr(s, "title")),
                version: short(d.attr(s, "treeVersion")),
                class_id: short(d.attr(s, "classId")),
                points: numbers(d.attr(s, "nodes")),
                sets: ["WeaponSet1", "WeaponSet2", "WeaponSet3"].map(|w| list(d.first(s, w), "nodes")),
                attr: [list(a, "strNodes"), list(a, "dexNodes"), list(a, "intNodes")],
                given_back: 0,
            };
            if st.points.len() > MAX_POINTS {
                return Err(Problem::TooBig);
            }
            raw.stages.push(st);
            jewels.push(d.first(s, "Sockets").map(|x| d.all(x, "Socket").map(|j| d.attr(j, "itemId").to_string()).filter(|i| !i.is_empty() && i != "0").collect()).unwrap_or_default());
        }
        raw.active = (d.attr(t, "activeSpec").parse::<usize>().unwrap_or(1).max(1) - 1).min(raw.stages.len().saturating_sub(1));
    }
    if let Some(sk) = d.first(root, "Skills") {
        let sets: Vec<usize> = d.all(sk, "SkillSet").take(MAX_STAGES).collect();
        // Older codes list the skills without a set.
        let (sets, old) = if sets.is_empty() { (vec![sk], true) } else { (sets, false) };
        let open = sets.iter().position(|s| !old && d.attr(*s, "id") == d.attr(sk, "activeSkillSet")).unwrap_or(0);
        for (i, s) in sets.into_iter().enumerate() {
            let on = |e: usize| d.attr(e, "enabled") != "false" && d.attr(e, "removed") != "true";
            let groups = d
                .all(s, "Skill")
                // A skill an item or the tree grants (`source`) is no gem to buy.
                .filter(|g| on(*g) && d.attr(*g, "source").is_empty())
                .take(MAX_GROUPS)
                .map(|g| d.all(g, "Gem").filter(|x| on(*x)).take(12).map(|x| RawGem { name: short(d.attr(x, "nameSpec")), id: d.attr(x, "gemId").chars().take(120).collect() }).filter(|x| !x.name.is_empty() || !x.id.is_empty()).collect::<Vec<_>>())
                .filter(|g| !g.is_empty())
                .collect();
            raw.sections.push(Section { title: if old { String::new() } else { title(d.attr(s, "title")) }, from: None, active: i == open, groups });
        }
    }
    if let Some(it) = d.first(root, "Items") {
        let items: std::collections::HashMap<&str, usize> = d.all(it, "Item").map(|i| (d.attr(i, "id"), i)).collect();
        let sets: Vec<usize> = d.all(it, "ItemSet").collect();
        let set = sets.iter().copied().find(|s| d.attr(*s, "id") == d.attr(it, "activeItemSet")).or(sets.first().copied()).unwrap_or(it);
        let worn = d.all(set, "Slot").map(|s| (short(d.attr(s, "name")), d.attr(s, "itemId").to_string()));
        let inner = jewels.get(raw.active).cloned().unwrap_or_default().into_iter().map(|i| ("Jewel".to_string(), i));
        raw.gear = worn.chain(inner).filter_map(|(slot, id)| Some(gear(slot, &d.0[*items.get(id.as_str())?].text))).take(MAX_GEAR).collect();
    }
    checked(raw)
}

/// An item's text as the game copies it: rarity, name, base. Nothing else is needed.
fn gear(slot: String, text: &str) -> Gear {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let rarity = lines.by_ref().find_map(|l| l.strip_prefix("Rarity:")).unwrap_or("").trim().to_uppercase();
    let (a, b) = (lines.next().unwrap_or(""), lines.next().unwrap_or(""));
    match rarity.as_str() {
        "UNIQUE" | "RARE" => Gear { slot, rarity, name: short(a), base: short(b) },
        _ => Gear { slot, rarity: short(&rarity), name: String::new(), base: short(a) },
    }
}

/// A `level_interval`: a number, [from] or [from, to].
fn span(v: &Value) -> (u32, u32) {
    let n = |x: Option<&Value>| x.and_then(Value::as_u64).map(|n| n.min(100) as u32);
    match v {
        Value::Array(a) => (n(a.first()).unwrap_or(1).max(1), n(a.get(1)).unwrap_or(100)),
        x => (n(Some(x)).unwrap_or(1).max(1), 100),
    }
}

/// The text of a `.build` file (GGG's "Build File Format", version 1).
fn read_file(text: &str) -> Result<Raw, Problem> {
    let v: Value = serde_json::from_str(text).map_err(|_| Problem::Broken)?;
    if !["passives", "skills", "ascendancy"].iter().any(|k| !v[k].is_null()) {
        return Err(Problem::NotABuild);
    }
    let id_of = |x: &Value| x.as_str().or_else(|| x["id"].as_str()).unwrap_or("").chars().take(120).collect::<String>();
    let mut raw = Raw { file: true, ..Default::default() };
    if let Some(a) = v["ascendancy"].as_str() {
        raw.asc = super::buildfile::asc_en_of(a).unwrap_or_default().to_string();
        // "Witch1": the class is in the name.
        raw.class = short(a.trim_end_matches(|c: char| c.is_ascii_digit() || c.is_ascii_lowercase() && a.ends_with(c) && a.chars().rev().nth(1).is_some_and(|d| d.is_ascii_digit())));
    }
    let mut st = Stage::default();
    for p in v["passives"].as_array().into_iter().flatten().take(MAX_POINTS + 1) {
        let id = id_of(p);
        if p.get("level_interval").is_some_and(|i| span(i).1 < 100) {
            st.given_back += 1;
            continue;
        }
        // An id the tree does not know: 0, counted as unknown later.
        let n = super::buildfile::point_of(&id).unwrap_or(0);
        st.points.push(n);
        match p.get("weapon_set").and_then(Value::as_u64) {
            Some(w @ 1..=3) => st.sets[w as usize - 1].push(n),
            _ => {}
        }
    }
    if st.points.len() > MAX_POINTS {
        return Err(Problem::TooBig);
    }
    if !st.points.is_empty() {
        raw.stages.push(st);
    }
    // Each skill with its levels → what is socketed from each level on.
    type Timed = (RawGem, u32, u32);
    let gem = |x: &Value| -> Timed {
        let (a, b) = x.get("level_interval").map_or((1, 100), span);
        (RawGem { name: String::new(), id: id_of(x) }, a, b)
    };
    let skills: Vec<(Timed, Vec<Timed>)> = v["skills"].as_array().into_iter().flatten().take(MAX_GROUPS * 4).map(|s| (gem(s), s["support_skills"].as_array().into_iter().flatten().take(12).map(gem).collect())).collect();
    let mut at: Vec<u32> = skills.iter().flat_map(|(s, u)| std::iter::once(s).chain(u)).flat_map(|(_, a, b)| [*a, b + 1]).filter(|l| *l <= 100).collect();
    at.sort_unstable();
    at.dedup();
    for from in at {
        let now = |t: &Timed| t.1 <= from && from <= t.2;
        let groups: Vec<Vec<RawGem>> = skills.iter().filter(|(s, _)| now(s)).map(|(s, u)| std::iter::once(s).chain(u.iter().filter(|x| now(x))).map(|t| t.0.clone()).collect()).collect();
        raw.sections.push(Section { title: String::new(), from: Some(from), active: false, groups });
    }
    checked(raw)
}

fn checked(raw: Raw) -> Result<Raw, Problem> {
    let any = raw.stages.iter().any(|s| !s.points.is_empty()) || raw.sections.iter().any(|s| !s.groups.is_empty());
    if any { Ok(raw) } else { Err(Problem::NothingInIt) }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write;

    /// Our own codes, made from loyd.gg's starter builds (its scripts/poe2-pob-testcodes.mjs): no other player's.
    pub const CODES: [(&str, &str); 11] = [
        ("titan", include_str!("testdaten/buildcode/titan.txt")),
        ("hexe-wechsel", include_str!("testdaten/buildcode/hexe-wechsel.txt")),
        ("schatten-waffenset", include_str!("testdaten/buildcode/schatten-waffenset.txt")),
        ("zauberin-alt", include_str!("testdaten/buildcode/zauberin-alt.txt")),
        ("waldlaeuferin-staende", include_str!("testdaten/buildcode/waldlaeuferin-staende.txt")),
        ("klasse-huntress", include_str!("testdaten/buildcode/klasse-huntress.txt")),
        ("klasse-mercenary", include_str!("testdaten/buildcode/klasse-mercenary.txt")),
        ("klasse-monk", include_str!("testdaten/buildcode/klasse-monk.txt")),
        ("klasse-druid", include_str!("testdaten/buildcode/klasse-druid.txt")),
        ("klasse-duelist", include_str!("testdaten/buildcode/klasse-duelist.txt")),
        ("alt-0-5", include_str!("testdaten/buildcode/alt-0-5.txt")),
    ];

    pub fn code(name: &str) -> &'static str {
        CODES.iter().find(|(n, _)| *n == name).unwrap().1
    }

    /// XML → code, as the planner writes it.
    pub fn pack(xml: &str) -> String {
        const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        z.write_all(xml.as_bytes()).unwrap();
        let b = z.finish().unwrap();
        let mut out = String::new();
        for c in b.chunks(3) {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                out.push(if i <= c.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
            }
        }
        out
    }

    #[test]
    fn every_test_code_is_read() {
        for (n, c) in CODES {
            let r = read(c).unwrap_or_else(|p| panic!("{n}: {p:?}"));
            assert!(!r.file && !r.class.is_empty() && !r.asc.is_empty() && r.level == 90, "{n}");
            assert!(r.stages[r.active].points.len() > 40, "{n}: points");
            assert!(r.sections.iter().any(|s| s.active && s.groups.len() >= 3), "{n}: gems");
        }
        let r = read(code("waldlaeuferin-staende")).unwrap();
        assert_eq!(r.stages.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Level 30", "Level 60", "Level 90"]);
        assert_eq!(r.active, 2);
        let r = read(code("schatten-waffenset")).unwrap();
        assert_eq!((r.stages[0].sets[1].len(), r.stages[0].attr[1].len()), (2, 3));
        assert!(!r.sections[0].groups.iter().flatten().any(|g| g.name == "Parry"), "a skill an item grants is no gem");
        let r = read(code("titan")).unwrap();
        assert_eq!(r.gear.iter().map(|g| (g.slot.as_str(), g.rarity.as_str(), g.name.as_str())).collect::<Vec<_>>(), [("Helmet", "UNIQUE", "Blessed Bonds"), ("Ring 1", "RARE", "Doom Grasp"), ("Body Armour", "UNIQUE", "Demigod's Virtue")]);
        assert_eq!(read(code("alt-0-5")).unwrap().gear.iter().filter(|g| g.slot == "Jewel").count(), 1);
    }

    /// Built by hand the way PoB2 0.28.0 writes its file (its public source: Build, PassiveSpec, SkillsTab, ItemsTab
    /// `Save`; there are no PoE2 codes in it to test with) – with what our other codes do not have.
    #[test]
    fn a_file_as_path_of_building_writes_it_today() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
	<Build targetVersion="0_1" viewMode="TREE" level="92" className="Duelist" ascendClassName="Master at Arms" mainSocketGroup="1" characterLevelAutoMode="false">
		<Spectre id="Metadata/Monsters/Wolves/Wolf1"/>
		<PlayerStat stat="AverageHit" value="123.45"/>
		<Buffs buffList="" combatList="" curseList=""/>
	</Build>
	<Party destination="All" append="false" ShowAdvanceTools="false"/>
	<Tree activeSpec="2">
		<Spec title="^xE05030Level 30" treeVersion="1_0" classId="9" ascendClassId="0" classInternalId="9" ascendancyInternalId="" secondaryAscendClassId="nil" nodes="1,2" masteryEffects="">
			<URL>https://www.pathofexile.com/passive-skill-tree/AAAA</URL>
			<Sockets/>
			<Overrides><AttributeOverride strNodes="" dexNodes="" intNodes=""/></Overrides>
		</Spec>
		<Spec nodes="1,2,3,4,5,6,7" masteryEffects="" title="^2Level 90 {1}" treeVersion="1_0" classId="9" ascendClassId="1" classInternalId="9" ascendancyInternalId="Duelist1" secondaryAscendClassId="nil">
			<URL>https://www.pathofexile.com/passive-skill-tree/AAAA</URL>
			<WeaponSet1 nodes="4,5"/>
			<WeaponSet2 nodes="6"/>
			<WeaponSet3 nodes="7"/>
			<Sockets><Socket nodeId="3" itemId="2"/></Sockets>
			<Overrides><VariantOverride nodeId="5" effectId="77"/><AttributeOverride strNodes="1" dexNodes="2" intNodes=""><other id="9" dn="All"/></AttributeOverride></Overrides>
			<Notes><Note nodeId="1">Zeile 1
Zeile 2</Note></Notes>
		</Spec>
	</Tree>
	<Notes>^7Text &lt;von&gt; mir</Notes>
	<Skills activeSkillSet="2" defaultGemLevel="normalMaximum" defaultGemQuality="0" sortGemsByDPS="true" showSupportGemTypes="ALL" sortGemsByDPSField="CombinedDPS" showLegacyGems="false">
		<SkillSet id="1" title="^8Level 30"/>
		<SkillSet id="2" title="Level 90 {1}">
			<Skill enabled="true" includeInFullDPS="false" label="" set1="true" set2="false" set3="true" mainActiveSkill="1" mainActiveSkillCalcs="1">
				<Gem nameSpec="Boneshatter" skillId="BoneshatterPlayer" gemId="Metadata/Items/Gems/SkillGemBoneshatter" variantId="Boneshatter" level="20" quality="0" enabled="true" enableGlobal1="true" enableGlobal2="true" count="1" corrupted="false" corruptLevel="0" note="x">
					<StatSetIndex grantedEffect="BoneshatterPlayer" index="1"/>
				</Gem>
				<Gem nameSpec="Aus" skillId="A" gemId="B" enabled="false"/>
			</Skill>
			<Skill enabled="true" source="Item:1:Shield" slot="Weapon 2" removed="true" removedSource="Item:1:Shield"><Gem nameSpec="Raise Shield" gemId="C" enabled="true"/></Skill>
		</SkillSet>
	</Skills>
	<Calcs/>
	<Items activeItemSet="1" weaponSet="1" showStatDifferences="true">
		<Item id="1">
Rarity: RARE
Doom Edge
Broadsword
Implicits: 0
			<ModRange id="1" range="0.5"/>
		</Item>
		<Item id="2" variant="1">
Rarity: MAGIC
Ruby
		</Item>
		<ItemSet id="1" title="Level 90 {1}" weaponSet="1">
			<Slot name="Weapon 1" itemId="1" itemPbURL="" note="y"/>
			<Slot name="Weapon 1 Set 3" itemId="0" itemPbURL=""/>
			<SocketIdURL name="Jewel 3" nodeId="3" itemPbURL=""/>
			<RuneSlot slotName="Weapon 1 Rune #1" runeName="None"/>
		</ItemSet>
		<TradeSearchWeights><Stat label="Full DPS" stat="FullDPS" weightMult="1"/></TradeSearchWeights>
	</Items>
	<Config activeConfigSet="1"><ConfigSet id="1" title="Default"><Input name="enemyIsBoss" string="Pinnacle"/></ConfigSet></Config>
</PathOfBuilding2>"#;
        let r = read(&pack(xml)).unwrap();
        assert_eq!((r.class.as_str(), r.asc.as_str(), r.level, r.active), ("Duelist", "Master at Arms", 92, 1));
        assert_eq!(r.stages.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Level 30", "Level 90 {1}"]);
        let s = &r.stages[1];
        assert_eq!((s.points.len(), &s.sets), (7, &[vec![4, 5], vec![6], vec![7]]));
        assert_eq!(s.attr, [vec![1], vec![2], vec![]]);
        assert_eq!(r.sections.iter().map(|s| (s.title.as_str(), s.active)).collect::<Vec<_>>(), [("Level 30", false), ("Level 90 {1}", true)]);
        assert_eq!(r.sections[1].groups.iter().flatten().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Boneshatter"], "nothing off, nothing an item grants");
        assert_eq!(r.gear.iter().map(|g| (g.slot.as_str(), g.rarity.as_str(), g.name.as_str())).collect::<Vec<_>>(), [("Weapon 1", "RARE", "Doom Edge"), ("Jewel", "MAGIC", "")]);
        for (a, b) in [("a^b", "ab"), ("^", ""), ("^xzz", "xzz"), ("^^7ü", "ü"), ("^xFF990", "xFF990")] {
            assert_eq!(title(a), b, "{a}");
        }
    }

    /// Copied from a chat: line breaks, spaces, the other base64 alphabet, loyd.gg's share link.
    #[test]
    fn a_code_however_it_was_pasted() {
        let c = code("titan").trim();
        let want = read(c).unwrap();
        let lines: String = c.as_bytes().chunks(76).map(|l| format!("  {}\r\n", std::str::from_utf8(l).unwrap())).collect();
        for t in [lines, c.replace('-', "+").replace('_', "/"), c.trim_end_matches('=').to_string(), format!("https://loyd.gg/poe2/build-import#b={c}"), format!("https://loyd.gg/fr/poe2/build-import#b={c}"), format!("#b={c}")] {
            assert_eq!(read(&t).as_ref(), Ok(&want));
        }
    }

    /// The account's hash, notes and settings are in the code – and nowhere in what is kept.
    #[test]
    fn nothing_of_the_author_is_kept() {
        let xml = unpack(code("titan").trim()).unwrap();
        assert!(xml.contains("0123456789abcdef") && xml.contains("Private Notiz"), "the test code has them");
        for (n, c) in CODES {
            let kept = serde_json::to_string(&read(c).unwrap()).unwrap();
            for w in ["0123456789abcdef", "fedcba", "Private Notiz", "Pinnacle", "Hash"] {
                assert!(!kept.contains(w), "{n}: {w}");
            }
        }
        let file = r#"{"name":"Mein Build","author":"Jemand","link":"https://example.com","description":"Folge mir","ascendancy":"Witch1","passives":[{"id":"ailments38","additional_text":"example.com"}]}"#;
        let kept = serde_json::to_string(&read(file).unwrap()).unwrap();
        assert!(!["Jemand", "example", "Folge", "Mein Build"].iter().any(|w| kept.contains(w)), "{kept}");
    }

    #[test]
    fn broken_and_hostile_codes_end_in_a_problem() {
        let p = |t: &str| read(t).unwrap_err();
        assert_eq!(p("  \n "), Problem::Empty);
        assert_eq!(p("https://example.com/abcdef"), Problem::Link);
        assert_eq!(p("example.com/abcdef"), Problem::Link);
        assert_eq!(p("eJ!!$$"), Problem::Broken);
        assert_eq!(p("Grüße, hier mein Build \u{1F642}"), Problem::Broken);
        assert_eq!(p("AAAA"), Problem::Broken);
        assert_eq!(p(&"A".repeat(MAX_CODE + 1)), Problem::TooBig);
        assert_eq!(p(&pack("hallo welt")), Problem::NotABuild);
        assert_eq!(p(&pack("<PathOfBuilding><Build level=\"90\"/></PathOfBuilding>")), Problem::PoE1);
        assert_eq!(p(&pack("<!DOCTYPE lol [<!ENTITY a \"aa\">]><PathOfBuilding2/>")), Problem::Unsafe);
        assert_eq!(p(&pack("<PathOfBuilding2/>")), Problem::NothingInIt);
        assert_eq!(p(&pack(&format!("<PathOfBuilding2>{}{}</PathOfBuilding2>", "<a>".repeat(200), "</a>".repeat(200)))), Problem::Broken);
        assert_eq!(p(&pack(&format!("<PathOfBuilding2>{}</PathOfBuilding2>", "<a/>".repeat(MAX_ELEMENTS + 1)))), Problem::TooBig);
        assert_eq!(p(&pack(&format!("<PathOfBuilding2><Tree><Spec nodes=\"{}\"/></Tree></PathOfBuilding2>", "4,".repeat(5000)))), Problem::TooBig);
        for x in ["<PathOfBuilding2>", "<PathOfBuilding2></b>", "<PathOfBuilding2 a=\"1></PathOfBuilding2>", "<PathOfBuilding2 a></PathOfBuilding2>", "<PathOfBuilding2><", "<PathOfBuilding2><!--"] {
            assert_eq!(p(&pack(x)), Problem::Broken, "{x}");
        }
        assert_eq!(p("{\"a\":1}"), Problem::NotABuild);
        assert_eq!(p("{\"passives\":"), Problem::Broken);
        assert_eq!(p("{\"passives\":[]}"), Problem::NothingInIt);
        assert_eq!(p(&"{\"passives\":".repeat(5000)), Problem::Broken, "deep JSON");
        for l in ["de", "en", "fr"] {
            assert!(Problem::ALL.iter().all(|p| p.words(l).chars().count() <= 80), "{l}");
        }
    }

    /// 200 MB from a small code: stopped at 4 MB.
    #[test]
    fn a_zip_bomb_stops_early() {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        let mb = vec![b'A'; 1024 * 1024];
        for _ in 0..200 {
            z.write_all(&mb).unwrap();
        }
        let b = z.finish().unwrap();
        assert!(b.len() < 250_000);
        let mut out = Vec::new();
        let t = std::time::Instant::now();
        flate2::read::ZlibDecoder::new(&b[..]).take(MAX_XML as u64 + 1).read_to_end(&mut out).unwrap();
        assert_eq!(out.len(), MAX_XML + 1);
        assert!(t.elapsed().as_secs() < 2);
        assert_eq!(read(&pack(&format!("<PathOfBuilding2><Notes>{}</Notes></PathOfBuilding2>", "A".repeat(20 * 1024 * 1024)))), Err(Problem::TooBig));
    }

    /// Every code cut short and with changed characters, the XML too: always an answer, never a panic.
    #[test]
    fn damaged_input_never_panics() {
        let mut seed = 7u64;
        let mut rnd = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n.max(1)
        };
        for (_, c) in CODES {
            let c = c.trim();
            let xml = unpack(c).unwrap();
            for _ in 0..40 {
                let _ = read(&c[..rnd(c.len())]);
                let mut b = c.as_bytes().to_vec();
                let i = rnd(b.len());
                b[i] = b"A9-_=<"[rnd(6)];
                let _ = read(&String::from_utf8(b).unwrap());
                let mut x: Vec<char> = xml.chars().collect();
                for _ in 0..3 {
                    let i = rnd(x.len());
                    x[i] = ['<', '>', '"', '&', '/', 'ü', ';', ',', '9'][rnd(9)];
                }
                let x: String = x.into_iter().collect();
                let _ = read_xml(&x);
                let cut = x.char_indices().map(|(i, _)| i).nth(rnd(x.chars().count())).unwrap_or(0);
                let _ = read_xml(&x[..cut]);
            }
        }
    }
}
