//! 2.4.0 (groundwork, no surface yet): the player's own build as one of ours (`builds::Build`), so that "Nächster
//! Punkt", the gems, the Ascendancy, the tree and "Im Spiel anzeigen" show it without a line of their own.
//! `buildcode::read` reads the pasted text; `make` matches it with the game data and puts it in order.
//!
//! What a code does not have is never made up, and what is worked out here says so (`Own::notes`):
//! - The order of the points: a code only says which are taken. Here: always the nearest notable, keystone or jewel
//!   socket next. When the author left several trees named by level or act ("Level 30", "Level 60"), those first.
//!   A `.build` file has its own order: kept when it can be walked.
//! - From when a gem is used: when the game lets you use it, or the author's level.
//! - A tree from before 1.0: only points that are the same today. Unknown points and gems are counted, never guessed.
//!
//! Game data: passivbaum.json, aszendenz-baum.json, build-ids.json and `eigener-build.json` (every gem by its id;
//! made by src/loyd/eigener-build/make-daten.mjs).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::OnceLock;

use serde_json::Value;

use super::buildcode::{Gear, Raw, RawGem, Section, Stage};
use super::builds::{AscStep, Build, GemGroup, GemPlan, GemStep, Values};
use super::route::Text;

const DATA: &str = include_str!("../../../../src/data/poe2/eigener-build.json");
const BASES: &str = include_str!("../../../../src/data/poe2/filter-bases.json");
/// Own builds' slugs: "eigen-1a2b3c4d" (the same code: the same slug, so the ticks stay).
const SLUG: &str = "eigen-";

/// What the player may choose; empty: what fits best.
#[derive(Debug, Clone, Default)]
pub struct Choice {
    /// "witch" – needed only when the build does not say it (a `.build` file without an Ascendancy).
    pub class: Option<String>,
    /// Which of the author's trees (place in `Own::stages`).
    pub stage: Option<usize>,
}

/// Where the order of the points comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// Worked out here.
    Computed,
    /// The author's trees by level, in between worked out.
    Stages,
    /// The author's own (`.build` file).
    Author,
}

/// The build, and what to say about it.
#[derive(Debug, Clone)]
pub struct Own {
    pub build: Build,
    pub order: Order,
    /// The author's trees of this class, and the one used.
    pub stages: Vec<String>,
    pub stage: usize,
    /// Made for the passive tree before 1.0.
    pub old_tree: bool,
    /// Points the game no longer has or changed.
    pub unknown_points: usize,
    /// Points without a way from the start.
    pub loose_points: usize,
    /// Points an earlier tree takes and the last one gives back.
    pub given_back: usize,
    pub unknown_gems: Vec<String>,
    /// Points only for weapon set 1, 2 or 3.
    pub sets: BTreeMap<u32, u8>,
    pub gear: Vec<Gear>,
}

/// The class cannot be told: these are possible (none: all).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhichClass(pub Vec<&'static str>);

struct Gem {
    id: String,
    text: Text,
    from: u32,
    support: bool,
    spirit: bool,
    meta: bool,
    /// Granted by an item, the tree or the weapon: no gem to buy or cut.
    granted: bool,
    /// 0: a gem of its own, 1: granted by the tree, 2: by an item or the weapon.
    given: u8,
}

struct Data {
    gems: Vec<Gem>,
    by_id: HashMap<String, usize>,
    by_name: HashMap<(String, bool), usize>,
    old: HashSet<u32>,
    weapons: HashMap<String, String>,
}

fn text(de: String, en: String, fr: String) -> Text {
    Text(BTreeMap::from([("de".into(), de), ("en".into(), en), ("fr".into(), fr)]))
}

/// The game writes some ids with ".../Gem/…", some with ".../Gems/…"; both are real.
fn plain_id(id: &str) -> String {
    id.replace("/Gem/", "/Gems/")
}

fn data() -> &'static Data {
    static D: OnceLock<Data> = OnceLock::new();
    D.get_or_init(|| {
        let v: Value = serde_json::from_str(DATA).unwrap_or_default();
        let mut d = Data { gems: Vec::new(), by_id: HashMap::new(), by_name: HashMap::new(), old: v["alt"]["0_5"].as_array().into_iter().flatten().filter_map(|x| Some(x.as_u64()? as u32)).collect(), weapons: HashMap::new() };
        // A name with several ids (older data): the id that is the name, then a "SupportGem…" one.
        let rank = |id: &str, en: &str| -> u8 {
            let tail = id.rsplit('/').next().unwrap_or("");
            let word: String = en.chars().filter(char::is_ascii_alphanumeric).collect();
            if tail.trim_start_matches("SkillGem").trim_start_matches("SupportGem") == word { 0 } else if tail.starts_with("SupportGem") { 1 } else { 2 }
        };
        for (id, g) in v["gem"].as_object().into_iter().flatten() {
            let Some(en) = g[0].as_str().filter(|n| !n.is_empty() && !n.contains('{')) else { continue };
            let or_en = |i: usize| g[i].as_str().unwrap_or(en).to_string();
            let kind = g[4].as_str().unwrap_or("");
            let i = d.gems.len();
            d.gems.push(Gem { id: id.clone(), text: text(or_en(1), en.to_string(), or_en(2)), from: g[3].as_u64().unwrap_or(0) as u32, support: kind == "u", spirit: kind == "w", meta: g[5].as_u64() == Some(1), granted: g[6].as_u64().unwrap_or(0) > 0, given: g[6].as_u64().unwrap_or(0).min(2) as u8 });
            d.by_id.insert(plain_id(id), i);
            let key = (en.to_lowercase(), kind == "u");
            if d.by_name.get(&key).is_none_or(|j| rank(id, en) < rank(&d.gems[*j].id, en)) {
                d.by_name.insert(key, i);
            }
        }
        let b: Value = serde_json::from_str(BASES).unwrap_or_default();
        for (kind, l) in b["weapons"].as_object().into_iter().flatten() {
            d.weapons.extend(l.as_array().into_iter().flatten().filter_map(|x| Some((x.as_str()?.to_string(), kind.clone()))));
        }
        d
    })
}

/// A gem by its id, else by its name (also one it had before 1.0).
fn gem_of(g: &RawGem) -> Option<&'static Gem> {
    let d = data();
    if let Some(i) = d.by_id.get(&plain_id(&g.id)) {
        return Some(&d.gems[*i]);
    }
    let name = g.name.strip_suffix(" Support").unwrap_or(&g.name);
    let sup = [g.id.contains("Support") || name != g.name, !(g.id.contains("Support") || name != g.name)];
    let known = super::builds::game_names_of(name).unwrap_or_default();
    super::gems10::candidates(name).into_iter().chain(known).filter(|n| !n.is_empty()).find_map(|n| sup.iter().find_map(|s| d.by_name.get(&(n.to_lowercase(), *s)))).map(|i| &d.gems[*i])
}

/// A build made here.
pub fn is_own(slug: &str) -> bool {
    slug.starts_with(SLUG)
}

/// A skill the game's Build Planner takes from an own build: no meta gem ("currently not supported"), nothing granted.
pub fn for_file(t: &Text) -> bool {
    let d = data();
    t.get("en").and_then(|en| d.by_name.get(&(en.to_lowercase(), false))).is_none_or(|i| !d.gems[*i].meta && !d.gems[*i].granted)
}

/// 2.4.0: a gem by its English name – (a support?, 0: a gem of its own, 1: granted by the tree or Ascendancy, 2: by an item
/// or the weapon). `support`: looked for among the supports first. None: not known.
pub fn gem_kind(en: &str, support: bool) -> Option<(bool, u8)> {
    let d = data();
    super::gems10::candidates(en).into_iter().find_map(|n| [support, !support].iter().find_map(|s| d.by_name.get(&(n.to_lowercase(), *s)))).map(|i| (d.gems[*i].support, d.gems[*i].given))
}

/// The number in a title: (it is an act, the number) – "Level 30", "Akt 3", "60".
fn number_in(title: &str) -> Option<(bool, u32)> {
    let t = title.to_lowercase();
    let at = t.find(|c: char| c.is_ascii_digit())?;
    let n: u32 = t[at..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()?;
    let act = ["act", "akt"].iter().any(|w| t[..at].contains(w));
    // "0.5 Starter" or "1.0": a game version, no level.
    let version = t[at..].trim_start_matches(|c: char| c.is_ascii_digit()).strip_prefix(['.', '_']).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
    (n > 0 && !version && if act { n <= 10 } else { n <= 100 }).then_some((act, n))
}

/// About which level an act starts at (loyd.gg's own builds: their sections by act).
fn level_of(act: bool, n: u32) -> u32 {
    if !act {
        return n;
    }
    match n { 1 => 1, 2 => 16, 3 => 33, 4 => 46, 5 => 53, _ => 60 }
}

/// The levels of titles that all name one, each a different one; else None (they may be variants, not steps).
fn levels<'a>(titles: impl Iterator<Item = &'a str>) -> Option<Vec<u32>> {
    let l: Vec<u32> = titles.map(|t| number_in(t).map(|(a, n)| level_of(a, n))).collect::<Option<_>>()?;
    (l.iter().collect::<BTreeSet<_>>().len() == l.len()).then_some(l)
}

/// Takes the points of `set` into `way`: always the nearest big one next, only over points of the set, then the small
/// ones left – the rule of loyd.gg's js/poe2-buildweg.js (`reihenfolge`). Returns those without a connection.
fn walk(set: &BTreeSet<u32>, start: u32, way: &mut Vec<u32>, links: &dyn Fn(u32) -> Vec<u32>, big: &dyn Fn(u32) -> bool) -> BTreeSet<u32> {
    let mut have: BTreeSet<u32> = way.iter().copied().chain([start]).collect();
    let mut rest: BTreeSet<u32> = set.difference(&have).copied().collect();
    while !rest.is_empty() {
        // How far each open point is from what is taken, and over which point.
        let mut prev: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
        let mut q: VecDeque<(u32, u32)> = have.iter().map(|x| (*x, 0)).collect();
        while let Some((x, d)) = q.pop_front() {
            for y in links(x) {
                if rest.contains(&y) && !prev.contains_key(&y) {
                    prev.insert(y, (x, d + 1));
                    q.push_back((y, d + 1));
                }
            }
        }
        let Some(goal) = prev.iter().map(|(x, (_, d))| (!big(*x), *d, *x)).min().map(|(_, _, x)| x) else { break };
        let mut part = vec![goal];
        while let Some((p, _)) = part.last().and_then(|x| prev.get(x)).filter(|(p, _)| !have.contains(p)) {
            part.push(*p);
        }
        for x in part.into_iter().rev() {
            have.insert(x);
            rest.remove(&x);
            way.push(x);
        }
    }
    rest
}

/// How many points the way has cost at each of its points. The game (keyword "Weapon Set Passive Skill Points"): such
/// a point "can be allocated differently in each of your Weapon Set Passive Trees" – one point is one passive in every
/// set. So the first of set 1 and the first of set 2 are one point together.
fn cost(nodes: &mut [super::builds::Node], sets: &BTreeMap<u32, u8>) {
    let (mut both, mut of) = (0, [0u32; 3]);
    for n in nodes {
        match n.id.parse().ok().and_then(|id: u32| sets.get(&id)) {
            Some(s) => of[*s as usize - 1] += 1,
            None => both += 1,
        }
        n.point = both + of.iter().max().unwrap_or(&0);
    }
}

/// The points can be taken in just this order.
fn walkable(way: &[u32], start: u32, links: &dyn Fn(u32) -> Vec<u32>) -> bool {
    let mut have = HashSet::from([start]);
    way.iter().all(|x| {
        let ok = links(*x).iter().any(|y| have.contains(y));
        have.insert(*x);
        ok
    })
}

/// A stage's points, sorted out: the big tree, the Ascendancies, unknown ones.
#[derive(Default)]
struct Sorted {
    main: Vec<u32>,
    asc: Vec<u32>,
    unknown: BTreeSet<u32>,
    /// Of a `.build` file: ids it could not name.
    nameless: usize,
}

fn is_old(version: &str) -> bool {
    version.split('_').next().and_then(|m| m.parse::<u32>().ok()) == Some(0)
}

fn sorted(s: &Stage) -> Sorted {
    let tree = super::baum::get();
    let (old, mut out, mut seen) = (is_old(&s.version), Sorted::default(), HashSet::new());
    for &p in s.points.iter().chain(s.sets.iter().flatten()) {
        if p == 0 {
            out.nameless += 1;
            continue;
        }
        if !seen.insert(p) {
            continue;
        }
        let mut x = p;
        if old && data().old.contains(&p) {
            // Changed since: only when we know where it went.
            x = super::baum::moved(&p.to_string()).parse().unwrap_or(p);
            if x == p {
                out.unknown.insert(p);
                continue;
            }
        }
        // 2.4.0 (tree 1.0.1): the campaign's free rewards are no points – neither set nor "could not match".
        if tree.is_start(x) || tree.is_quest(x) || super::buildfile::is_asc_start(x) {
            continue;
        }
        if tree.knoten.contains_key(&x) {
            out.main.push(x);
        } else if tree.asc_of(x).is_some() || tree.choice_of(x).is_some() {
            out.asc.push(x);
        } else {
            out.unknown.insert(p);
        }
    }
    out
}

/// The Ascendancy (official English name): the circle most points are in, else what the build says.
fn ascendancy(raw: &Raw, points: &[u32]) -> Option<&'static str> {
    let tree = super::baum::get();
    let said = super::builds::ascendancy_en(&raw.asc).or_else(|| super::builds::official().iter().find(|(en, v)| !v.3 && super::baum::same_asc(en, &raw.asc)).map(|(en, _)| en.as_str()));
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for a in points.iter().filter_map(|x| tree.asc_of(*x)) {
        *count.entry(a).or_default() += 1;
    }
    let Some(most) = count.iter().max_by_key(|(_, n)| **n).map(|(a, _)| *a) else { return said };
    said.filter(|s| super::baum::same_asc(tree.asc_basis(s), most)).or_else(|| super::builds::official().keys().find(|en| super::baum::same_asc(en, most)).map(String::as_str))
}

/// The Ascendancy's steps, two points per trial. Returns them and how many points found no place.
fn asc_steps(asc: &str, points: &[u32], author: bool) -> (Vec<AscStep>, usize) {
    let tree = super::baum::get();
    let basis = tree.asc_basis(asc);
    let (start, circle) = super::buildfile::asc_circle(basis);
    let mut choices: HashMap<u32, &str> = HashMap::new();
    let mut set: Vec<u32> = Vec::new();
    for x in points {
        match tree.choice_of(*x) {
            Some((at, name)) => {
                choices.insert(at, name);
            }
            None => set.push(*x),
        }
    }
    let links = |x: u32| circle.get(&x).map(|p| p.links.clone()).unwrap_or_default();
    let big = |x: u32| circle.get(&x).is_some_and(|p| p.notable);
    let mut way: Vec<u32> = Vec::new();
    if author && walkable(&set, start, &links) {
        way = set.clone();
    } else {
        walk(&set.iter().copied().collect(), start, &mut way, &links, &big);
    }
    // Eight points – the ones that come with the Ascendancy cost none (buildfile::ASC_FREE).
    let free: Vec<u32> = super::buildfile::ASC_FREE.iter().filter_map(|id| super::buildfile::point_of(id)).collect();
    let mut spent = 0;
    way.retain(|x| {
        spent += !free.contains(x) as usize;
        spent <= super::buildfile::ASC_POINTS
    });
    // The point's place among the paid ones: two per trial.
    let paid = |i: usize| way[..i].iter().filter(|x| !free.contains(x)).count().min(super::buildfile::ASC_POINTS - 1);
    let step = |i: usize| {
        let x = way[i];
        let en = tree.asc_node(asc, Some(x), "").or_else(|| circle.get(&x).map(|p| p.name.as_str())).unwrap_or("").to_string();
        let same = text(en.clone(), en.clone(), en.clone());
        let choice = choices.get(&x).map(|c| tree.asc_text(c, &text(c.to_string(), c.to_string(), c.to_string())));
        AscStep { trial: paid(i) as u32 / 2 + 1, node: tree.asc_text(&en, &same), id: Some(x), icon: String::new(), choice, why: Text::default() }
    };
    // The big ones by name. The small ones between them go without a word – unless the app's own way there
    // (buildfile::asc_passives) would take another one than the author: then that one is a step too.
    let mut named: BTreeSet<usize> = (0..way.len()).filter(|i| big(way[*i])).collect();
    let internal = super::buildfile::asc_internal_en(asc).unwrap_or("");
    for _ in 0..way.len() {
        let steps: Vec<AscStep> = named.iter().map(|i| step(*i)).collect();
        let shown: Vec<Option<u32>> = super::buildfile::asc_passives(internal, &steps).iter().map(|id| super::buildfile::point_of(id)).collect();
        match (0..way.len()).find(|i| shown.get(*i) != Some(&Some(way[*i]))) {
            Some(i) => named.insert(i),
            None => break,
        };
    }
    (named.into_iter().map(step).collect(), set.len() - way.len().min(set.len()))
}

/// A gem's text, and its id told to the parts that cut gems and write the file.
fn take(g: &Gem, raw: &RawGem) -> Text {
    if !g.granted {
        // The id as the build writes it ("/Gem/" or "/Gems/"), when it is this gem's.
        let id = if plain_id(&raw.id) == plain_id(&g.id) { &raw.id } else { &g.id };
        super::builds::note_own_gem(g.text.get("en").unwrap_or(""), g.support, g.spirit, id);
    }
    g.text.clone()
}

/// The gems: by level what is socketed (`GemPlan`), and each new one once (`GemStep`).
fn gems(raw: &Raw, unknown: &mut BTreeSet<String>) -> (Vec<GemPlan>, Vec<GemStep>) {
    // The author's steps with their levels; variants without one: only the open one.
    let mut steps: Vec<(u32, &Section)> = if raw.file {
        raw.sections.iter().map(|s| (s.from.unwrap_or(1), s)).collect()
    } else {
        match levels(raw.sections.iter().map(|s| s.title.as_str())).filter(|l| l.len() > 1) {
            Some(l) => l.into_iter().zip(&raw.sections).collect(),
            None => raw.sections.iter().filter(|s| s.active).map(|s| (1, s)).collect(),
        }
    };
    steps.sort_by_key(|(l, _)| *l);
    if let Some(first) = steps.first_mut() {
        if !raw.file {
            first.0 = 1;
        }
    }
    // A `.build` file that names levels keeps them.
    let exact = raw.file && raw.sections.len() > 1;
    let mut plan: Vec<GemPlan> = Vec::new();
    for (i, (from, s)) in steps.iter().enumerate() {
        let end = steps.get(i + 1).map_or(101, |n| n.0);
        // Each group: its skill with the supports; further skills in it (into a meta gem) alone.
        type Set = Vec<(&'static Gem, Text)>;
        let mut groups: Vec<((&'static Gem, Text), Set)> = Vec::new();
        for g in &s.groups {
            let mut skills: Set = Vec::new();
            let mut supports: Set = Vec::new();
            for r in g {
                match gem_of(r) {
                    Some(x) if x.support => supports.push((x, take(x, r))),
                    Some(x) => skills.push((x, take(x, r))),
                    // The plain attack every weapon has: no gem.
                    None if ["weapon basic attack", "default attack"].contains(&r.name.to_lowercase().as_str()) => {}
                    None => {
                        unknown.insert(if r.name.is_empty() { "?".to_string() } else { r.name.clone() });
                    }
                }
            }
            let main = skills.iter().position(|(x, _)| !x.meta).unwrap_or(0);
            for (n, sk) in skills.into_iter().enumerate() {
                let own = if n == main { std::mem::take(&mut supports) } else { Vec::new() };
                groups.push((sk, own));
            }
        }
        let at = |g: &Gem| if exact { *from } else { g.from.max(*from) };
        let cuts: BTreeSet<u32> = groups.iter().flat_map(|((g, _), u)| std::iter::once(at(g)).chain(u.iter().map(|(x, _)| at(x).max(at(g))))).chain([*from]).filter(|l| *l < end).collect();
        for l in cuts {
            let now: Vec<GemGroup> = groups
                .iter()
                .filter(|((g, _), _)| at(g) <= l)
                .map(|((g, t), u)| GemGroup { gem: t.clone(), supports: u.iter().filter(|(x, _)| at(x) <= l).map(|(_, t)| t.clone()).collect(), spirit: g.spirit })
                .collect();
            if !now.is_empty() {
                plan.push(GemPlan { act: None, from: l, title: text(format!("Ab Stufe {l}"), format!("From level {l}"), format!("Dès le niveau {l}")), groups: now, main: false });
            }
        }
    }
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut out: Vec<GemStep> = Vec::new();
    let key = |t: &Text| t.get("en").unwrap_or("").to_string();
    for p in &plan {
        for g in &p.groups {
            let skill = data().by_name.get(&(key(&g.gem).to_lowercase(), false)).map(|i| &data().gems[*i]);
            if seen.insert((key(&g.gem), String::new())) && skill.is_none_or(|s| !s.granted) {
                out.push(GemStep { from: p.from, gem: g.gem.clone(), support: None, why: Text::default(), icon: String::new() });
            }
            for u in &g.supports {
                if seen.insert((key(&g.gem), key(u))) {
                    out.push(GemStep { from: p.from, gem: g.gem.clone(), support: Some(u.clone()), why: Text::default(), icon: String::new() });
                }
            }
        }
    }
    (plan, out)
}

/// FNV-1a: the same build, the same slug.
fn slug_of(raw: &Raw) -> String {
    let h = serde_json::to_string(raw).unwrap_or_default().bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    format!("{SLUG}{h:08x}")
}

/// The build as one of ours.
pub fn make(raw: &Raw, choice: &Choice) -> Result<Own, WhichClass> {
    let tree = super::baum::get();
    // The author's trees of the open one's class; another class is another build.
    let active = raw.stages.get(raw.active);
    let mut stages: Vec<&Stage> = raw.stages.iter().filter(|s| active.is_none_or(|a| a.class_id.is_empty() || s.class_id.is_empty() || a.class_id == s.class_id)).collect();
    let by_level = levels(stages.iter().map(|s| s.title.as_str())).filter(|l| l.len() > 1);
    if let Some(l) = &by_level {
        let mut both: Vec<(u32, &Stage)> = l.iter().copied().zip(stages).collect();
        both.sort_by_key(|(l, _)| *l);
        stages = both.into_iter().map(|(_, s)| s).collect();
    }
    let open = if by_level.is_some() { stages.len() - 1 } else { active.and_then(|a| stages.iter().position(|s| std::ptr::eq(*s, a))).unwrap_or(0) };
    let stage = choice.stage.filter(|s| *s < stages.len()).unwrap_or(open);
    let empty = Stage::default();
    let last = stages.get(stage).copied().unwrap_or(&empty);
    let s = sorted(last);

    // Class and Ascendancy.
    let asc = ascendancy(raw, &s.asc);
    let of_asc = asc.and_then(|a| super::builds::official().get(a)).map(|v| v.0.as_str());
    let cls = match super::builds::class_id(&raw.class).or_else(|| of_asc.and_then(super::builds::class_id)).or_else(|| choice.class.as_deref().and_then(super::builds::class_id)) {
        Some(c) => c,
        None => match tree.classes_at(&s.main)[..] {
            [c] => c,
            ref many => return Err(WhichClass(many.to_vec())),
        },
    };
    let asc = asc.filter(|_| of_asc == Some(cls));
    let start = tree.start_of(cls).ok_or(WhichClass(Vec::new()))?;

    // The points in order.
    let links = |x: u32| tree.links(x);
    let big = |x: u32| tree.is_big(x);
    let all: BTreeSet<u32> = s.main.iter().copied().collect();
    let sets: BTreeMap<u32, u8> = all.iter().filter_map(|x| match (0..3).filter(|n| last.sets[*n].contains(x)).collect::<Vec<_>>()[..] { [n] => Some((*x, n as u8 + 1)), _ => None }).collect();
    let mut way: Vec<u32> = Vec::new();
    let mut given_back = last.given_back as usize;
    let (order, loose) = if raw.file && walkable(&s.main, start, &links) {
        way = s.main.clone();
        (Order::Author, 0)
    } else {
        if by_level.is_some() {
            let mut back: BTreeSet<u32> = BTreeSet::new();
            for e in &stages[..stage] {
                let pts: BTreeSet<u32> = sorted(e).main.into_iter().collect();
                back.extend(pts.difference(&all));
                walk(&pts.iter().copied().filter(|x| all.contains(x) && !sets.contains_key(x)).collect(), start, &mut way, &links, &big);
            }
            given_back += back.len();
        }
        // The points of all weapon sets, then those of one – each set's own way, side by side: they share their points
        // (`cost`) –, then what hangs on them.
        walk(&all.iter().copied().filter(|x| !sets.contains_key(x)).collect(), start, &mut way, &links, &big);
        let own = [1, 2, 3].map(|n| {
            let mut w = way.clone();
            walk(&sets.iter().filter(|(_, s)| **s == n).map(|(x, _)| *x).collect(), start, &mut w, &links, &big);
            w.split_off(way.len())
        });
        for i in 0..own.iter().map(Vec::len).max().unwrap_or(0) {
            way.extend(own.iter().filter_map(|w| w.get(i)));
        }
        let loose = walk(&all, start, &mut way, &links, &big).len();
        (if by_level.is_some() && stage > 0 { Order::Stages } else { Order::Computed }, loose)
    };
    let (asc_steps, asc_loose) = asc.map_or((Vec::new(), s.asc.len()), |a| asc_steps(a, &s.asc, raw.file));

    let mut unknown_gems = BTreeSet::new();
    let (plan, gems) = gems(raw, &mut unknown_gems);
    let mut nodes = tree.own_nodes(cls, &way);
    cost(&mut nodes, &sets);
    let mut nodes = super::builds::choose_attributes(nodes, &gems, &[]);
    for n in &mut nodes {
        let id: u32 = n.id.parse().unwrap_or(0);
        // The attribute the author chose.
        if let Some(i) = (0..3).find(|i| last.attr[*i].contains(&id)).filter(|_| n.attr.is_some()) {
            let (key, de, en, fr) = [("str", "Stärke", "Strength", "Force"), ("dex", "Geschick", "Dexterity", "Dextérité"), ("int", "Intelligenz", "Intelligence", "Intelligence")][i];
            n.attr = Some(key.into());
            n.name = text(format!("Attribut: {de}"), format!("Attribute: {en}"), format!("Attribut : {fr}"));
            n.why = text(format!("+5 {de} wählen – so steht es in deinem Build"), format!("Pick +5 {en} – your build says so"), format!("Choisis +5 {fr} – c’est dans ton build"));
        }
        if let Some(w) = sets.get(&id) {
            n.set = *w;
            n.why = text(format!("Nur für Waffenset {w}"), format!("Only for weapon set {w}"), format!("Ensemble d’armes {w} seulement"));
        }
    }

    // The names: "Mein Build · Titan".
    let official = |en: &str| super::builds::official().get(en).map(|v| text(v.1.clone(), en.to_string(), v.2.clone()));
    let class_name = |l: &str| super::buildfile::class_name(cls, l).to_string();
    let who = asc.and_then(official).unwrap_or_else(|| text(class_name("de"), class_name("en"), class_name("fr")));
    let title = |l: &str, own: &str| format!("{own} · {}", who.get(l).unwrap_or(""));
    let mut values = Values::of_class(cls);
    let kinds: BTreeSet<&String> = raw.gear.iter().filter(|g| g.slot.starts_with("Weapon")).filter_map(|g| data().weapons.get(&g.base)).collect();
    if !kinds.is_empty() {
        values.weapons = kinds.into_iter().cloned().collect();
    }
    let build = Build {
        slug: slug_of(raw),
        title: text(title("de", "Mein Build"), title("en", "My build"), title("fr", "Mon build")),
        cls: cls.to_string(),
        asc: asc.and_then(official).unwrap_or_default(),
        points_total: nodes.last().map_or(0, |n| n.point),
        values,
        nodes,
        gems,
        plan,
        asc_steps,
        ..Default::default()
    };
    Ok(Own {
        build,
        order,
        stages: stages.iter().map(|s| s.title.clone()).collect(),
        stage,
        old_tree: is_old(&last.version),
        unknown_points: s.unknown.len() + s.nameless,
        loose_points: loose + asc_loose,
        given_back,
        unknown_gems: unknown_gems.into_iter().collect(),
        sets,
        gear: raw.gear.clone(),
    })
}

/// The most loyd.gg's page reads behind the `#`: characters, points.
const HASH_MAX: usize = 6000;
const HASH_POINTS: usize = 400;

/// 2.4.0: loyd.gg's tree page with this way (its format: EIGENER-WEG-FORMAT.md, version 1). The way stands behind the
/// `#`: no browser sends that part to the server. Before it nothing of the build. None: too long for the page.
pub fn tree_url_app(b: &Build, p: &super::builds::Progress, level: u32, lang: &str, node: Option<&str>) -> Option<String> {
    let prefix = match lang { "en" => "/en", "fr" => "/fr", _ => "" };
    let number = |s: &str| s.chars().all(|c| c.is_ascii_digit()) && (1..=6).contains(&s.len());
    let list = |set: u8| b.nodes.iter().filter(|n| (set == 0 || n.set == set) && number(&n.id)).map(|n| n.id.as_str()).collect::<Vec<_>>();
    let way = list(0);
    let next = b.next_nodes(p, level).first().map(|n| n.id.as_str());
    let have = next.and_then(|n| way.iter().position(|x| *x == n)).unwrap_or(way.len());
    // The Ascendancy: what is taken, from the front.
    let internal = super::buildfile::asc_internal(b);
    let asc = internal.map(|a| super::buildfile::asc_numbers(a, &b.asc_steps)).unwrap_or_default();
    let mut asc_have = 0;
    for (i, x) in asc.iter().enumerate() {
        let step = b.asc_steps.iter().position(|s| s.id.is_some_and(|n| n.to_string() == *x));
        let on = x.parse().ok().and_then(|n| super::buildfile::asc_game_id(b, n)).is_some_and(|id| p.asc_on.contains(&id));
        match step {
            _ if on => asc_have = i + 1,
            Some(s) if Build::asc_taken(p, s) => asc_have = i + 1,
            Some(_) => break,
            None => {}
        }
    }
    let slug: String = b.asc.get("en").unwrap_or("").to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-");
    let mut h = format!("weg=1&klasse={}", b.cls);
    let mut put = |k: &str, v: String| {
        if !v.is_empty() {
            h.push_str(&format!("&{k}={v}"));
        }
    };
    put("asz", slug);
    put("punkte", way.join("."));
    // In both lists: the point keeps its place and gets the set's colour. (The page knows no third set.)
    put("set1", list(1).join("."));
    put("set2", list(2).join("."));
    put("aszpunkte", asc.join("."));
    put("gesetzt", have.to_string());
    put("aszgesetzt", asc_have.to_string());
    put("ziel", node.filter(|n| number(n)).or(next).unwrap_or("").to_string());
    let points = way.len() + list(1).len() + list(2).len() + asc.len();
    (points > 0 && points <= HASH_POINTS && h.len() <= HASH_MAX).then(|| format!("{}{prefix}/poe2/passivbaum?app=1#{h}", super::builds::SITE))
}

impl Own {
    /// What the player should know, one short sentence each – above all that the order is ours.
    pub fn notes(&self, lang: &str) -> Vec<String> {
        let say = |de: String, en: String, fr: String| match lang { "en" => en, "fr" => fr, _ => de };
        let mut out = Vec::new();
        if self.build.nodes.len() > 1 {
            match self.order {
                Order::Author => {}
                Order::Computed => out.push(say("Die Reihenfolge habe ich berechnet, sie ist nicht vom Autor.".into(), "I worked out the order, it is not the author’s.".into(), "J’ai calculé l’ordre, il n’est pas de l’auteur.".into())),
                Order::Stages => out.push(say("Ich gehe nach den Stufen des Autors, dazwischen berechne ich.".into(), "I follow the author’s levels and work out the rest.".into(), "Je suis les niveaux de l’auteur et calcule le reste.".into())),
            }
        }
        if self.old_tree {
            out.push(say("Der Build ist von vor 1.0, manches kann fehlen.".into(), "This build is from before 1.0, parts may be missing.".into(), "Ce build date d’avant la 1.0, il peut manquer des choses.".into()));
        }
        if !self.sets.is_empty() {
            out.push(say("Punkte für ein Waffenset kommen zuletzt. Im Spiel gibt es sie aus Quests.".into(), "Weapon set points come last. The game gives them for quests.".into(), "Les points d’ensemble d’armes viennent en dernier. Le jeu les donne en quête.".into()));
        }
        match self.unknown_points + self.loose_points {
            0 => {}
            1 => out.push(say("1 Punkt konnte ich nicht zuordnen.".into(), "I could not match 1 point.".into(), "Je n’ai pas pu attribuer 1 point.".into())),
            n => out.push(say(format!("{n} Punkte konnte ich nicht zuordnen."), format!("I could not match {n} points."), format!("Je n’ai pas pu attribuer {n} points."))),
        }
        match self.unknown_gems.len() {
            0 => {}
            1 => out.push(say("1 Gemme kenne ich nicht.".into(), "I do not know 1 gem.".into(), "Je ne connais pas 1 gemme.".into())),
            n => out.push(say(format!("{n} Gemmen kenne ich nicht."), format!("I do not know {n} gems."), format!("Je ne connais pas {n} gemmes."))),
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::buildcode::tests::{CODES, code, pack};
    use super::super::{baum, buildcode, buildfile, builds};
    use super::*;
    use serde_json::json;

    fn own(name: &str) -> Own {
        make(&buildcode::read(code(name)).unwrap(), &Choice::default()).unwrap()
    }

    fn all() -> builds::Builds {
        builds::Builds::parse(builds::BUILT_IN, &serde_json::from_str(builds::BUILT_IN_FIELDS).unwrap()).unwrap()
    }

    fn ids(b: &Build) -> Vec<u32> {
        b.nodes.iter().map(|n| n.id.parse().unwrap()).collect()
    }

    /// Every class: each point of the code exactly once, each hanging on one before it, numbered 1, 2, 3 …
    #[test]
    fn a_code_becomes_a_way_that_can_be_walked() {
        for (n, c) in CODES {
            let raw = buildcode::read(c).unwrap();
            let o = make(&raw, &Choice::default()).unwrap();
            let way = ids(&o.build);
            assert!(way.len() > 40, "{n}: {}", way.len());
            assert!(baum::get().loose(&o.build.cls, &way).is_empty(), "{n}");
            assert_eq!(way.iter().collect::<BTreeSet<_>>().len(), way.len(), "{n}: twice");
            assert_eq!(o.build.nodes.iter().map(|n| n.point).collect::<Vec<_>>(), (1..=way.len() as u32).collect::<Vec<_>>(), "{n}");
            let s = sorted(&raw.stages[raw.active]);
            assert!(way.iter().all(|x| s.main.contains(x)), "{n}: nothing added");
            let asc: usize = s.asc.iter().filter(|x| baum::get().choice_of(**x).is_none()).count();
            assert!(way.len() + o.loose_points >= s.main.len() && way.len() + o.loose_points <= s.main.len() + asc, "{n}: every point used or counted");
            assert!(o.build.nodes.iter().all(|n| ["de", "en", "fr"].iter().all(|l| n.name.get(l).is_some_and(|t| !t.is_empty()))), "{n}: names");
            if !["alt-0-5", "zauberin-alt"].contains(&n) {
                assert_eq!((o.unknown_points, o.loose_points, o.old_tree), (0, 0, false), "{n}");
                assert!(o.unknown_gems.is_empty(), "{n}: {:?}", o.unknown_gems);
            }
        }
    }

    #[test]
    fn class_ascendancy_and_steps() {
        for (n, cls, asc) in [("titan", "warrior", "Titan"), ("klasse-huntress", "huntress", ""), ("schatten-waffenset", "shadow", "Infiltrator"), ("klasse-duelist", "duelist", ""), ("klasse-druid", "druid", "")] {
            let o = own(n);
            assert_eq!(o.build.cls, cls);
            let en = o.build.asc.get("en").unwrap();
            assert!(asc.is_empty() || en == asc, "{n}: {en}");
            assert!(!o.build.asc_steps.is_empty(), "{n}");
        }
        for (n, c) in CODES {
            let raw = buildcode::read(c).unwrap();
            let o = make(&raw, &Choice::default()).unwrap();
            let steps = &o.build.asc_steps;
            assert!(steps.windows(2).all(|w| w[0].trial <= w[1].trial) && steps.iter().all(|s| (1..=4).contains(&s.trial)), "{n}");
            // The file's Ascendancy points are the code's.
            let file: BTreeSet<u32> = buildfile::asc_way(&o.build).iter().filter_map(|i| buildfile::point_of(i)).collect();
            let want: BTreeSet<u32> = sorted(&raw.stages[raw.active]).asc.into_iter().filter(|x| baum::get().choice_of(*x).is_none()).collect();
            assert!(!file.is_empty() && file.is_subset(&want), "{n}: {file:?} {want:?}");
            assert!(file.len() == want.len() || o.loose_points > 0, "{n}: {file:?} {want:?}");
        }
    }

    /// "Level 30", "Level 60", "Level 90": the points of 30 come first, the last tree is the goal.
    #[test]
    fn several_trees_are_followed_in_order() {
        let raw = buildcode::read(code("waldlaeuferin-staende")).unwrap();
        let o = make(&raw, &Choice::default()).unwrap();
        assert_eq!((o.order, o.stage, o.stages.len()), (Order::Stages, 2, 3));
        let way = ids(&o.build);
        let of = |i: usize| -> BTreeSet<u32> { sorted(&raw.stages[i]).main.into_iter().collect() };
        let kept: BTreeSet<u32> = of(0).intersection(&of(2)).copied().collect();
        assert!(kept.len() > 10);
        assert_eq!(way[..kept.len()].iter().copied().collect::<BTreeSet<_>>(), kept);
        assert_eq!(way.iter().copied().collect::<BTreeSet<_>>(), of(2));
        // The player may stop at an earlier one.
        let early = make(&raw, &Choice { stage: Some(0), ..Default::default() }).unwrap();
        assert_eq!(ids(&early.build).into_iter().collect::<BTreeSet<_>>(), of(0));
        assert_eq!(early.order, Order::Computed);
        // Titles without levels may be variants: only the open one.
        let mut v = raw.clone();
        v.stages[0].title = "Budget".into();
        v.active = 1;
        let o = make(&v, &Choice::default()).unwrap();
        assert_eq!((o.order, o.stage), (Order::Computed, 1));
    }

    /// 2.4.0 (tree 1.0.1): Path of Building may list the campaign's free rewards – neither set nor „nicht zuordnen“.
    #[test]
    fn the_campaigns_rewards_change_nothing() {
        let raw = buildcode::read(code("titan")).unwrap();
        let (mut more, was) = (raw.clone(), make(&raw, &Choice::default()).unwrap());
        for s in &mut more.stages {
            s.points.extend([7753, 7855, 9654, 14354]);
        }
        assert!([7753, 7855, 9654, 14354].iter().all(|x| baum::get().is_quest(*x)));
        let now = make(&more, &Choice::default()).unwrap();
        assert_eq!(ids(&now.build), ids(&was.build));
        assert_eq!((now.unknown_points, now.loose_points, now.build.points_total), (was.unknown_points, was.loose_points, was.build.points_total));
    }

    #[test]
    fn numbers_in_titles() {
        for (t, want) in [("Level 30", Some((false, 30))), ("60", Some((false, 60))), ("Akt 3", Some((true, 3))), ("ACT 2 – Vaal", Some((true, 2))), ("0.5 Starter", None), ("1.0", None), ("1_0 Budget", None), ("Endgame", None), ("999", None), ("", None), ("Stufe 1–30", Some((false, 1)))] {
            assert_eq!(number_in(t), want, "{t}");
        }
        assert_eq!(levels(["Level 60", "Act 1"].into_iter()), Some(vec![60, 1]));
        assert_eq!(levels(["Level 60", "60 budget"].into_iter()), None);
    }

    /// The set points come after the others and say so; the author's attributes are kept.
    #[test]
    fn weapon_sets_and_attributes() {
        let raw = buildcode::read(code("schatten-waffenset")).unwrap();
        let o = make(&raw, &Choice::default()).unwrap();
        let of = [0, 1].map(|i| raw.stages[0].sets[i].len());
        assert_eq!(o.sets.len(), of[0] + of[1]);
        assert!(!o.sets.is_empty());
        assert!(o.notes("de").iter().any(|n| n.contains("Waffenset")) && !own("titan").notes("de").iter().any(|n| n.contains("Waffenset")));
        // One point is one passive in every set.
        let b = &o.build;
        assert_eq!(b.points_total as usize, b.nodes.len() - of[0].min(of[1]));
        assert!(b.nodes.windows(2).all(|w| w[1].point == w[0].point || w[1].point == w[0].point + 1));
        // The game's own file says which set, and only there.
        let file = buildfile::build_json(b, "de");
        let said = file["passives"].as_array().unwrap().iter().filter(|p| p["weapon_set"].is_u64()).count();
        assert_eq!(said, o.sets.len());
        for n in &o.build.nodes {
            let id: u32 = n.id.parse().unwrap();
            if let Some(s) = o.sets.get(&id) {
                assert_eq!(n.why.get("de"), Some(format!("Nur für Waffenset {s}").as_str()));
            } else if raw.stages[0].attr[1].contains(&id) {
                assert_eq!((n.attr.as_deref(), n.name.get("fr")), (Some("dex"), Some("Attribut : Dextérité")));
            }
        }
        assert!(o.build.nodes.iter().filter(|n| n.attr.as_deref() == Some("dex")).count() >= raw.stages[0].attr[1].len());
    }

    /// Three sets (Master-at-Arms), each its own points: numbered side by side, the first of each is one point.
    #[test]
    fn three_weapon_sets_share_their_points() {
        let mut raw = buildcode::read(code("titan")).unwrap();
        raw.stages.truncate(1);
        raw.active = 0;
        let whole = make(&raw, &Choice::default()).unwrap();
        // The last points of the way that nothing hangs on: free to move into a set.
        let (way, cls) = (ids(&whole.build), whole.build.cls.clone());
        let ends: Vec<u32> = way.iter().copied().filter(|x| baum::get().loose(&cls, &way.iter().copied().filter(|y| y != x).collect::<Vec<_>>()).is_empty()).take(4).collect();
        assert_eq!(ends.len(), 4);
        raw.stages[0].points.retain(|x| !ends.contains(x));
        raw.stages[0].sets = [vec![ends[0], ends[1]], vec![ends[2]], vec![ends[3]]];
        let o = make(&raw, &Choice::default()).unwrap();
        assert_eq!((o.build.nodes.len(), o.build.points_total as usize), (way.len(), way.len() - 2));
        assert_eq!((o.unknown_points, o.loose_points), (0, 0));
        let last: Vec<(u8, u32)> = o.build.nodes[way.len() - 4..].iter().map(|n| (n.set, n.point)).collect();
        let t = way.len() as u32 - 2;
        assert_eq!(last, [(1, t - 1), (2, t - 1), (3, t - 1), (1, t)]);
        assert_eq!(o.build.nodes[way.len() - 2].why.get("de"), Some("Nur für Waffenset 3"));
        // A point in two sets of three belongs to no single one.
        raw.stages[0].sets[1].push(ends[3]);
        assert_eq!(make(&raw, &Choice::default()).unwrap().sets.get(&ends[3]), None);
    }

    /// loyd.gg's page (EIGENER-WEG-FORMAT.md): its fields, its alphabet, its limits – for every code.
    #[test]
    fn the_way_in_the_address_of_the_tree() {
        for (n, c) in CODES {
            let o = make(&buildcode::read(c).unwrap(), &Choice::default()).unwrap();
            for l in ["de", "en", "fr"] {
                let u = tree_url_app(&o.build, &builds::Progress::default(), 40, l, None).unwrap();
                let (page, h) = u.split_once('#').unwrap();
                assert_eq!(page, format!("https://loyd.gg{}/poe2/passivbaum?app=1", ["", "/en", "/fr"][["de", "en", "fr"].iter().position(|x| *x == l).unwrap()]), "{n}: nothing of the build before the #");
                assert!(h.len() < 3000 && h.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || ".-&=".contains(c)), "{n}: {h}");
                let keys: Vec<&str> = h.split('&').map(|f| f.split('=').next().unwrap()).collect();
                assert_eq!(keys.iter().collect::<BTreeSet<_>>().len(), keys.len(), "{n}: each once");
                assert_eq!(keys.contains(&"set1"), o.sets.values().any(|s| *s == 1), "{n}");
            }
        }
        // Too long for the page: no address.
        let mut b = own("titan").build;
        let one = b.nodes[0].clone();
        b.nodes.extend((0..400).map(|i| builds::Node { id: (100000 + i).to_string(), ..one.clone() }));
        assert_eq!(tree_url_app(&b, &builds::Progress::default(), 40, "de", None), None);
    }

    /// For loyd.gg's own reader (own-way.mjs): the addresses, one a line. LOYD_OWN_WAYS=<file>.
    #[test]
    #[ignore]
    fn write_the_addresses() {
        let Ok(to) = std::env::var("LOYD_OWN_WAYS") else { return };
        let all: Vec<String> = CODES.iter().map(|(n, c)| {
            let o = make(&buildcode::read(c).unwrap(), &Choice::default()).unwrap();
            format!("{n} {} {} {}", o.build.nodes.len(), o.sets.len(), tree_url_app(&o.build, &builds::Progress::default(), 40, "de", None).unwrap())
        }).collect();
        std::fs::write(to, all.join("\n")).unwrap();
    }

    /// Each gem once, in the order the game allows; supports with their skill.
    #[test]
    fn gems_by_level() {
        for (n, c) in CODES {
            let o = make(&buildcode::read(c).unwrap(), &Choice::default()).unwrap();
            let b = &o.build;
            assert!(b.gems.len() >= 5 && !b.plan.is_empty(), "{n}: {}", b.gems.len());
            assert!(b.gems.windows(2).all(|w| w[0].from <= w[1].from), "{n}");
            assert!(b.plan.windows(2).all(|w| w[0].from < w[1].from), "{n}");
            for (i, g) in b.gems.iter().enumerate() {
                if g.support.is_some() {
                    assert!(b.gems.iter().any(|x| x.support.is_none() && x.gem == g.gem) || !for_file(&g.gem), "{n}: a support without its skill ({i})");
                }
            }
        }
        let o = own("alt-0-5");
        assert!(o.old_tree && o.unknown_points >= 3 && o.loose_points >= 1);
        assert!(o.unknown_gems.iter().any(|g| g.starts_with("Companion")), "{:?}", o.unknown_gems);
        let o = own("zauberin-alt");
        assert!(o.old_tree && o.unknown_points >= 1 && o.unknown_gems.contains(&"Fancy Unknown Gem".to_string()));
    }

    /// A meta gem with a skill inside: both named, the supports with the skill; the game's file without the meta gem.
    #[test]
    fn meta_gems() {
        let xml = r#"<PathOfBuilding2><Build level="60" className="Witch" ascendClassName="None"/><Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true"><Gem nameSpec="Cast on Critical"/><Gem nameSpec="Arc"/><Gem nameSpec="Zenith II" gemId="Metadata/Items/Gem/SupportGemZenithTwo"/></Skill><Skill enabled="false"><Gem nameSpec="Spark"/></Skill></SkillSet></Skills></PathOfBuilding2>"#;
        let o = make(&buildcode::read(&pack(xml)).unwrap(), &Choice::default()).unwrap();
        assert!(o.build.nodes.is_empty() && o.build.asc_steps.is_empty());
        let last = o.build.plan.last().unwrap();
        assert_eq!(last.groups.iter().map(|g| (g.gem.get("en").unwrap(), g.supports.len())).collect::<Vec<_>>(), [("Cast on Critical", 0), ("Arc", 1)]);
        assert_eq!(o.build.gems.iter().find(|g| g.gem.get("en") == Some("Arc")).unwrap().from, 14);
        let skills = buildfile::skills_of(&o.build);
        assert_eq!(skills.iter().map(|s| s["id"].as_str().unwrap()).collect::<BTreeSet<_>>(), BTreeSet::from(["Metadata/Items/Gems/SkillGemArc"]));
        assert_eq!(o.build.title.get("de"), Some("Mein Build · Hexe"));
    }

    /// The aim: the card, the tree and the game's file take an own build like one of ours.
    #[test]
    fn the_app_shows_it_like_its_own() {
        let mut bs = all();
        for (n, c) in CODES {
            let o = make(&buildcode::read(c).unwrap(), &Choice::default()).unwrap();
            assert!(is_own(&o.build.slug) && bs.get(&o.build.slug).is_none());
            let slug = o.build.slug.clone();
            bs.builds.push(o.build);
            let b = bs.get(&slug).unwrap();
            for l in ["de", "en", "fr"] {
                for level in [1, 25, 60, 90] {
                    let card = builds::card_json(&bs, b, &builds::Progress::default(), level, 1, l);
                    assert!(card.is_object(), "{n}");
                }
                assert!(b.title.get(l).unwrap().len() > 9);
                let short = buildfile::short_name(b, l);
                assert!(short.chars().count() <= buildfile::NAME_MAX, "{short}");
                assert!(baum::get().drawing(&b.cls, &b.nodes, b.nodes.get(4), l).is_object(), "{n}: the way drawn");
                let f = buildfile::build_json(b, l);
                assert!(f.get("link").is_none(), "{n}: no link of ours on another's build");
                assert_eq!(f["passives"].as_array().unwrap().len(), b.nodes.len() + buildfile::asc_way(b).len(), "{n}");
                assert!(f["skills"].as_array().is_some_and(|s| s.len() >= 2), "{n}: {}", f["skills"]);
                assert!(f["ascendancy"].is_string());
            }
            assert_eq!(b.next_nodes(&builds::Progress::default(), 1).first().map(|n| n.point), Some(1), "{n}");
        }
    }

    /// 2.4.0 (#51, #52: one id the game does not know and the planner shows „???“): every gem an own build can name has a
    /// real id of the game or stays out of the file, and the files of all codes carry only real ones.
    #[test]
    fn own_builds_name_only_gems_the_game_knows() {
        let v: Value = serde_json::from_str(buildfile::GEM_IDS).unwrap();
        let real: BTreeSet<&str> = v["echt"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        let out: Vec<&str> = data().gems.iter().filter(|g| buildfile::real_gem_id(&g.id).is_none()).map(|g| g.text.get("en").unwrap()).collect();
        assert!(out.len() <= 3, "gems without a real id: {out:?}");
        for g in &data().gems {
            if let Some(id) = buildfile::real_gem_id(&g.id) {
                assert!(real.contains(id.as_str()), "{}: {id}", g.text.get("en").unwrap());
            }
        }
        for (n, c) in CODES {
            let o = make(&buildcode::read(c).unwrap(), &Choice::default()).unwrap();
            for s in buildfile::skills_of(&o.build) {
                let sup = s["support_skills"].as_array().cloned().unwrap_or_default();
                for x in std::iter::once(&s).chain(&sup) {
                    let id = x["id"].as_str().or_else(|| x.as_str()).unwrap();
                    assert!(real.contains(id), "{n}: {id}");
                }
            }
        }
    }

    /// Our own files read back: the same points in the same order, the same skills.
    #[test]
    fn our_build_files_read_back() {
        let bs = all();
        let mut n = 0;
        for b in bs.builds.iter().filter(|b| !b.nodes.is_empty() && buildfile::asc_internal(b).is_some()) {
            let f = buildfile::build_json(b, "de");
            let o = make(&buildcode::read(&f.to_string()).unwrap(), &Choice::default()).unwrap_or_else(|e| panic!("{}: {e:?}", b.slug));
            assert_eq!((ids(&o.build), o.order), (ids(b), Order::Author), "{}", b.slug);
            assert_eq!(o.build.cls, b.cls, "{}", b.slug);
            assert_eq!(buildfile::asc_way(&o.build), buildfile::asc_way(b), "{}", b.slug);
            assert_eq!((o.unknown_points, o.loose_points), (0, 0), "{}", b.slug);
            let set = |v: &Value| -> BTreeSet<String> { v["skills"].as_array().into_iter().flatten().filter_map(|s| s["id"].as_str()).map(plain_id).collect() };
            let back = buildfile::build_json(&o.build, "de");
            assert!(set(&back).is_subset(&set(&f)), "{}", b.slug);
            n += 1;
        }
        assert!(n > 20, "{n}");
    }

    /// A `.build` file: levels kept, a mixed-up order put right, a class it does not name asked for.
    #[test]
    fn a_build_file_by_hand() {
        let titan = own("titan").build;
        let sid = |b: &Build| -> Vec<String> { b.nodes.iter().map(|n| buildfile::passive_game_id(&n.id).unwrap()).collect() };
        let mut p = sid(&titan);
        p.reverse();
        let f = json!({ "name": "x", "ascendancy": "Warrior1", "passives": p, "skills": [{ "id": "Metadata/Items/Gems/SkillGemArc", "level_interval": [20, 40], "support_skills": [{ "id": "Metadata/Items/Gem/SupportGemHeft", "level_interval": 30 }] }, { "id": "Metadata/Items/Gems/SkillGemSpark", "level_interval": 41 }] });
        let o = make(&buildcode::read(&f.to_string()).unwrap(), &Choice::default()).unwrap();
        assert_eq!((o.order, o.build.nodes.len(), o.build.cls.as_str()), (Order::Computed, titan.nodes.len(), "warrior"));
        assert_eq!(o.build.plan.iter().map(|p| (p.from, p.groups[0].gem.get("en").unwrap(), p.groups[0].supports.len())).collect::<Vec<_>>(), [(20, "Arc", 0), (30, "Arc", 1), (41, "Spark", 0)]);

        // Without an Ascendancy: two classes share the start.
        let mut f = json!({ "name": "x", "passives": sid(&titan) });
        let raw = buildcode::read(&f.to_string()).unwrap();
        assert_eq!(make(&raw, &Choice::default()).map(|o| o.build.cls), Ok("warrior".to_string()), "the other class at this start is not in the game yet");
        let ranger = own("waldlaeuferin-staende").build;
        f["passives"] = json!(sid(&ranger));
        let raw = buildcode::read(&f.to_string()).unwrap();
        assert_eq!(make(&raw, &Choice::default()).unwrap_err(), WhichClass(vec!["ranger", "huntress"]));
        assert_eq!(make(&raw, &Choice { class: Some("huntress".into()), ..Default::default() }).unwrap().build.cls, "huntress");
    }

    /// Hostile content in a well-formed code: no markup, no foreign text or link anywhere.
    #[test]
    fn hostile_names_go_nowhere() {
        let xml = r#"<PathOfBuilding2><Build level="90" className="Witch" ascendClassName="&quot;&gt;&lt;script&gt;x&lt;/script&gt;"/><Tree activeSpec="1"><Spec title="&lt;img src=x&gt; example.com" nodes="54447,99999999"/></Tree><Skills activeSkillSet="1"><SkillSet id="1" title="example.com"><Skill><Gem nameSpec="&lt;b&gt;x&lt;/b&gt;" gemId="x"/></Skill></SkillSet></Skills></PathOfBuilding2>"#;
        let raw = buildcode::read(&pack(xml)).unwrap();
        let o = make(&raw, &Choice::default()).unwrap();
        let f = buildfile::build_json(&o.build, "de").to_string();
        let card = builds::card_json(&all(), &o.build, &builds::Progress::default(), 5, 1, "de").to_string();
        for t in [&f, &card, &o.notes("de").join(" ")] {
            assert!(!t.contains("example.com") && !t.contains("<script") && !t.contains("<img"), "{t}");
        }
        assert_eq!((o.unknown_points, o.unknown_gems.len()), (1, 1));
        let mut raw = raw;
        raw.class = "Nichts".into();
        assert_eq!(make(&raw, &Choice::default()).unwrap_err(), WhichClass(Vec::new()));
    }

    #[test]
    fn short_words_in_three_languages() {
        for (n, c) in CODES {
            let o = make(&buildcode::read(c).unwrap(), &Choice::default()).unwrap();
            let (de, en, fr) = (o.notes("de"), o.notes("en"), o.notes("fr"));
            assert!(!de.is_empty() && de.len() == en.len() && de.len() == fr.len(), "{n}");
            assert!(de.iter().chain(&en).chain(&fr).all(|t| t.chars().count() <= 80), "{n}");
        }
    }

    /// Fast enough for a click, also the largest thing that is still read: 40 trees of 400 points.
    #[test]
    fn it_is_quick() {
        own("titan");
        let t = std::time::Instant::now();
        for (_, c) in CODES {
            make(&buildcode::read(c).unwrap(), &Choice::default()).unwrap();
        }
        assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
        let mut all: Vec<u32> = baum::get().knoten.keys().copied().collect();
        all.sort_unstable();
        // Connected ones: outwards from the Warrior's start.
        let mut near = vec![baum::get().start_of("warrior").unwrap()];
        let mut i = 0;
        while near.len() < 400 {
            for x in baum::get().links(near[i]) {
                if !near.contains(&x) {
                    near.push(x);
                }
            }
            i += 1;
        }
        near.truncate(400);
        let raw = Raw { class: "Warrior".into(), stages: (1..=40).map(|n| Stage { title: format!("Level {n}"), points: near.clone(), ..Default::default() }).collect(), ..Default::default() };
        let t = std::time::Instant::now();
        assert!(make(&raw, &Choice::default()).unwrap().build.nodes.len() > 390);
        assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
    }

    /// Points, gems and classes thrown together at random: always an answer, never a panic.
    #[test]
    fn nonsense_never_panics() {
        let mut seed = 11u64;
        let mut rnd = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n.max(1)
        };
        let raws: Vec<Raw> = CODES.iter().map(|(_, c)| buildcode::read(c).unwrap()).collect();
        let bs = all();
        for i in 0..150 {
            let (mut a, b) = (raws[rnd(raws.len())].clone(), raws[rnd(raws.len())].clone());
            if rnd(2) == 0 { a.class = ["", "Witch", "Templar", "Scion", "Ranger"][rnd(5)].into(); }
            if rnd(2) == 0 { a.asc = b.asc.clone(); }
            if rnd(2) == 0 { a.stages.extend(b.stages.clone()); }
            if rnd(3) == 0 { a.stages.clear(); }
            if rnd(2) == 0 { a.sections = b.sections.clone(); }
            for s in &mut a.stages {
                s.title = ["", "Level 0", "Act 99", "Level 7", "\u{1F642} 12", "3"][rnd(6)].into();
                let n = rnd(s.points.len());
                s.points.truncate(n);
                s.points.push(rnd(70000) as u32);
                s.sets[rnd(3)].push(rnd(70000) as u32);
            }
            a.active = rnd(9);
            a.file = rnd(2) == 0;
            let c = Choice { class: [None, Some("monk".to_string()), Some("nichts".to_string())][rnd(3)].clone(), stage: [None, Some(rnd(9))][rnd(2)] };
            if let Ok(o) = make(&a, &c) {
                let l = ["de", "en", "fr"][i % 3];
                let _ = (buildfile::build_json(&o.build, l), builds::card_json(&bs, &o.build, &builds::Progress::default(), rnd(100) as u32, rnd(6) as u32, l), o.notes(l));
                assert!(baum::get().loose(&o.build.cls, &ids(&o.build)).is_empty());
            }
        }
    }
}
