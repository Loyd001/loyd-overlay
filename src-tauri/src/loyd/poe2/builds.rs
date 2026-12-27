//! Build-Begleiter: the player picks a build from loyd.gg's `builds.json`
//! (per character); at each level up (Client.txt) a short note says which
//! passive point to take next, which new gems a section brings, and which
//! Ascendancy node after a trial. On the card: next point, next gem, the
//! next steps, progress, the build's page on loyd.gg.
//!
//! Done is worked out from the level, without a click (TEST-14: a level-16
//! character started at point 5): a point is done once its level is
//! reached (points spent ≈ level − 1), a gem once a later gem section has
//! begun. The player can tick ahead (quest points) or untick a step; each
//! build keeps its own ticks (switching builds and back loses nothing).
//!
//! Sections without a level (`ab: null`, TEST-14: they read as level 1)
//! sit between their neighbours. Extra data loyd.gg does not have yet
//! (recommended build, "für wen", the trials) comes from
//! `builds-extra.json`; fields of the same name in builds.json win.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::route::{Text, fetch_first, keep};

// Umbau 3: a `static` – built in once (as a `const` it was in the program twice, 2.4 MB each).
pub static BUILT_IN: &str = include_str!("../../../../src/data/poe2/builds.json");
pub const BUILT_IN_FIELDS: &str = include_str!("../../../../src/data/poe2/builds-fields.json");
pub const EXTRA: &str = include_str!("../../../../src/data/poe2/builds-extra.json");
pub const URLS: [&str; 2] = ["https://loyd.gg/data/poe2/builds.json", "https://poe2-hub.loyd-gg.pages.dev/data/poe2/builds.json"];
pub const SITE: &str = "https://loyd.gg";
/// Settings → Build-Begleiter (on unless "false").
pub const KEY: &str = "loyd.poe2.build";
pub const FILE: &str = "poe2-build.json";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fields {
    pub builds: String,
    pub slug: String,
    pub title: String,
    pub url: String,
    pub cls: String,
    pub asc: String,
    pub diff: String,
    pub tier: String,
    pub sum: String,
    pub gems: String,
    pub section: String,
    pub from: String,
    pub new: String,
    pub kind: String,
    pub gem: String,
    pub support: String,
    pub passive: String,
    pub nodes: String,
    pub node_id: String,
    pub point: String,
    pub asc_path: String,
    pub trial: String,
    pub asc_node: String,
    pub note: String,
    pub diff_names: String,
    #[serde(default = "d_budget")]
    pub budget: String,
    #[serde(default = "d_budget_names")]
    pub budget_names: String,
    #[serde(default = "d_why")]
    pub why: String,
    #[serde(default = "d_for_whom")]
    pub for_whom: String,
    #[serde(default = "d_recommended")]
    pub recommended: String,
    /// The levels the trials are about due at (fallback; builds-extra.json
    /// has the trials).
    pub asc_levels: Vec<u32>,
}

fn d_budget() -> String { "budget".into() }
fn d_budget_names() -> String { "budgetNames".into() }
fn d_why() -> String { "warum".into() }
fn d_for_whom() -> String { "fuerWen".into() }
fn d_recommended() -> String { "empfohlen".into() }

impl Fields {
    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join("poe2-builds-fields.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| serde_json::from_str(BUILT_IN_FIELDS).expect("built-in build field names"))
    }
}

/// An Ascendancy trial: which, where, from which level (builds-extra.json).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Trial {
    pub nr: u32,
    pub act: u32,
    pub level: u32,
    pub name: BTreeMap<String, String>,
    #[serde(rename = "wo")]
    pub place: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default)]
pub struct Node {
    pub id: String,
    pub name: Text,
    pub point: u32,
    pub keystone: bool,
    pub why: Text,
    /// Its icon as builds.json names it ("/img/poe2/knoten/x.webp").
    pub icon: String,
    /// 2.1.38: a small point on the way to the next big one (baum.rs).
    pub small: bool,
    /// 2.1.43: its German name is loyd.gg's own (no official one yet): "inoffizielle Übersetzung".
    pub unofficial: bool,
    /// 2.1.47: an attribute point ("+5 to any attribute"): the one for the build ("str", "dex", "int");
    /// Some("") while not chosen.
    pub attr: Option<String>,
    /// 2.4.0: only for this weapon set (0: for all).
    pub set: u8,
}

#[derive(Debug, Clone, Default)]
pub struct GemStep {
    pub from: u32,
    pub gem: Text,
    pub support: Option<Text>,
    pub why: Text,
    /// The gem's (or the support's) icon as builds.json names it.
    pub icon: String,
}

#[derive(Debug, Clone, Default)]
pub struct AscStep {
    pub trial: u32,
    pub node: Text,
    /// 2.2.0: the point's number in GGG's tree (builds.json `knoten.id`, or 1.0's replacement), for
    /// the Build Planner file (buildfile.rs `asc_passives`).
    pub id: Option<u32>,
    /// The node's picture when builds.json names one (2.1.28).
    pub icon: String,
    /// 2.1.43: what to choose there (Lessons in War → "Forge of the Molten One"), the game's name.
    pub choice: Option<Text>,
    /// 2.1.46: what it does, one sentence (the build's `warum`, else its line in loyd.gg's `ascWhy`).
    pub why: Text,
}

/// 2.1.43: the gems of a section of the build (an act): each skill with its supports; Spirit gems marked.
#[derive(Debug, Clone, Default)]
pub struct GemPlan {
    pub act: Option<u32>,
    pub from: u32,
    pub title: Text,
    pub groups: Vec<GemGroup>,
    /// Here the build switches to its main skill.
    pub main: bool,
}

#[derive(Debug, Clone, Default)]
pub struct GemGroup {
    pub gem: Text,
    pub supports: Vec<Text>,
    pub spirit: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Build {
    pub slug: String,
    pub title: Text,
    pub url: Option<String>,
    pub cls: String,
    pub asc: Text,
    pub diff: String,
    pub budget: String,
    pub tier: String,
    pub sum: i64,
    pub recommended: bool,
    pub for_whom: Text,
    /// 2.1.39 (TEST-38): its name in the game's Build Planner, ≤ 14 characters
    /// (builds-extra.json `kurzname`; buildfile.rs).
    pub short: Text,
    pub nodes: Vec<Node>,
    pub gems: Vec<GemStep>,
    pub asc_steps: Vec<AscStep>,
    /// All passive points the build spends (passivPunkte).
    pub points_total: u32,
    /// What the build wants on items and what not (item check's "Passt zu
    /// deinem Build?"): builds.json `werte` (when loyd.gg has it), else our
    /// own table (builds-extra.json `werte`), else by class.
    pub values: Values,
    /// 2.1.41 (PoE2 1.0, build-1-0.json): "vorlaeufig" (single points replaced), "veraendert"
    /// (the build's core changed in 1.0 – a friendly note, the build stays), "vorschau" (a first
    /// build of a new class); empty: as loyd.gg has it.
    pub v10: String,
    /// 2.1.51: loyd.gg's new builds say „noch nicht von Loyd im Spiel getestet“ (`neuHinweis`) – shown as quietly.
    pub untested: bool,
    /// 2.1.47: loyd.gg moved its builds to the 1.0 tree itself (12.12.): its own words what 1.0 changed
    /// ("stand10.hinweis"), instead of our "wir passen den Build nach dem Start an".
    pub v10_text: Text,
    /// 2.1.43: "vorschau", "community-favorit" (build-1-0.json `kennzeichen`).
    pub marks: Vec<String>,
    /// 2.1.43: the gem plan per act (builds.json `gemmen`: `gruppen`, `akt`, `hauptskill`).
    pub plan: Vec<GemPlan>,
    /// 2.1.43: strong and weak sides, short (builds.json `staerken`, `schwaechen`).
    pub strengths: Vec<Text>,
    pub weaknesses: Vec<Text>,
    /// 2.1.51c: loyd.gg's ready vendor search text (`suchtext`, hints::site_search); Null when none.
    pub suchtext: Value,
    /// 2.3.1: how the build is played (builds.json `spielweise`), as loyd.gg writes it.
    pub play: Text,
}

/// Item properties a build wants ("wichtig") and does not ("unwichtig"), as
/// tags: life es armour evasion res move str dex int spirit mana spell
/// minion projectile melee attack.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Values {
    pub want: Vec<String>,
    pub not: Vec<String>,
    /// The weapon kinds it uses (loot filter: others hidden), words of
    /// filter-bases.json `weaponKinds`.
    pub weapons: Vec<String>,
}

impl Values {
    fn read(v: Option<&Value>) -> Option<Values> {
        let v = v?;
        let list = |k: &str| v.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>()).unwrap_or_default();
        let out = Values { want: list("wichtig"), not: list("unwichtig"), weapons: Vec::new() };
        (!out.want.is_empty()).then_some(out)
    }

    /// A class's usual wants (no build, or none in the table).
    pub fn of_class(cls: &str) -> Values {
        let (w, n): (&[&str], &[&str]) = match cls {
            "warrior" => (&["armour", "str", "melee", "attack"], &["int", "spell", "minion", "es"]),
            "ranger" => (&["evasion", "dex", "projectile", "attack"], &["str", "int", "spell", "minion", "melee"]),
            "huntress" => (&["evasion", "dex", "projectile", "attack"], &["int", "spell", "minion"]),
            "mercenary" => (&["armour", "evasion", "str", "dex", "projectile", "attack"], &["int", "spell", "minion"]),
            "monk" => (&["evasion", "es", "dex", "int", "melee", "attack"], &["str", "spell", "minion"]),
            "witch" => (&["es", "int", "spell", "minion", "spirit"], &["str", "dex", "attack", "melee", "projectile"]),
            "sorceress" => (&["es", "int", "spell", "mana"], &["str", "dex", "attack", "melee", "projectile", "minion"]),
            "druid" => (&["armour", "es", "str", "int", "spell"], &["dex", "projectile", "minion"]),
            // 2.1.40 (1.0): swords, stances; daggers, traps (GGG's patch notes).
            "duelist" => (&["armour", "evasion", "str", "dex", "melee", "attack"], &["int", "spell", "minion"]),
            "shadow" => (&["evasion", "es", "dex", "int", "attack"], &["str", "minion"]),
            _ => (&[], &[]),
        };
        Values { want: w.iter().map(|x| x.to_string()).collect(), not: n.iter().map(|x| x.to_string()).collect(), weapons: Self::weapons_of_class(cls) }
    }

    /// A class's usual weapon kinds (no build in the table).
    pub fn weapons_of_class(cls: &str) -> Vec<String> {
        let k: &[&str] = match cls {
            "warrior" => &["Mace", "Club", "Hammer", "Axe", "Sword", "Flail"],
            "ranger" => &["Bow"],
            "huntress" => &["Spear"],
            "mercenary" => &["Crossbow"],
            "monk" => &["Quarterstaff"],
            "witch" | "sorceress" => &["Wand", "Staff", "Sceptre"],
            "druid" => &["Talisman", "Staff", "Wand", "Sceptre"],
            "duelist" => &["Sword"],
            "shadow" => &["Dagger"],
            _ => &[],
        };
        k.iter().map(|x| x.to_string()).collect()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Builds {
    pub builds: Vec<Build>,
    pub note: Text,
    names: BTreeMap<String, Text>,
    pub trials: Vec<Trial>,
    /// 2.1.51c (loyd.gg 14.12., builds.json `nachfolger`): an old build's slug → the build that took its
    /// place (the previews merged into loyd.gg's 1.0 builds). Only successors that are in the list.
    pub successors: BTreeMap<String, String>,
}

fn pick<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    v.get(k)
}

/// Section levels with gaps (`null`) filled: between the neighbours, or
/// 10 levels after the last known one.
pub fn fill_levels(levels: &[Option<u32>]) -> Vec<u32> {
    let mut out = Vec::with_capacity(levels.len());
    let mut i = 0;
    while i < levels.len() {
        if let Some(l) = levels[i] {
            out.push(l);
            i += 1;
            continue;
        }
        let prev = out.last().copied().unwrap_or(1);
        let j = (i..levels.len()).find(|&k| levels[k].is_some());
        let gap = j.unwrap_or(levels.len()) - i;
        for k in 0..gap {
            out.push(match j.and_then(|j| levels[j]) {
                Some(next) if next > prev => prev + (next - prev) * (k as u32 + 1) / (gap as u32 + 1),
                _ => prev + 10 * (k as u32 + 1),
            });
        }
        i += gap;
    }
    out
}

/// loyd.gg's builds as last fetched, in the app's folder.
pub const KEPT: &str = "poe2-builds.json";

/// A builds.json's day ("2026-12-25"); one without it counts as the newest (never put aside).
fn dated(text: &str) -> String {
    #[derive(Deserialize)]
    struct Day {
        datum: Option<String>,
    }
    serde_json::from_str::<Day>(text).ok().and_then(|d| d.datum).unwrap_or_else(|| "9999".into())
}

impl Builds {
    pub fn parse(text: &str, f: &Fields) -> Option<Self> {
        let v: Value = serde_json::from_str(text).ok()?;
        let extra: Value = serde_json::from_str(EXTRA).unwrap_or_default();
        let mut list: Vec<Value> = pick(&v, &f.builds)?.as_array()?.clone();
        let own = list.len();
        // 2.1.41: a first build for a class loyd.gg has none for yet (Launch-Vorschau, build-1-0.json).
        // 2.1.52 (loyd.gg 14.12., NACHFOLGER-RUECKNAHME.md): the app's own previews first (whole: gem plan with
        // supports, three languages), then one only loyd.gg's `vorschau` has (14.12.: gems without supports).
        let site: Vec<Value> = pick(&v, "vorschau").and_then(Value::as_array).cloned().unwrap_or_default();
        let previews: Vec<Value> = if super::baum::get().is_1_0() {
            v10()["vorschau"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| {
                    // Its title as loyd.gg writes it now (the game's German skill name: „Vipernschlag“).
                    let mut x = x.clone();
                    if let Some(t) = site.iter().find(|s| s["slug"] == x["slug"]).map(|s| s["title"].clone()).filter(|t| t["de"].is_string()) {
                        x["title"] = t;
                    }
                    x
                })
                .chain(site.iter().cloned())
                .collect()
        } else {
            Vec::new()
        };
        let slug_of = |b: &Value| pick(b, &f.slug).and_then(Value::as_str).map(str::to_string);
        // 2.1.51c: old slug → new one. 2.1.52: only when the main skill AND the Ascendancy are the same
        // (loyd.gg's rule) – else ignored and both shown.
        let successors: BTreeMap<String, String> = pick(&v, "nachfolger")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(k, x)| Some((k.clone(), x.as_str()?.to_string())))
            .filter(|(k, x)| {
                let new = list.iter().find(|b| slug_of(b).as_deref() == Some(x.as_str()));
                let old = list.iter().chain(previews.iter()).find(|b| slug_of(b).as_deref() == Some(k.as_str()));
                k != x && matches!((old, new), (Some(o), Some(n)) if same_build(o, n))
            })
            .collect();
        for x in &previews {
            // 2.1.43: all our previews (several per class, also beside loyd.gg's builds of the class);
            // one loyd.gg has itself (the same slug) is not added twice.
            // 2.1.51c: a preview loyd.gg merged into one of its builds is not shown twice (its successor is).
            let merged = x["slug"].as_str().is_some_and(|s| successors.contains_key(s));
            if !merged && !list.iter().any(|b| slug_of(b).is_some() && slug_of(b).as_deref() == x["slug"].as_str()) {
                list.push(x.clone());
            }
        }
        let builds: Vec<Build> = list
            .iter()
            .filter_map(|b| {
                let slug = pick(b, &f.slug)?.as_str()?.to_string();
                let ex = extra.get("builds").and_then(|e| e.get(&slug)).cloned().unwrap_or_default();
                let mut nodes: Vec<Node> = pick(b, &f.passive)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .flat_map(|s| pick(s, &f.nodes).and_then(Value::as_array).cloned().unwrap_or_default())
                    .filter_map(|n| {
                        let old = pick(&n, &f.node_id).map(|x| x.to_string().trim_matches('"').to_string())?;
                        let mut node = Node {
                            // 2.1.41: a point the new tree (1.0) moved: its new id (baum-umzug.json).
                            id: super::baum::moved(&old),
                            name: Text::from(Some(&n)),
                            point: pick(&n, &f.point)?.as_u64()? as u32,
                            keystone: n.get("art").and_then(Value::as_str) == Some("keystone"),
                            why: Text::from(pick(&n, &f.why)),
                            icon: icon_of(Some(&n)),
                            small: false,
                            unofficial: false,
                            attr: None,
                            set: 0,
                        };
                        // 2.1.41: a point 1.0 removed or changed: its replacement, or none (build-1-0.json).
                        if let Some(r) = replacement(&slug, &old) {
                            let new = r["neu"].as_str()?.to_string();
                            let class = super::baum::class_of(pick(b, &f.cls).and_then(Value::as_str).unwrap_or(""));
                            let en = super::baum::get().name_en(new.parse().ok()?, class)?.to_string();
                            node.name = Text(BTreeMap::from([("de".into(), en.clone()), ("en".into(), en.clone()), ("fr".into(), en)]));
                            node.why = Text::from(r.get("warum"));
                            node.icon = String::new();
                            node.id = new;
                        }
                        Some(node)
                    })
                    .collect();
                nodes.sort_by_key(|n| n.point);
                // 2.1.38: every point on the way, named as the game does for the class (baum.rs).
                let attr = b.get("attribute").and_then(|a| a.get("braucht")).and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_str);
                let nodes = super::baum::get().expand(pick(b, &f.cls).and_then(Value::as_str).unwrap_or(""), nodes, attr);
                let sections: Vec<&Value> = pick(b, &f.gems).and_then(Value::as_array).into_iter().flatten().collect();
                let froms = fill_levels(&sections.iter().map(|s| pick(s, &f.from).and_then(Value::as_u64).map(|l| l as u32)).collect::<Vec<_>>());
                let gems: Vec<GemStep> = sections
                    .iter()
                    .zip(froms)
                    .flat_map(|(s, from)| pick(s, &f.new).and_then(Value::as_array).cloned().unwrap_or_default().into_iter().map(move |x| (from, x)))
                    .filter_map(|(from, x)| {
                        // 2.1.38: gem names as the game has them (GGG's trade lists DE/EN/FR, 07.12.2026).
                        let gem = official_gem(pick(&x, &f.gem))?;
                        // 2.1.52: loyd.gg's game id and tier of the gem, when it gives them (`LiveGem`).
                        note_live_gem(pick(&x, &f.gem), false);
                        note_live_gem(pick(&x, &f.support), true);
                        Some(GemStep {
                            from,
                            icon: if pick(&x, &f.kind).and_then(Value::as_str) == Some("gemme") { icon_of(pick(&x, &f.gem)) } else { icon_of(pick(&x, &f.support)) },
                            gem,
                            support: (pick(&x, &f.kind).and_then(Value::as_str) != Some("gemme")).then(|| official_gem(pick(&x, &f.support))).flatten().filter(|t| !t.0.is_empty()),
                            why: Text::from(pick(&x, &f.why)),
                        })
                    })
                    .collect();
                let asc_steps = pick(b, &f.asc_path)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|a| {
                        // 2.1.38: only Ascendancy points the game has (by id or English name), named officially.
                        let tree = super::baum::get();
                        let raw = pick(a, &f.asc_node);
                        let mut node = Text::from(raw);
                        let mut node_id = raw.and_then(|n| n.get("id")).and_then(Value::as_u64).map(|i| i as u32);
                        // 2.1.41: an Ascendancy passive 1.0 removed: its replacement (build-1-0.json).
                        let rep = asc_replacement(&slug, node.get("en").unwrap_or(""));
                        if let Some(r) = rep {
                            node_id = r["id"].as_u64().map(|i| i as u32).or(node_id);
                        }
                        if tree.ready() {
                            let asc_en = Text::from(pick(b, &f.asc)).get("en").unwrap_or("").to_string();
                            let id = rep.and_then(|r| r["id"].as_u64()).or_else(|| raw.and_then(|n| n.get("id")).and_then(Value::as_u64)).map(|i| i as u32);
                            let en = rep.and_then(|r| r["neu"].as_str()).unwrap_or(node.get("en").unwrap_or("")).to_string();
                            let real = tree.asc_node(&asc_en, id, &en)?.to_string();
                            node = tree.asc_text(&real, &node);
                        }
                        if rep.is_some_and(|r| !r["sicher"].as_bool().unwrap_or(false)) {
                            for (lang, s) in node.0.iter_mut() {
                                s.push_str(match lang.as_str() { "en" => " (1.0: provisional)", "fr" => " (1.0 : provisoire)", _ => " (1.0: vorläufig)" });
                            }
                        }
                        // 2.1.43: the choice there – the game's name (by effect, option point or name), else the build's words.
                        let choice = a.get("wahl").or_else(|| raw.and_then(|n| n.get("wahl"))).and_then(|w| {
                            let id = raw.and_then(|n| n.get("id")).and_then(Value::as_u64).map(|i| i as u32).unwrap_or(0);
                            let t = Text::from(Some(w));
                            match tree.choice(id, w.get("effect").and_then(Value::as_u64), w.get("id").and_then(Value::as_u64), t.get("en")) {
                                Some(en) if t.get("en") == Some(en) && t.get("de").is_some() => Some(t),
                                Some(en) => Some(Text(BTreeMap::from([("de".into(), en.to_string()), ("en".into(), en.to_string()), ("fr".into(), en.to_string())]))),
                                None => t.get("en").map(|_| t.clone()),
                            }
                        });
                        // 2.1.46: one sentence what it does – the step's own, else loyd.gg's line naming it.
                        let why = a.get("warum").map(|w| Text::from(Some(w))).filter(|t| t.get("de").is_some()).unwrap_or_else(|| {
                            let en = raw.and_then(|n| n.get("en")).and_then(Value::as_str).unwrap_or("").to_string();
                            b.get("ascWhy").and_then(Value::as_array).into_iter().flatten().find(|w| !en.is_empty() && w.get("en").and_then(Value::as_str).is_some_and(|s| s.contains(&en))).map(|w| Text::from(Some(w))).unwrap_or_default()
                        });
                        Some(AscStep { trial: pick(a, &f.trial)?.as_u64()? as u32, node, id: node_id, icon: icon_of(raw), choice, why })
                    })
                    .collect();
                let for_whom = pick(b, &f.for_whom).or_else(|| ex.get("fuerWen"));
                // 2.1.47: each attribute point for the attribute the build's gems ask for by then.
                let braucht: Vec<String> = b.get("attribute").and_then(|a| a.get("braucht")).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
                let nodes = choose_attributes(nodes, &gems, &braucht);
                Some(Build {
                    title: Text::from(pick(b, &f.title)),
                    url: pick(b, &f.url).and_then(Value::as_str).map(|u| if u.starts_with('/') { format!("{SITE}{u}") } else { u.to_string() }).filter(|u| u.starts_with(&format!("{SITE}/"))),
                    cls: pick(b, &f.cls).and_then(Value::as_str).unwrap_or("").to_string(),
                    // The official names (game data) over what builds.json says.
                    asc: {
                        let mut t = Text::from(pick(b, &f.asc));
                        // 2.1.51: the official spelling „Master-at-Arms“ (loyd.gg's preview still says „Master at Arms“).
                        if t.get("en").is_some_and(|e| super::baum::same_asc(e, "Master-at-Arms")) {
                            t.0.insert("en".into(), "Master-at-Arms".into());
                        }
                        let en = t.get("en").unwrap_or("").to_string();
                        match official().get(&en) {
                            Some((_, de, fr, _)) => Text::from(Some(&json!({ "en": en, "de": de, "fr": fr }))),
                            None => t,
                        }
                    },
                    points_total: b.get("passivPunkte").and_then(Value::as_u64).unwrap_or(0) as u32,
                    values: {
                        let cls = pick(b, &f.cls).and_then(Value::as_str).unwrap_or("");
                        let mut v = Values::read(b.get("werte"))
                            .or_else(|| Values::read(extra.get("werte").and_then(|w| w.get(&slug))))
                            .unwrap_or_else(|| Values::of_class(cls));
                        let kinds = |x: Option<&Value>| x.and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>()).filter(|k| !k.is_empty());
                        // 2.1.46 (Loyd live: the Skelett-Scharfschütze holds a wand and a sceptre, loyd.gg names only
                        // "sceptres" – every wand was "Diese Waffenart nutzt dein Build nicht"): loyd.gg's kinds and ours.
                        let mut all = kinds(b.get("waffen")).unwrap_or_default();
                        for w in kinds(extra.get("waffen").and_then(|w| w.get(&slug))).unwrap_or_default() {
                            if !all.iter().any(|x| x.eq_ignore_ascii_case(&w)) {
                                all.push(w);
                            }
                        }
                        // Only an off hand named (a tower shield): the class's weapons for the main hand.
                        if !all.iter().any(|w| super::items::weapon_kind_of(w).is_some()) {
                            all.extend(Values::weapons_of_class(cls));
                        }
                        v.weapons = all;
                        v
                    },
                    diff: pick(b, &f.diff).and_then(Value::as_str).unwrap_or("").to_string(),
                    budget: pick(b, &f.budget).and_then(Value::as_str).unwrap_or("").to_string(),
                    tier: pick(b, &f.tier).and_then(Value::as_str).unwrap_or("").to_string(),
                    sum: pick(b, &f.sum).and_then(Value::as_i64).unwrap_or(0),
                    recommended: pick(b, &f.recommended).or_else(|| ex.get("empfohlen")).and_then(Value::as_bool).unwrap_or(false),
                    for_whom: Text::from(for_whom),
                    short: Text::from(extra.get("kurzname").and_then(|k| k.get(&slug))),
                    v10: v10_status(&slug),
                    untested: untested_of(b),
                    v10_text: b.get("stand10").filter(|s| s["geaendert"].as_bool() == Some(true)).map(|s| Text::from(s.get("hinweis"))).unwrap_or_default(),
                    marks: b.get("kennzeichen").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).filter(|m| MARKS.contains(m)).map(str::to_string).collect(),
                    plan: gem_plan(&sections, &f),
                    strengths: b.get("staerken").and_then(Value::as_array).into_iter().flatten().map(|t| Text::from(Some(t))).collect(),
                    weaknesses: b.get("schwaechen").and_then(Value::as_array).into_iter().flatten().map(|t| Text::from(Some(t))).collect(),
                    suchtext: b.get("suchtext").cloned().unwrap_or_default(),
                    play: Text::from(b.get("spielweise")),
                    slug,
                    nodes,
                    gems,
                    asc_steps,
                })
            })
            .collect();
        let mut names: BTreeMap<String, Text> = BTreeMap::new();
        for key in [&f.diff_names, &f.budget_names] {
            if let Some(m) = pick(&v, key).and_then(Value::as_object) {
                names.extend(m.iter().map(|(k, x)| (k.clone(), Text::from(Some(x)))));
            }
        }
        // The trials: builds.json's (loyd.gg), else our own list.
        let trials = pick(&v, "pruefungen").map(read_trials).filter(|t| !t.is_empty()).unwrap_or_else(|| extra.get("pruefungen").map(read_trials).unwrap_or_default());
        (own > 0 && !builds.is_empty()).then(|| Builds { builds, note: Text::from(pick(&v, &f.note)), names, trials, successors })
    }

    pub fn load(dir: &Path, f: &Fields) -> Self {
        std::fs::read_to_string(dir.join(KEPT))
            .ok()
            // 2.3.1: a kept copy older than the list built in (an update without internet) does not win over it.
            .filter(|t| dated(t) >= dated(BUILT_IN))
            .and_then(|t| Self::parse(&t, f))
            .or_else(|| Self::parse(BUILT_IN, f))
            .unwrap_or_default()
    }

    pub fn get(&self, slug: &str) -> Option<&Build> {
        self.builds.iter().find(|b| b.slug == slug)
    }

    /// The level a trial is about due at.
    pub fn trial_level(&self, nr: u32) -> u32 {
        self.trials.iter().find(|t| t.nr == nr).map(|t| t.level).unwrap_or(nr * 20)
    }

    /// The builds for the class the log names (its base class, or the
    /// Ascendancy after a trial): recommended first, then by rank; an
    /// unknown class: all.
    pub fn for_class(&self, class: &str) -> Vec<&Build> {
        let c = class.trim().to_lowercase();
        let id = class_id(&c).map(str::to_string).or_else(|| {
            self.builds.iter().find(|b| b.asc.0.values().any(|n| n.to_lowercase() == c)).map(|b| b.cls.clone())
        });
        // Not known yet: all. A class the app does not know (1.0: Duellant,
        // Schatten …): none – "Für diese Klasse kommen Builds bald".
        if id.is_none() && !c.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<&Build> = self.builds.iter().filter(|b| id.as_deref().is_none_or(|i| b.cls == i)).collect();
        // 2.2.0: the log names the Ascendancy („Infernalistin“): its builds first.
        let asc = ascendancy_en(&c);
        let mine = |b: &Build| asc.is_some_and(|a| b.asc.get("en").is_some_and(|e| super::baum::same_asc(e, a)));
        out.sort_by_key(|b| (!mine(b), !b.recommended, -b.sum, diff_rank(&b.diff)));
        out
    }

    fn name_of(&self, key: &str, lang: &str) -> String {
        self.names.get(key).and_then(|t| t.get(lang)).unwrap_or(key).to_string()
    }

    /// The picker: builds for `class`, recommended first, with rank,
    /// difficulty, budget and for whom, in `lang`.
    pub fn picker_json(&self, class: &str, lang: &str) -> Value {
        self.picker_json_with(class, lang, false)
    }

    /// 2.1.51 (TikTok: „nur das alte vom Shadow“): `all` – every class, the recognised one first; also by
    /// itself when the class has no full build (only previews or none) – never stuck.
    pub fn picker_json_with(&self, class: &str, lang: &str, all: bool) -> Value {
        // 2.4.0: the player's own builds apart, whatever their class.
        let is_own = |b: &Build| super::ownbuild::is_own(&b.slug);
        let mine: Vec<&Build> = self.for_class(class).into_iter().filter(|b| !is_own(b)).collect();
        let full = mine.iter().any(|b| b.v10 != "vorschau");
        let all = all || (!class.trim().is_empty() && !full);
        let mut chosen: Vec<&Build> = if all { mine.clone() } else { mine };
        let group = |b: &Build| format!("{} · {}", super::buildfile::class_name(&b.cls, lang), b.asc.get(lang).unwrap_or(""));
        if all {
            let have: Vec<String> = chosen.iter().map(|b| b.slug.clone()).collect();
            chosen.extend(self.builds.iter().filter(|b| !have.contains(&b.slug) && !is_own(b)));
            // 2.1.52b (TEST-52: „Alle Klassen anzeigen“ was in no order): by class and Ascendancy – your class
            // first, then the others A–Z –, in each group recommended first, then by rank.
            let own: Option<String> = self.for_class(class).first().map(|b| b.cls.clone());
            chosen.sort_by_key(|b| (own.as_deref() != Some(b.cls.as_str()), super::buildfile::class_name(&b.cls, lang).to_lowercase(), b.asc.get(lang).unwrap_or("").to_lowercase(), !b.recommended, -b.sum, diff_rank(&b.diff)));
        }
        let list: Vec<Value> = chosen
            .iter()
            .map(|b| {
                json!({
                    "slug": b.slug, "title": b.title.get(lang), "tier": b.tier, "cls": b.cls,
                    "diff": self.name_of(&b.diff, lang), "budget": if b.budget.is_empty() { String::new() } else { self.name_of(&b.budget, lang) },
                    "recommended": b.recommended, "forWhom": b.for_whom.get(lang), "v10": super::buildfile::v10_tag(&b.v10, lang), "untested": b.untested,
                    // 2.1.43: "Community-Favorit vor dem Start"; one strong and one weak side.
                    "fav": b.marks.iter().any(|m| m == "community-favorit").then(|| mark_text("community-favorit", lang)).flatten(),
                    // 2.1.43: "Endgame-Ziel – kein Liga-Start".
                    "goal": b.marks.iter().any(|m| m == "endgame-ziel").then(|| mark_text("endgame-ziel", lang)).flatten(),
                    "plus": b.strengths.first().and_then(|t| t.get(lang)), "minus": b.weaknesses.first().and_then(|t| t.get(lang)),
                    "img": img_key(b.asc.get("en").unwrap_or("")), "clsImg": b.cls,
                    // 2.1.52b: the heading in „Alle Klassen anzeigen“ („Schatten · Spion“).
                    "group": all.then(|| group(b)),
                })
            })
            .collect();
        let new_class = list.is_empty() && !class.trim().is_empty();
        let own: Vec<Value> = self.builds.iter().filter(|b| is_own(b)).map(|b| json!({ "slug": b.slug, "title": b.title.get(lang), "group": group(b) })).collect();
        json!({ "own": own, "builds": list, "note": self.note.get(lang), "newClass": new_class, "class": class, "all": all, "canAll": !class.trim().is_empty() })
    }
}

/// An icon path from builds.json ("icon"), only under /img/poe2/.
fn icon_of(v: Option<&Value>) -> String {
    v.and_then(|v| v.get("icon")).and_then(Value::as_str).filter(|i| i.starts_with("/img/poe2/") && !i.contains("..")).unwrap_or("").to_string()
}

/// The icon to show: bundled ("/poe2/img/…"), else none (the card draws a
/// shape; pictures are never loaded from the internet).
fn icon_url(icon: &str) -> Option<String> {
    // Carried by the app, or fetched for newer data (data.rs).
    let kept = || super::data::img_path(icon).zip(super::app_dir()).is_some_and(|(p, d)| super::data::img_dir(d).join(p).is_file());
    (super::img::has(icon) || kept()).then(|| format!("/poe2/img/{}", icon.trim_start_matches("/img/poe2/")))
}

/// The trials, from a list where the act may be null (an endgame trial).
fn read_trials(v: &Value) -> Vec<Trial> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let n = |k: &str| t.get(k).and_then(Value::as_u64).unwrap_or(0) as u32;
            let m = |k: &str| t.get(k).and_then(Value::as_object).map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default();
            (n("nr") > 0).then(|| Trial { nr: n("nr"), act: n("akt"), level: n("stufe"), name: m("name"), place: m("wo") })
        })
        .collect()
}

/// The build's passive tree on loyd.gg at this level, in the app's language.
/// `app`: the overlay's window (loyd.gg without menu, header, cookie banner
/// and footer); `node`: the passive to zoom to (LOYDGG-WUENSCHE.md).
pub fn tree_url_app(slug: &str, level: u32, lang: &str, node: Option<&str>) -> String {
    let mut u = format!("{}&app=1", tree_url(slug, level, lang));
    if let Some(n) = node.map(|n| n.chars().filter(char::is_ascii_digit).collect::<String>()).filter(|n| !n.is_empty()) {
        u.push_str(&format!("&knoten={n}"));
    }
    u
}

pub fn tree_url(slug: &str, level: u32, lang: &str) -> String {
    let prefix = match lang {
        "en" => "/en",
        "fr" => "/fr",
        _ => "",
    };
    let slug: String = slug.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    format!("{SITE}{prefix}/poe2/passivbaum?build={slug}&stufe={}", level.max(1))
}

fn diff_rank(d: &str) -> u8 {
    match d {
        "leicht" | "easy" => 0,
        "mittel" | "medium" => 1,
        _ => 2,
    }
}

/// The official class and Ascendancy names (builds-extra.json "klassen",
/// from the game data): English name → (class id, de, fr, base class).
pub fn official() -> &'static BTreeMap<String, (String, String, String, bool)> {
    static T: std::sync::OnceLock<BTreeMap<String, (String, String, String, bool)>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let v: Value = serde_json::from_str(EXTRA).unwrap_or_default();
        v.get("klassen")
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .map(|(en, x)| {
                        let s = |k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                        (en.clone(), (s("cls"), s("de"), s("fr"), x.get("base").and_then(Value::as_bool).unwrap_or(false)))
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// The official entry for a name the log gives (any language).
pub fn official_of(name: &str) -> Option<(&'static str, &'static (String, String, String, bool))> {
    let n = name.trim().to_lowercase();
    official().iter().find(|(en, (_, de, fr, _))| en.to_lowercase() == n || de.to_lowercase() == n || fr.to_lowercase() == n).map(|(en, v)| (en.as_str(), v))
}

/// 2.3.1: the classes to choose from (id, name in `lang`), by name.
pub fn base_classes(lang: &str) -> Vec<(&'static str, String)> {
    let mut v: Vec<(&'static str, String)> = official()
        .iter()
        .filter(|(_, x)| x.3)
        .map(|(en, (cls, de, fr, _))| (cls.as_str(), match lang { "en" => en, "fr" => fr, _ => de }.clone()))
        .collect();
    v.sort_by(|a, b| a.1.cmp(&b.1));
    v
}

/// The picture key of a class or Ascendancy (its English name, lower case,
/// dashes): /poe2/img/asc/<key>.webp or /poe2/img/klassen/<cls>.webp.
pub fn img_key(en: &str) -> String {
    en.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("-")
}

/// A class's id from its name in the log (German, English, French; also
/// the Ascendancies whose names builds.json leaves empty).
pub fn class_id(name: &str) -> Option<&'static str> {
    if let Some((_, (cls, _, _, _))) = official_of(name) {
        return ["warrior", "ranger", "huntress", "witch", "sorceress", "mercenary", "monk", "druid", "duelist", "shadow"].into_iter().find(|c| c == cls);
    }
    const NAMES: [(&str, &[&str]); 10] = [
        ("warrior", &["warrior", "krieger", "kriegerin", "guerrier", "titan", "titanin", "titane"]),
        ("ranger", &["ranger", "waldläuferin", "waldläufer", "rôdeuse", "rôdeur"]),
        ("huntress", &["huntress", "jägerin", "chasseresse"]),
        ("witch", &["witch", "hexe", "sorcière"]),
        ("sorceress", &["sorceress", "zauberin", "ensorceleuse", "stormweaver", "sturmweberin", "tisseuse de tempête", "disciple of varashta", "jüngerin varashtas", "jüngerin von varashta", "disciple de varashta"]),
        ("mercenary", &["mercenary", "söldner", "söldnerin", "mercenaire", "witchhunter", "hexenjäger", "hexenjägerin", "chasseur de sorcières", "chasseuse de sorcières"]),
        ("monk", &["monk", "mönch", "moine"]),
        ("druid", &["druid", "druide", "druidin"]),
        // Coming with 1.0 (no builds yet: "Builds folgen").
        // 2.1.40: and their Ascendancies (GGG's 1.0.0 patch notes; "Master at Arms" also written with dashes or "of").
        ("duelist", &["duelist", "duellant", "duellantin", "duelliste", "knight", "ritter", "chevalier", "master at arms", "master-at-arms", "master of arms", "waffenmeister", "maître d'armes", "maitre d'armes"]),
        ("shadow", &["shadow", "schatten", "ombre", "assassin", "assassine", "infiltrator", "infiltrateur", "spion"]),
    ];
    let n = name.trim().to_lowercase();
    NAMES.iter().find(|(_, ns)| ns.contains(&n.as_str())).map(|(id, _)| *id)
}

/// 2.2.0: the log names an Ascendancy (official name in German, English or French, e.g. „Infernalistin“,
/// "Infernalist", « Infernaliste »): after the first trial the level-up line says it instead of the base class.
pub fn is_ascendancy(name: &str) -> bool {
    !name.trim().is_empty() && !is_base_class(name) && class_id(name).is_some()
}

/// 2.2.0: the Ascendancy's English name for a name the log gives (any language).
pub fn ascendancy_en(name: &str) -> Option<&'static str> {
    official_of(name).filter(|(_, v)| !v.3).map(|(en, _)| en)
}

/// The log names a base class (not yet an Ascendancy).
pub fn is_base_class(name: &str) -> bool {
    if let Some((_, (_, _, _, base))) = official_of(name) {
        return *base;
    }
    const BASE: [&str; 26] = ["warrior", "krieger", "kriegerin", "guerrier", "ranger", "waldläuferin", "rôdeuse", "huntress", "jägerin", "chasseresse", "witch", "hexe", "sorcière", "sorceress", "zauberin", "ensorceleuse", "mercenary", "söldner", "söldnerin", "mercenaire", "monk", "mönch", "moine", "druid", "druide", "druidin"];
    BASE.contains(&name.trim().to_lowercase().as_str())
}

/// One build's progress for a character.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Progress {
    /// Ticked by hand ahead of the level: "n:<node id>", "g:<i>", "a:<trial>".
    pub ticked: BTreeSet<String>,
    /// Unticked by hand although the level says done.
    pub unticked: BTreeSet<String>,
    pub told_sections: BTreeSet<u32>,
    pub told_trials: BTreeSet<u32>,
    /// Trials done (ticked, or seen: the log names the Ascendancy).
    pub trials_done: BTreeSet<u32>,
    /// 2.2.0: points the log shows allocated (`log_on`) or taken back (`log_off`), keys "n:…"/"x:…" –
    /// recomputed from the log's net points (passives.rs `refresh`), never by hand. Hand ticks come first.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub log_on: BTreeSet<String>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub log_off: BTreeSet<String>,
    /// 2.2.0l: Ascendancy points the log shows spent (net, the whole log) – 0: none seen.
    #[serde(skip_serializing_if = "is_zero")]
    pub asc_spent: u32,
    /// 2.2.0m: the Ascendancy points the log shows allocated (net, the character's own Ascendancy, from 1.0 on) –
    /// the next point is the build's way's first one not among them.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub asc_on: BTreeSet<String>,
    /// 2.3.1: what each tick by place ("g:12", "x:1") stands for (keep.rs) – new build data moves it along.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub marks: BTreeMap<String, String>,
    /// 2.3.1: ticked steps the build has no more ("g:Volcano||1#1", keep.rs) – ticked again when they come back.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub gone: BTreeSet<String>,
    /// 2.4.0: points new on the build's way that the level had already passed (waymove.rs) – open until taken.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub fresh: BTreeSet<String>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// One character: its build and each build's progress.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Pick {
    pub slug: Option<String>,
    pub none: bool,
    /// Progress per build slug (TEST-14: switching lost it).
    pub builds: BTreeMap<String, Progress>,
    // 2.1.22's single progress, moved into `builds` on load.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub ticked: BTreeSet<String>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub told_sections: BTreeSet<u32>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub told_trials: BTreeSet<u32>,
    /// 2.1.52 (NACHFOLGER-RUECKNAHME.md): the build kept before the app moved it to a successor – it comes
    /// back by itself when loyd.gg has that build again. Cleared by a build picked by hand.
    #[serde(rename = "vorher", skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
}

/// 2.1.52: the four previews loyd.gg merged on 14.12. and restored at 13:40 (old slug, the successor 2.1.51
/// moved them to). A player 2.1.51 moved has no `vorher`: asked once (`ASKED_BACK_KEY`), never moved back silently.
pub const RESTORED: [(&str, &str); 4] = [
    ("duelist-knight-1-0", "charged-slash-knight"),
    ("shadow-infiltrator-1-0", "trap-infiltrator"),
    ("shadow-assassin-1-0", "blade-of-night-assassin"),
    ("huntress-ritualist-thorns-1-0", "thorns-ritualist"),
];

/// Setting: the question „Hattest du vorher …?“ was answered (once per user).
pub const ASKED_BACK_KEY: &str = "loyd.poe2.buildBackAsked";

impl Pick {
    /// 2.1.22's fields into the build they belonged to.
    pub fn migrate(&mut self) {
        if let Some(slug) = self.slug.clone() {
            if !self.ticked.is_empty() || !self.told_sections.is_empty() || !self.told_trials.is_empty() {
                let p = self.builds.entry(slug).or_default();
                p.ticked.append(&mut self.ticked);
                p.told_sections.append(&mut self.told_sections);
                p.told_trials.append(&mut self.told_trials);
            }
        }
    }

    pub fn progress(&mut self) -> Option<&mut Progress> {
        let slug = self.slug.clone()?;
        Some(self.builds.entry(slug).or_default())
    }
}

pub type Picks = BTreeMap<String, Pick>;

/// The picks file, any version (2.1.22 kept one progress per character).
pub fn read_picks(text: &str) -> Picks {
    let mut p: Picks = match serde_json::from_str(text) {
        Ok(p) => p,
        Err(e) => {
            crate::loyd::diag::line(&format!("poe2 build picks not read: {e}"));
            Picks::default()
        }
    };
    p.values_mut().for_each(Pick::migrate);
    p
}

fn t3<'a>(lang: &str, de: &'a str, en: &'a str, fr: &'a str) -> &'a str {
    match lang {
        "en" => en,
        "fr" => fr,
        _ => de,
    }
}

/// 2.1.43: the labels a build may carry (build-1-0.json `kennzeichen`).
pub const MARKS: [&str; 3] = ["vorschau", "community-favorit", "endgame-ziel"];

/// A label in the player's language.
pub fn mark_text(m: &str, lang: &str) -> Option<&'static str> {
    Some(match (m, lang) {
        ("community-favorit", "en") => "Community pick before launch",
        ("community-favorit", "fr") => "Favori de la communauté avant le lancement",
        ("community-favorit", _) => "Community-Favorit vor dem Start",
        ("vorschau", "en") => "Launch preview",
        ("vorschau", "fr") => "Aperçu de lancement",
        ("vorschau", _) => "Launch-Vorschau",
        ("endgame-ziel", "en") => "Endgame goal – not for the league start",
        ("endgame-ziel", "fr") => "Objectif de fin de jeu – pas pour le départ de ligue",
        ("endgame-ziel", _) => "Endgame-Ziel – kein Liga-Start",
        _ => return None,
    })
}

/// 2.1.43: the gem plan from the build's sections: the act (`akt`, else "Act N" in its title), the
/// level it starts at, each skill with its supports (`gruppen`), Spirit gems (`geist`), the switch
/// to the main skill (`hauptskill`). Only gems the game data knows or 1.0 brings (official_gem).
fn gem_plan(sections: &[&Value], f: &Fields) -> Vec<GemPlan> {
    let froms = fill_levels(&sections.iter().map(|s| pick(s, &f.from).and_then(Value::as_u64).map(|l| l as u32)).collect::<Vec<_>>());
    sections
        .iter()
        .zip(froms)
        .map(|(s, from)| {
            let title = Text::from(pick(s, &f.section));
            let act = s.get("akt").and_then(Value::as_u64).map(|a| a as u32).or_else(|| {
                let en = title.get("en").unwrap_or("");
                en.split_whitespace().skip_while(|w| !w.eq_ignore_ascii_case("act")).nth(1).and_then(|n| n.parse().ok())
            });
            let groups = s
                .get("gruppen")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|g| {
                    Some(GemGroup {
                        gem: official_gem(g.get("gemme"))?,
                        supports: g.get("unterstuetzungen").and_then(Value::as_array).into_iter().flatten().filter_map(|u| official_gem(Some(u))).filter(|t| !t.0.is_empty()).collect(),
                        spirit: g.get("geist").and_then(Value::as_bool).unwrap_or(false),
                    })
                })
                .collect();
            GemPlan { act, from, title, groups, main: s.get("hauptskill").and_then(Value::as_bool).unwrap_or(false) }
        })
        .collect()
}

/// 2.2.0: a plan section's supports, each once: its name, the skill it goes into, its uncut gem's level.
/// 2.4.0 (a player: skill and support gems clearer apart for beginners): what a gem of the build is, for its label –
/// "skill", "support", or not to be bought or found: "item" (from the item), "tree" (from the passive tree or the
/// Ascendancy), "weapon" (its plain attack). `linked`: it stands among a skill's supports (a skill inside a meta gem too).
pub fn gem_kind(t: &Text, linked: bool) -> &'static str {
    let en = t.get("en").unwrap_or("");
    if en.eq_ignore_ascii_case("weapon basic attack") {
        return "weapon";
    }
    match super::ownbuild::gem_kind(en, linked) {
        Some((_, 1)) => "tree",
        Some((_, 2)) => "item",
        Some((true, _)) => "support",
        Some((false, _)) => "skill",
        None if linked => "support",
        None => "skill",
    }
}

/// Not to be bought, found or cut: it comes with an item, the weapon or the tree.
pub fn given(kind: &str) -> bool {
    matches!(kind, "item" | "tree" | "weapon")
}

fn plan_supports(b: &Build, s: &GemPlan, lang: &str) -> Vec<Value> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for g in &s.groups {
        for u in &g.supports {
            let en = u.get("en").unwrap_or("").to_string();
            if seen.contains(&en) {
                continue;
            }
            seen.push(en.clone());
            out.push(json!({ "name": b.support_shown(&g.gem, u, lang), "into": super::gems10::shown(&g.gem, lang), "kind": gem_kind(u, true), "tier": super::cut::tier_of(&en, true).map(|t| t.0) }));
        }
    }
    out
}

/// 2.1.43: the plan for where the player is: the last section of this act or before (by act, else by level).
pub fn plan_for(b: &Build, act: u32, level: u32) -> Option<&GemPlan> {
    b.plan.iter().filter(|s| !s.groups.is_empty()).filter(|s| s.act.map_or(s.from <= level.max(1), |a| a <= act.max(1))).last().or_else(|| b.plan.iter().find(|s| !s.groups.is_empty()))
}

/// 2.1.43: an Ascendancy point with its choice ("Lessons in War → Forge of the Molten One").
fn asc_label(a: &AscStep, lang: &str) -> String {
    match &a.choice {
        Some(c) => format!("{} → {}", asc_name(&a.node, lang), name(c, lang)),
        None => asc_name(&a.node, lang),
    }
}

/// 2.1.41 (PoE2 1.0): our builds on the new tree (`build-1-0.json`): points replaced, notes,
/// first builds of the new classes. Used only with a tree from 1.0 on (baum.rs `is_1_0`).
pub const V10: &str = include_str!("../../../../src/data/poe2/build-1-0.json");

pub fn v10() -> &'static Value {
    static V: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    V.get_or_init(|| serde_json::from_str(V10).unwrap_or_default())
}

/// A point of `slug` 1.0 removed or changed (old id): `{ "neu": id or null, "sicher", "warum" }`.
fn replacement(slug: &str, old: &str) -> Option<&'static Value> {
    super::baum::get().is_1_0().then(|| v10()["builds"][slug]["punkte"].get(old)).flatten()
}

/// An Ascendancy passive of `slug` 1.0 removed (English name): `{ "neu", "id", "sicher" }`.
fn asc_replacement(slug: &str, en: &str) -> Option<&'static Value> {
    super::baum::get().is_1_0().then(|| v10()["builds"][slug]["aszendenz"].get(en)).flatten()
}

/// The build's 1.0 state: "vorschau", "veraendert", "vorlaeufig" or empty.
pub fn v10_status(slug: &str) -> String {
    if !super::baum::get().is_1_0() {
        return String::new();
    }
    if v10()["vorschau"].as_array().into_iter().flatten().any(|x| x["slug"] == slug) {
        return "vorschau".into();
    }
    v10()["builds"][slug]["status"].as_str().unwrap_or("").to_string()
}

/// 2.1.39: skills builds.json names otherwise than the game (`gemmen-namen.json`).
pub const GEM_NAMES: &str = include_str!("../../../../src/data/poe2/gemmen-namen.json");

fn gem_names() -> &'static Value {
    static N: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    N.get_or_init(|| serde_json::from_str(GEM_NAMES).unwrap_or_default())
}

const ATTRS: [&str; 3] = ["str", "dex", "int"];

/// 2.1.47 (Loyd: the tree said only "+5 Stärke | +5 Geschick | +5 Intelligenz"): every attribute point on
/// the way gets the attribute the build needs – from what its gems ask (game data: reqStr/reqDex/reqInt)
/// up to ten levels ahead, so a gem coming soon is prepared in time ("hier lieber Geschick"). The points
/// are shared in proportion to that need; only attributes the build names (loyd.gg "braucht") when it
/// names any. Says why: the gem that asks most.
pub fn choose_attributes(mut nodes: Vec<Node>, gems: &[GemStep], braucht: &[String]) -> Vec<Node> {
    let mut given = [0f64; 3];
    let mut k = 0f64;
    for n in nodes.iter_mut().filter(|n| n.attr.is_some()) {
        let level = n.point + 1;
        let mut need = [0f64; 3];
        let mut top: [Option<(f64, &GemStep)>; 3] = [None, None, None];
        for g in gems.iter().filter(|g| g.from <= level + 10) {
            let t = g.support.as_ref().unwrap_or(&g.gem);
            let Some(r) = super::fits::needs(t.get("en").unwrap_or("")) else { continue };
            let soon = if g.from > level { 1.5 } else { 1.0 };
            for i in 0..3 {
                let w = r[i] as f64 * soon;
                need[i] += w;
                if w > 0.0 && top[i].is_none_or(|(x, _)| w > x) {
                    top[i] = Some((w, g));
                }
            }
        }
        let allowed: Vec<usize> = (0..3).filter(|&i| if braucht.is_empty() { need[i] > 0.0 } else { braucht.iter().any(|b| b == ATTRS[i]) }).collect();
        let sum: f64 = allowed.iter().map(|&i| need[i]).sum();
        let pick = if sum > 0.0 {
            allowed.iter().copied().max_by(|&a, &b| (need[a] / sum * (k + 1.0) - given[a]).total_cmp(&(need[b] / sum * (k + 1.0) - given[b])).then(b.cmp(&a)))
        } else {
            allowed.first().copied()
        };
        let Some(i) = pick else { continue };
        given[i] += 1.0;
        k += 1.0;
        let (de, en, fr) = [("Stärke", "Strength", "Force"), ("Geschick", "Dexterity", "Dextérité"), ("Intelligenz", "Intelligence", "Intelligence")][i];
        n.attr = Some(ATTRS[i].to_string());
        n.name = Text(BTreeMap::from([("de".into(), format!("Attribut: {de}")), ("en".into(), format!("Attribute: {en}")), ("fr".into(), format!("Attribut : {fr}"))]));
        let to = |l: &str| n.why.get(l).map(str::to_string).unwrap_or_default();
        let way = |s: String| s.split_once(" – ").map(|(_, w)| format!(" – {w}")).or_else(|| (!s.is_empty()).then(|| format!(" – {s}"))).unwrap_or_default();
        let (wd, we, wf) = (way(to("de")), way(to("en")), way(to("fr")));
        n.why = match top[i] {
            Some((_, g)) => {
                let t = g.support.as_ref().unwrap_or(&g.gem);
                let gn = |l: &str| super::gems10::shown(t, l);
                if g.from > level {
                    Text(BTreeMap::from([
                        ("de".into(), format!("+5 {de} wählen – bald {} (ab Stufe {}){wd}", gn("de"), g.from)),
                        ("en".into(), format!("Pick +5 {en} – soon {} (from level {}){we}", gn("en"), g.from)),
                        ("fr".into(), format!("Choisis +5 {fr} – bientôt {} (dès le niveau {}){wf}", gn("fr"), g.from)),
                    ]))
                } else {
                    Text(BTreeMap::from([
                        ("de".into(), format!("+5 {de} wählen – {} braucht es{wd}", gn("de"))),
                        ("en".into(), format!("Pick +5 {en} – {} needs it{we}", gn("en"))),
                        ("fr".into(), format!("Choisis +5 {fr} – {} en a besoin{wf}", gn("fr"))),
                    ]))
                }
            }
            None => Text(BTreeMap::from([("de".into(), format!("+5 {de} wählen{wd}")), ("en".into(), format!("Pick +5 {en}{we}")), ("fr".into(), format!("Choisis +5 {fr}{wf}"))])),
        };
    }
    nodes
}

/// 2.1.47: the names the game data knows a skill by (`gemmen-namen.json`: its key, `en`, `spieldaten`),
/// for fits.rs. None: not in the list.
pub fn game_names_of(en: &str) -> Option<Vec<String>> {
    let all = gem_names()["namen"].as_object()?;
    let (k, n) = all.iter().find(|(k, n)| k.as_str() == en || n["en"].as_str() == Some(en))?;
    Some([Some(k.as_str()), n["en"].as_str(), n["spieldaten"].as_str()].into_iter().flatten().map(str::to_string).collect())
}

/// 2.1.38 (the guide must name only what the game has): a gem's name from
/// builds.json, checked against GGG's trade lists (DE/EN/FR, read 07.12.2026):
/// the names there are kept; those builds.json names otherwise ("Spectre" =
/// "Bind Spectre", "Companion" = "Tame Beast", "Skeletal Warrior" untranslated)
/// come from `gemmen-namen.json`. 2.1.39 (TEST-38: the game's planner tab was empty
/// for Skelettkrieger): "inoffiziell" alone does not drop a skill – only one the game
/// data does not know (not in `gemmen-namen.json`, no game id in `build-ids.json`).
/// 2.1.52: one build takes another's place only with the same main skill (`skills[0].en`) and Ascendancy
/// (`asc.en`, written with or without hyphens) – loyd.gg's rule for `nachfolger`.
pub fn same_build(a: &Value, b: &Value) -> bool {
    let skill = |x: &Value| x["skills"][0]["en"].as_str().map(|s| s.trim().to_lowercase());
    let asc = |x: &Value| x["asc"]["en"].as_str().map(|s| s.to_lowercase().replace('-', " ").split_whitespace().collect::<Vec<_>>().join(" "));
    skill(a).is_some() && skill(a) == skill(b) && asc(a).is_some() && asc(a) == asc(b)
}

/// 2.1.52 (1.0 gems the app's own data did not know yet, „Whirling Blades has no game id“): loyd.gg may give a
/// gem's game id and tier in builds.json itself (on `gemme` / `unterstuetzung`: `"spielId": "Metadata/Items/Gems/…"`,
/// `"stufe": 7` – 0 = not cut from an uncut gem, `"art": "fertigkeit" | "unterstuetzung" | "wille"`). Used only
/// where the app's own data (build-ids.json, gemmen-stufen.json) has nothing: a new build of loyd.gg then is
/// whole in the game's Build Planner and in Gemmenschneiden without an app update.
#[derive(Debug, Clone, Default)]
pub struct LiveGem {
    pub id: Option<String>,
    pub support: bool,
    pub tier: Option<u32>,
    /// "skill", "support" or "spirit" (cut.rs `Kind::key`).
    pub kind: &'static str,
}

fn live_gems() -> &'static std::sync::Mutex<BTreeMap<(String, bool), LiveGem>> {
    static L: std::sync::OnceLock<std::sync::Mutex<BTreeMap<(String, bool), LiveGem>>> = std::sync::OnceLock::new();
    L.get_or_init(Default::default)
}

/// What loyd.gg says of a gem (English name, lower case; `support`: as a support).
pub fn live_gem(en: &str, support: bool) -> Option<LiveGem> {
    let l = live_gems().lock().ok()?;
    l.get(&(en.to_lowercase(), support)).cloned()
}

/// 2.4.0: the game's id of a gem of the player's own build, when nothing says it yet (checked against the game data
/// in ownbuild.rs): the gem is then whole in the game's Build Planner too.
pub fn note_own_gem(en: &str, support: bool, spirit: bool, id: &str) {
    if let Ok(mut l) = live_gems().lock() {
        let g = l.entry((en.to_lowercase(), support)).or_insert(LiveGem { id: None, support, tier: None, kind: if support { "support" } else if spirit { "spirit" } else { "skill" } });
        g.id.get_or_insert_with(|| id.to_string());
    }
}

fn note_live_gem(v: Option<&Value>, support: bool) {
    let Some(v) = v else { return };
    let Some(en) = v.get("en").and_then(Value::as_str).filter(|e| !e.is_empty()) else { return };
    let id = v.get("spielId").and_then(Value::as_str).filter(|s| s.starts_with("Metadata/Items/Gem")).map(str::to_string);
    let tier = v.get("stufe").and_then(Value::as_u64).filter(|t| *t <= 20).map(|t| t as u32);
    if id.is_none() && tier.is_none() {
        return;
    }
    let kind = match v.get("art").and_then(Value::as_str) {
        Some("unterstuetzung") => "support",
        Some("wille") => "spirit",
        Some("fertigkeit") => "skill",
        _ if support => "support",
        _ => "skill",
    };
    if let Ok(mut l) = live_gems().lock() {
        l.insert((en.to_lowercase(), support), LiveGem { id, support, tier, kind });
    }
}

fn official_gem(v: Option<&Value>) -> Option<Text> {
    let t = Text::from(v);
    let en = t.get("en").unwrap_or("").to_string();
    if let Some(n) = gem_names()["namen"].get(&en) {
        let pick = |k: &str| n[k].as_str().unwrap_or("").to_string();
        return Some(Text(BTreeMap::from([("en".into(), pick("en")), ("de".into(), pick("de")), ("fr".into(), pick("fr"))])));
    }
    let unofficial = v.and_then(|x| x.get("inoffiziell")).and_then(Value::as_bool).unwrap_or(false);
    (!unofficial || super::buildfile::known_gem(&en)).then_some(t)
}

/// 2.1.40: an Ascendancy passive, marked when 1.0 removed it ("Gore Spike (in 1.0 entfernt)").
fn asc_name(t: &Text, lang: &str) -> String {
    format!("{}{}", name(t, lang), super::gems10::asc_mark(t.get("en").unwrap_or(""), lang))
}

fn name(t: &Text, lang: &str) -> String {
    t.get(lang).unwrap_or("?").to_string()
}

/// 2.1.46: loyd.gg's line without its number and the node's name ("1. „Loyal Hellhound“: dein Höllenhund;
/// …" → "Dein Höllenhund; …").
fn strip_number(s: &str) -> String {
    let mut t = s.trim();
    if let Some(i) = t.char_indices().take(90).find(|(i, c)| *c == ':' && t[..*i].ends_with(['“', '"', '»', '”', '\''])).map(|(i, _)| i) {
        t = t[i + 1..].trim();
    } else if let Some(i) = t.char_indices().take(90).find(|(i, _)| t[*i..].starts_with(" – ") && t[..*i].ends_with(['“', '"', '»', '”', '\''])).map(|(i, _)| i) {
        // 2.1.47: loyd.gg writes "1. „Loyaler Höllenhund“ – ein Feuer-Begleiter …" now.
        t = t[i + " – ".len()..].trim();
    }
    let mut c = t.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str())
}

fn tr(m: &BTreeMap<String, String>, lang: &str) -> String {
    m.get(lang).or_else(|| m.get("de")).cloned().unwrap_or_default()
}

/// 2.1.51: a new build loyd.gg marks „noch nicht von Loyd im Spiel getestet“ (its `neuHinweis` says so).
fn untested_of(b: &Value) -> bool {
    b.get("neu").and_then(Value::as_bool) == Some(true)
        && b.get("neuHinweis").is_some_and(|h| {
            h.get("de").and_then(Value::as_str).is_some_and(|t| t.contains("nicht von Loyd")) || h.get("en").and_then(Value::as_str).is_some_and(|t| t.contains("not yet tested"))
        })
}

impl Build {
    /// The level-says-done part: points up to level − 1; gems of a section
    /// once a later one has begun.
    fn auto_done(&self, key: &str, level: u32) -> bool {
        if let Some(id) = key.strip_prefix("n:") {
            // 2.1.47 (Vogti, Zuschauer: "immer einen Punkt zu weit"): at level L you have L − 1 points – the
            // points before are spent, point L − 1 is the one to take NOW (not already done).
            return self.nodes.iter().any(|n| n.id == id && n.point + 1 < level);
        }
        if let Some(i) = key.strip_prefix("g:").and_then(|i| i.parse::<usize>().ok()) {
            let Some(g) = self.gems.get(i) else { return false };
            return self.gems.iter().any(|o| o.from > g.from && o.from <= level);
        }
        false
    }

    pub fn done(&self, p: &Progress, key: &str, level: u32) -> bool {
        // By hand first, then the log (2.2.0), then the level.
        if p.ticked.contains(key) {
            return true;
        }
        if p.unticked.contains(key) {
            return false;
        }
        if p.log_on.contains(key) {
            return true;
        }
        if p.log_off.contains(key) || p.fresh.contains(key) {
            return false;
        }
        self.auto_done(key, level)
    }

    pub fn next_nodes(&self, p: &Progress, level: u32) -> Vec<&Node> {
        self.nodes.iter().filter(|n| !self.done(p, &format!("n:{}", n.id), level)).collect()
    }

    pub fn next_gems(&self, p: &Progress, level: u32) -> Vec<(usize, &GemStep)> {
        self.gems.iter().enumerate().filter(|(i, _)| !self.done(p, &format!("g:{i}"), level)).collect()
    }

    /// 2.1.47: does a support of the build fit its skill in 1.0 (fits.rs)? The other gems of the
    /// skill's group count too (a meta gem passes a support on to what is socketed in it).
    pub fn support_fit(&self, skill: &Text, support: &Text) -> super::fits::Fit {
        let en = skill.get("en").unwrap_or("");
        let with: Vec<&str> = self.plan.iter().flat_map(|s| &s.groups).filter(|g| g.gem.get("en") == Some(en)).flat_map(|g| &g.supports).filter_map(|t| t.get("en")).collect();
        super::fits::fits(en, support.get("en").unwrap_or(""), &with)
    }

    /// 2.1.47: a step not to cut – its support does not fit in 1.0, or 1.0 removed it.
    pub fn not_to_cut(&self, g: &GemStep) -> bool {
        g.support.as_ref().is_some_and(|s| super::gems10::removed(s.get("en").unwrap_or("")) || self.support_fit(&g.gem, s) == super::fits::Fit::No)
    }

    /// 2.4.0: what the step gets: its gem, or the support to link.
    pub fn step_kind(g: &GemStep) -> &'static str {
        g.support.as_ref().map_or_else(|| gem_kind(&g.gem, false), |s| gem_kind(s, true))
    }

    /// 2.4.0: a gem to cut or buy next – it fits, and does not come with an item or the tree.
    pub fn to_get(&self, g: &GemStep) -> bool {
        !self.not_to_cut(g) && !given(Self::step_kind(g))
    }

    /// A support's name in the plan, marked when it does not fit its skill in 1.0.
    fn support_shown(&self, skill: &Text, support: &Text, lang: &str) -> String {
        let s = super::gems10::shown(support, lang);
        if self.support_fit(skill, support) == super::fits::Fit::No {
            return format!("{s}{}", super::fits::mark(&super::gems10::shown(skill, lang), lang));
        }
        s
    }

    fn step_text(&self, g: &GemStep, lang: &str) -> String {
        match &g.support {
            // 2.1.47: never "Verbinde" a support that cannot be socketed there – said plainly, not hidden.
            Some(s) if self.support_fit(&g.gem, s) == super::fits::Fit::No => format!(
                "⚠️ {} {} {} – {}",
                super::gems10::shown(s, lang),
                t3(lang, "passt in 1.0 nicht auf", "doesn’t fit in 1.0:", "ne va pas en 1.0 sur"),
                super::gems10::shown(&g.gem, lang),
                t3(lang, "nicht schneiden", "don’t cut it", "ne la taille pas")
            ),
            // 2.4.0: never „Neu: …“ for a skill nobody can buy – where it comes from.
            None if given(gem_kind(&g.gem, false)) => {
                let from = match gem_kind(&g.gem, false) {
                    "tree" => t3(lang, "kommt aus dem Passivbaum, nicht kaufen", "comes from the passive tree, don’t buy it", "vient de l’arbre passif, ne l’achète pas"),
                    "weapon" => t3(lang, "kommt von der Waffe, nicht kaufen", "comes from the weapon, don’t buy it", "vient de l’arme, ne l’achète pas"),
                    _ => t3(lang, "kommt vom Gegenstand, nicht kaufen", "comes from the item, don’t buy it", "vient de l’objet, ne l’achète pas"),
                };
                format!("{} – {from}", super::gems10::shown(&g.gem, lang))
            }
            _ => Self::gem_text(g, lang),
        }
    }

    fn gem_text(g: &GemStep, lang: &str) -> String {
        match &g.support {
            // 2.1.40: renamed or removed in 1.0 – marked, never hidden (gems10.rs).
            Some(s) => format!("{} {} {} {}", t3(lang, "Verbinde", "Link", "Lie"), super::gems10::shown(s, lang), t3(lang, "mit", "to", "à"), super::gems10::shown(&g.gem, lang)),
            None => format!("{} {}", t3(lang, "Neu:", "New:", "Nouveau :"), super::gems10::shown(&g.gem, lang)),
        }
    }

    /// The next Ascendancy node: 2.2.0l (Loyd: „Loyaler Höllenhund“ taken first, the card said „Aszendenz 3“) the
    /// first of the build's order not taken yet – whatever order the player took them in. With its place in the
    /// build's order (the trial it belongs to there).
    pub fn next_asc(&self, p: &Progress) -> Option<(u32, Vec<&Text>)> {
        let i = (0..self.asc_steps.len()).find(|i| !Self::asc_taken(p, *i))?;
        Some((self.asc_steps[i].trial, vec![&self.asc_steps[i].node]))
    }

    /// The first trial not done yet (its reminder and tick).
    pub fn next_trial(&self, p: &Progress) -> Option<u32> {
        self.asc_steps.iter().map(|a| a.trial).filter(|t| !p.trials_done.contains(t)).min()
    }

    /// 2.1.46 (Loyd live: two Ascendancy points after the Trial of the Sekhemas, the card already said
    /// "Aszendenz 2"): a node counts as taken only when ticked ("x:<i>"); the first one not taken of a
    /// trial done is the one to take now.
    pub fn asc_taken(p: &Progress, i: usize) -> bool {
        let k = format!("x:{i}");
        p.ticked.contains(&k) || (p.log_on.contains(&k) && !p.unticked.contains(&k))
    }

    /// The points the trials done gave (two each) and not yet spent on our nodes, and the nodes to take
    /// now (in the build's order, only of trials done).
    pub fn asc_open(&self, p: &Progress) -> (u32, Vec<usize>) {
        let earned = 2 * p.trials_done.len() as u32;
        let taken = (0..self.asc_steps.len()).filter(|i| Self::asc_taken(p, *i)).count() as u32;
        // 2.2.0l: the log shows the points spent (small ones too): free = the trials' minus those; the nodes to take
        // are the build's first ones not taken, in its order (any trial – the player may take them in another).
        if p.asc_spent > 0 {
            let points = earned.saturating_sub(p.asc_spent.max(taken));
            let open: Vec<usize> = if points == 0 { Vec::new() } else { (0..self.asc_steps.len()).filter(|i| !Self::asc_taken(p, *i)).collect() };
            return (points, open);
        }
        let open: Vec<usize> = self.asc_steps.iter().enumerate().filter(|(i, a)| p.trials_done.contains(&a.trial) && !Self::asc_taken(p, *i)).map(|(i, _)| i).collect();
        let points = if open.is_empty() { 0 } else { earned.saturating_sub(taken).max(1) };
        (points, open)
    }
}

/// What the level up to `level` brings, as one short note (None: nothing),
/// remembering which gem sections and trials were told about.
pub fn level_up_note(bs: &Builds, b: &Build, p: &mut Progress, level: u32, lang: &str) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    let spent = level.saturating_sub(1);
    if let Some(n) = b.next_nodes(p, level).first() {
        let to_go = n.point.saturating_sub(spent);
        parts.push(if to_go <= 1 {
            format!("{} {}", t3(lang, "Passivpunkt: Nimm als Nächstes", "Passive point: take next", "Point passif : prends ensuite"), name(&n.name, lang))
        } else {
            format!("{} {to_go} {} {}", t3(lang, "Passivpunkt:", "Passive point:", "Point passif :"), t3(lang, "Punkte Richtung", "points towards", "points vers"), name(&n.name, lang))
        });
    }
    let sections: BTreeSet<u32> = b.gems.iter().map(|g| g.from).filter(|f| *f <= level && !p.told_sections.contains(f)).collect();
    if let Some(&from) = sections.iter().max() {
        p.told_sections.extend(sections.iter().copied());
        // 2.4.0: only gems to cut – not the skill a sceptre brings along.
        let new: Vec<&GemStep> = b.gems.iter().filter(|g| g.from == from && !given(Build::step_kind(g))).collect();
        if let Some(first) = new.first() {
            let more = new.len().saturating_sub(1);
            let mut s = b.step_text(first, lang);
            if more > 0 {
                s.push_str(&format!(" (+{more} {})", t3(lang, "weitere", "more", "autres")));
            }
            s.push_str(t3(lang, " – aus ungeschnittenen Gemmen schneiden", " – cut them from uncut gems", " – à tailler dans des gemmes brutes"));
            parts.push(s);
        }
    }
    for t in [1u32, 2, 3, 4] {
        // 2.2.0n: not once the log shows Ascendancy points spent (the trial count would be a guess).
        if p.asc_spent == 0 && level >= bs.trial_level(t) && !p.told_trials.contains(&t) && !p.trials_done.contains(&t) {
            p.told_trials.insert(t);
            let nodes: Vec<String> = b.asc_steps.iter().filter(|a| a.trial == t).map(|a| asc_name(&a.node, lang)).collect();
            if !nodes.is_empty() {
                parts.push(format!("{} {t}: {} {}", t3(lang, "Aszendenz", "Ascendancy", "Ascendance"), t3(lang, "nimm", "take", "prends"), nodes.join(", ")));
            }
        }
    }
    (!parts.is_empty()).then(|| format!("{} {level} – {}", t3(lang, "Stufe", "Level", "Niveau"), parts.join(" · ")))
}

/// A build picked now (or picked again: its progress stays): what lies
/// before `level` is not told again.
pub fn picked(bs: &Builds, b: &Build, pick: &mut Pick, level: u32) {
    pick.slug = Some(b.slug.clone());
    pick.none = false;
    // 2.1.52: picked by hand – never moved back to an old one.
    pick.before = None;
    let p = pick.builds.entry(b.slug.clone()).or_default();
    p.told_sections.extend(b.gems.iter().map(|g| g.from).filter(|f| *f <= level));
    p.told_trials.extend([1u32, 2, 3, 4].into_iter().filter(|t| level >= bs.trial_level(*t)));
}

/// A tick on the card: done ↔ not done.
pub fn toggle(b: &Build, p: &mut Progress, key: &str, level: u32) {
    if let Some(t) = key.strip_prefix("a:").and_then(|t| t.parse::<u32>().ok()) {
        if !p.trials_done.remove(&t) {
            p.trials_done.insert(t);
        }
        return;
    }
    // 2.1.46: an Ascendancy node taken (✓ "Genommen"), or not.
    if key.starts_with("x:") {
        if !p.ticked.remove(key) {
            p.ticked.insert(key.to_string());
        }
        return;
    }
    if b.done(p, key, level) {
        p.ticked.remove(key);
        // 2.1.47: ↺ always undoes it – also a point ticked AND reached by the level.
        if b.done(p, key, level) {
            p.unticked.insert(key.to_string());
        }
    } else {
        p.unticked.remove(key);
        p.ticked.insert(key.to_string());
    }
}

/// 2.1.47: "← Zurück": the last point done is open again (the next point is that one).
pub fn back(b: &Build, p: &mut Progress, level: u32) {
    if let Some(n) = b.nodes.iter().filter(|n| b.done(p, &format!("n:{}", n.id), level)).max_by_key(|n| n.point) {
        let key = format!("n:{}", n.id);
        toggle(b, p, &key, level);
    }
}

/// 2.3.1 (a wrong ✓ and the gem was gone): the gem „←“ opens again – the last one done before the one shown now (so the
/// arrow always changes what is shown), else the last one done at all. None: nothing to go back to.
pub fn gem_before(b: &Build, p: &Progress, level: u32) -> Option<usize> {
    let done = |i: &usize| b.done(p, &format!("g:{i}"), level);
    let now = (0..b.gems.len()).find(|i| !done(i)).unwrap_or(b.gems.len());
    now.checked_sub(1).or_else(|| (0..b.gems.len()).rev().find(done))
}

/// "←" at the gems: also hours later, and for one the level had passed.
pub fn gem_back(b: &Build, p: &mut Progress, level: u32) {
    if let Some(i) = gem_before(b, p, level) {
        toggle(b, p, &format!("g:{i}"), level);
    }
}

/// 2.3.1: „So spielst du den Build“: loyd.gg's words, the sentences about bosses apart from the rest (nothing is changed
/// or left out; a text whose first sentence already speaks of bosses stays whole).
pub fn play_json(b: &Build, lang: &str) -> Value {
    let Some(text) = b.play.get(lang).map(str::trim).filter(|t| !t.is_empty()) else { return Value::Null };
    let mut sentences: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        cur.push(c);
        if matches!(c, '.' | '!' | '?') && it.peek() == Some(&' ') {
            sentences.push(std::mem::take(&mut cur).trim().to_string());
        }
    }
    if !cur.trim().is_empty() {
        sentences.push(cur.trim().to_string());
    }
    let boss = |s: &String| s.to_lowercase().contains("boss");
    if sentences.first().is_none_or(boss) || !sentences.iter().any(boss) {
        return json!({ "all": text });
    }
    // Once a sentence speaks of bosses, the ones after it go on about them.
    let at = sentences.iter().position(boss).unwrap_or(sentences.len());
    json!({ "packs": sentences[..at].join(" "), "bosses": sentences[at..].join(" ") })
}

/// "Ich bin weiter" (quest points ahead): the next point ticked.
pub fn ahead(b: &Build, p: &mut Progress, level: u32) {
    if let Some(n) = b.next_nodes(p, level).first() {
        let key = format!("n:{}", n.id);
        p.ticked.insert(key);
    }
}

/// The card's build part, in `lang`.
pub fn card_json(bs: &Builds, b: &Build, p: &Progress, level: u32, act: u32, lang: &str) -> Value {
    let nodes = b.next_nodes(p, level);
    let gems = b.next_gems(p, level);
    let node_json = |n: &Node| json!({ "key": format!("n:{}", n.id), "name": name(&n.name, lang), "point": n.point, "keystone": n.keystone, "why": n.why.get(lang), "icon": icon_url(&n.icon), "unofficial": n.unofficial && lang == "de", "attr": n.attr.as_deref().filter(|a| !a.is_empty()) });
    let gem_json = |(i, g): &(usize, &GemStep)| json!({ "key": format!("g:{i}"), "text": b.step_text(g, lang), "from": g.from, "support": g.support.is_some(), "kind": Build::step_kind(g), "why": g.why.get(lang), "icon": icon_url(&g.icon) });
    // The next steps, and the last two done (to untick).
    let mut steps: Vec<(u32, Value)> = Vec::new();
    for n in nodes.iter().take(3) {
        steps.push((n.point + 1, json!({ "key": format!("n:{}", n.id), "text": format!("{} {}", t3(lang, "Passivpunkt:", "Passive point:", "Point passif :"), name(&n.name, lang)), "level": n.point + 1, "done": false, "attr": n.attr.as_deref().filter(|a| !a.is_empty()) })));
    }
    for g in gems.iter().take(3) {
        steps.push((g.1.from, json!({ "key": format!("g:{}", g.0), "text": b.step_text(g.1, lang), "level": g.1.from, "done": false })));
    }
    steps.sort_by_key(|(l, _)| *l);
    steps.truncate(3);
    // 2.1.47 (Loyd live: above "danach Fressrausch I", below "Loyalität"): the gem to cut next is always
    // among the next steps, so the cut line and the steps say the same.
    if let Some(first) = gems.iter().find(|(_, g)| b.to_get(g)) {
        let key = format!("g:{}", first.0);
        if !steps.iter().any(|(_, v)| v["key"] == key.as_str()) {
            if steps.len() >= 3 {
                steps.pop();
            }
            steps.push((first.1.from, json!({ "key": key, "text": b.step_text(first.1, lang), "level": first.1.from, "done": false })));
            steps.sort_by_key(|(l, _)| *l);
        }
    }
    let done_nodes: Vec<&Node> = b.nodes.iter().filter(|n| b.done(p, &format!("n:{}", n.id), level)).collect();
    let browse: Vec<Value> = {
        // 2.4.0: by place, not by number – two weapon sets share theirs.
        let at = nodes.first().and_then(|f| b.nodes.iter().position(|n| n.id == f.id)).unwrap_or(b.nodes.len());
        let (before, after) = b.nodes.split_at(at);
        let after = after.iter().take(8);
        before[before.len().saturating_sub(5)..]
            .iter()
            .chain(after)
            .map(|n| {
                let mut v = node_json(n);
                v["done"] = json!(b.done(p, &format!("n:{}", n.id), level));
                v["level"] = json!(n.point + 1);
                v
            })
            .collect()
    };
    let recent: Vec<Value> = done_nodes.iter().rev().take(2).rev().map(|n| json!({ "key": format!("n:{}", n.id), "text": format!("{} {}", t3(lang, "Passivpunkt:", "Passive point:", "Point passif :"), name(&n.name, lang)), "level": n.point + 1, "done": true })).collect();
    // Ascendancy: the next nodes, and a reminder when its trial is due here.
    // 2.1.46: Ascendancy points to spend now – the node, what it does, how to find it, what comes after.
    // 2.2.0m (Loyd's test: „Du hast 1 Aszendenzpunkt“ with 0 in the game): never a number of points – the app cannot
    // know how many the trials gave. With the Ascendancy's lines in Client.txt the next point is the build's way's
    // first one not allocated there (small points too), never a hand tick; without them, as before by the ticks.
    let way = super::buildfile::asc_way(b);
    let from_log = !p.asc_on.is_empty();
    let log_next = if from_log { way.iter().position(|id| !p.asc_on.contains(id)) } else { None };
    let (_, open) = b.asc_open(p);
    let asc_now = if from_log {
        log_next.map(|i| {
            let id = &way[i];
            let small = !id.contains("Notable");
            let step = b.asc_steps.iter().position(|a| a.id.and_then(|n| super::buildfile::asc_game_id(b, n)).as_deref() == Some(id.as_str()));
            let nm = |x: &str| super::buildfile::asc_node_name(b, x, lang);
            let toward = way[i..].iter().find(|x| x.contains("Notable")).map(|x| nm(x));
            let after = way[i + 1..].iter().find(|x| x.contains("Notable") && !p.asc_on.contains(*x)).map(|x| nm(x)).filter(|_| !small);
            let a = step.map(|j| &b.asc_steps[j]);
            json!({
                // Umbau 2: the circle as a small sketch (the game lights no way in it).
                "sketch": super::buildfile::asc_sketch(b, &p.asc_on, id, lang),
                "node": nm(id), "small": small, "toward": if small { toward } else { None }, "log": true,
                "search": nm(id),
                "choice": a.and_then(|a| a.choice.as_ref().map(|c| name(c, lang))),
                "why": a.and_then(|a| a.why.get(lang).or_else(|| a.why.get("de")).map(|s| strip_number(s))),
                "after": after,
            })
        })
    } else {
        open.first().map(|&i| {
        let a = &b.asc_steps[i];
        let after = open.get(1).copied().or_else(|| (i + 1..b.asc_steps.len()).find(|j| !Build::asc_taken(p, *j))).map(|j| asc_label(&b.asc_steps[j], lang));
        // Umbau 2: the sketch – the build's points ticked as taken (no log lines yet).
        let on: BTreeSet<String> = (0..b.asc_steps.len()).filter(|j| Build::asc_taken(p, *j)).filter_map(|j| b.asc_steps[j].id.and_then(|n| super::buildfile::asc_game_id(b, n))).collect();
        let sketch = a.id.and_then(|n| super::buildfile::asc_game_id(b, n)).and_then(|id| super::buildfile::asc_sketch(b, &on, &id, lang));
        json!({
            "sketch": sketch,
            "key": format!("x:{i}"), "trial": a.trial, "node": asc_label(a, lang),
            // What to type into the game's search: the node's name as the game shows it (German names when the game is German).
            "search": asc_name(&a.node, lang).split(" (").next().unwrap_or("").to_string(),
            "choice": a.choice.as_ref().map(|c| name(c, lang)),
            "why": a.why.get(lang).or_else(|| a.why.get("de")).map(|s| strip_number(s)),
            "after": after,
        })
        })
    };
    let asc = b.next_asc(p).map(|(place, _)| {
        // 2.2.0l: the node is the build's first not taken; the reminder and its tick are the first trial not done.
        let first = (0..b.asc_steps.len()).find(|i| !Build::asc_taken(p, *i)).unwrap_or(0);
        let trial = b.next_trial(p).unwrap_or(place);
        let t = bs.trials.iter().find(|x| x.nr == trial).filter(|_| b.next_trial(p).is_some());
        // 2.2.0n (Loyd: 3 points spent, none free – how many a trial gives in 1.0 is not known): once the log
        // shows points spent, which trial comes next is a guess – no reminder then.
        let due = p.asc_spent == 0 && t.is_some_and(|t| (t.act > 0 && act >= t.act) || level >= t.level);
        json!({
            // 2.1.43: with the choice where the game asks for one.
            "trial": place, "key": format!("a:{trial}"), "nodes": vec![asc_label(&b.asc_steps[first], lang)],
            "due": due, "trialName": t.map(|t| tr(&t.name, lang)), "where": t.map(|t| tr(&t.place, lang)),
            // TEST-19: a real picture, not a diamond: the node's own (when
            // builds.json has one), else the Ascendancy's portrait.
            "icon": icon_url(&b.asc_steps[first].icon)
                .or_else(|| icon_url(&format!("/img/poe2/asc/{}.webp", img_key(b.asc.get("en").unwrap_or(""))))),
        })
    });
    json!({
        // 2.1.39: its name in the game (the Gemmenschneiden tab), said in the card.
        // 2.1.43: the labels, the gems for this act, the Ascendancy in order (with the choices).
        "marks": b.marks.iter().filter_map(|m| mark_text(m, lang)).collect::<Vec<_>>(),
        "plan": plan_for(b, act, level).map(|s| json!({
            "title": s.title.get(lang), "main": s.main,
            "groups": s.groups.iter().map(|g| json!({ "gem": super::gems10::shown(&g.gem, lang), "supports": g.supports.iter().map(|u| b.support_shown(&g.gem, u, lang)).collect::<Vec<_>>(), "spirit": g.spirit })).collect::<Vec<_>>(),
            // 2.2.0 (a player, for beginners: skill and support gems apart – which uncut gem gives which): skills and
            // supports in two lists, each with the level of the uncut gem to cut it from (0: not cut – a weapon or item).
            "skills": s.groups.iter().map(|g| json!({ "name": super::gems10::shown(&g.gem, lang), "kind": gem_kind(&g.gem, false), "tier": super::cut::tier_of(g.gem.get("en").unwrap_or(""), false).map(|t| t.0), "spirit": g.spirit })).collect::<Vec<_>>(),
            "supports": plan_supports(b, s, lang),
            // A later switch to the main skill: from which section.
            "mainAt": b.plan.iter().find(|x| x.main && x.from > s.from).map(|x| x.title.get(lang)),
        })),
        "ascAll": b.asc_steps.iter().enumerate().map(|(i, a)| json!({ "trial": a.trial, "text": asc_label(a, lang), "done": Build::asc_taken(p, i) })).collect::<Vec<_>>(),
        "ascNow": asc_now,
        // 2.1.47: the Ascendancy's page on loyd.gg (a small link at the banner).
        "ascPage": super::lexikon::asc_page(&b.cls, b.asc.get("en").unwrap_or("")),
        // 2.1.46 (Loyd live): the order to cut – one gem, then the next (the support to link, or the new skill).
        // 2.1.47: never a support that does not fit or 1.0 removed (it stays in the steps, marked).
        "cutKind": gems.iter().find(|(_, g)| b.to_get(g)).map(|(_, g)| Build::step_kind(g)),
        "cutNext": gems.iter().filter(|(_, g)| b.to_get(g)).take(3).map(|(_, g)| super::gems10::shown(g.support.as_ref().unwrap_or(&g.gem), lang)).collect::<Vec<_>>(),
        "untested": b.untested,
        "slug": b.slug, "v10": super::buildfile::v10_shown(b, lang), "title": b.title.get(lang), "gameName": super::buildfile::short_name(b, lang), "url": b.url, "note": bs.note.get(lang), "cls": b.cls, "asc": b.asc.get(lang),
        // 2.1.47: "free": a point is there to take now (the level gave it, not ticked yet).
        "node": nodes.first().map(|n| { let mut v = node_json(n); v["free"] = json!(n.point < level); v }), "gem": gems.first().map(gem_json),
        // 2.3.1: „←“ at the gems, and how the build is played.
        "gemBack": gem_before(b, p, level).is_some(),
        "play": play_json(b, lang),
        // 2.1.47: ‹ › to look at the points before and after without changing anything.
        "browse": browse,
        "steps": recent.into_iter().chain(steps.into_iter().map(|(_, v)| v)).collect::<Vec<_>>(),
        // Points as the game counts them (TEST-15: "bei Punkt 17" but "Punkt 3
        // von 22"): spent ≈ level − 1, or further when ticked ahead.
        "progress": {
            // 2.2.0 (Loyd: „Punkt 89 von 99“ next to „Nächster Punkt … bei Punkt 27“): from the next point,
            // the same the card names – never past it.
            "points": nodes.first().map_or(b.points_total, |n| n.point.saturating_sub(1).max(level.saturating_sub(1)).min(n.point)).min(b.points_total.max(1)),
            "pointsTotal": b.points_total.max(b.nodes.last().map_or(0, |n| n.point)),
            "section": sections_begun(b, level), "sections": sections_all(b),
        },
        "img": img_key(b.asc.get("en").unwrap_or("")), "clsImg": b.cls,
        "asc": asc, "ascName": b.asc.get(lang),
        // 2.4.0: loyd.gg does not know an own build.
        "tree": (!super::ownbuild::is_own(&b.slug)).then(|| tree_url(&b.slug, level, lang)),
        // 2.1.38: the way in the passive tree, numbered, around the next point, and where it goes.
        "way": super::baum::get().drawing(&b.cls, &b.nodes, nodes.first().copied(), lang),
        "small": nodes.first().map(|n| n.small),
        // The next gems for the vendor search (builds.rs vendor_search).
        "short": { "node": nodes.first().map(|n| name(&n.name, lang)), "gem": gems.iter().find(|(_, g)| b.to_get(g)).map(|(_, g)| super::gems10::shown(g.support.as_ref().unwrap_or(&g.gem), lang)) },
    })
}

fn sections_all(b: &Build) -> usize {
    b.gems.iter().map(|g| g.from).collect::<BTreeSet<_>>().len()
}

fn sections_begun(b: &Build, level: u32) -> usize {
    b.gems.iter().map(|g| g.from).filter(|f| *f <= level).collect::<BTreeSet<_>>().len()
}

/// Fetch from loyd.gg; Ok(true): a new copy kept.
pub fn download(dir: &Path, f: &Fields) -> Result<bool, String> {
    let text = fetch_first(&URLS, |t| Builds::parse(t, f).is_some())?;
    keep(dir, "poe2-builds.json", &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2.1.52b (TEST-52: „Impale Magnitude and Poison Damage“ in English on the Spion's way): every point of
    /// every build in German where the game's German client has a name (loyd.gg baum-text.de.json, 2.1.53: 1138
    /// names more). Only points the German client names nowhere stay English.
    #[test]
    fn no_english_point_name_where_a_german_one_exists() {
        let bs = builds();
        let tree: Value = serde_json::from_str(super::super::baum::BUILT_IN).unwrap();
        let mut english = std::collections::BTreeSet::new();
        for b in &bs.builds {
            for n in b.nodes.iter().filter(|n| n.attr.is_none()) {
                let en = n.name.get("en").unwrap_or("");
                let de = n.name.get("de").unwrap_or("");
                if let Some(off) = tree["namen"][en][0].as_str() {
                    assert!(de.starts_with(off), "{}: „{en}“ has the German „{off}“, shows „{de}“", b.slug);
                }
                if de == en {
                    english.insert(en.to_string());
                }
            }
        }
        assert!(english.len() <= 35, "{} {english:?}", english.len());
        let spion = bs.get("blade-vortex-infiltrator").unwrap();
        assert!(spion.nodes.iter().any(|n| n.name.get("en") == Some("Thorns") && n.name.get("de") == Some("Dornen")) || bs.builds.iter().flat_map(|b| &b.nodes).any(|n| n.name.get("en") == Some("Thorns") && n.name.get("de") == Some("Dornen")));
    }

    /// 2.1.51c (Meldung 1, 14.12.): loyd.gg's LIVE builds.json (read only, a copy given by path): what the
    /// picker of a Shadow shows and whether another build can be picked from an old preview.
    #[test]
    #[ignore]
    fn live_builds_from_a_preview() {
        let Ok(path) = std::env::var("LOYD_LIVE_BUILDS") else { return };
        let text = std::fs::read_to_string(path).unwrap();
        let bs = Builds::parse(&text, &serde_json::from_str(BUILT_IN_FIELDS).unwrap()).expect("live builds parse");
        println!("1.0 tree: {}", super::super::baum::get().is_1_0());
        println!("all: {}", bs.builds.iter().map(|b| b.slug.as_str()).collect::<Vec<_>>().join(" "));
        for c in ["Schatten", "Shadow", "Assassine", ""] {
            println!("{c:?}: {}", bs.for_class(c).iter().map(|b| b.slug.as_str()).collect::<Vec<_>>().join(" "));
            println!("  picker: {}", bs.picker_json(c, "de")["builds"].as_array().unwrap().iter().map(|b| b["slug"].as_str().unwrap_or("?")).collect::<Vec<_>>().join(" "));
        }
        println!("old one there: {}", bs.get("shadow-assassin-1-0").is_some());
        for b in bs.for_class("Schatten") { println!("  {} -> {} / {}", b.slug, super::super::buildfile::short_name(b, "de"), super::super::buildfile::file_name(&b.slug)); }
    }

    fn builds() -> Builds {
        Builds::parse(BUILT_IN, &serde_json::from_str(BUILT_IN_FIELDS).unwrap()).expect("built-in builds")
    }

    /// 2.1.41 (TEST-41): on the 1.0 tree the points 1.0 removed are replaced and shown as
    /// "1.0: vorläufig", the builds whose core changed (crit sources gone) get a friendly note,
    /// none is removed; Duelist and Shadow get a first build (Launch-Vorschau) while loyd.gg has none.
    #[test]
    fn builds_on_the_1_0_tree() {
        if !super::super::baum::get().is_1_0() {
            return;
        }
        let bs = builds();
        assert!(bs.builds.len() >= 21, "no build removed");
        let p = bs.get("poisonburst-arrow-pathfinder").unwrap();
        assert_eq!(p.v10, "veraendert");
        let dose = p.nodes.iter().find(|n| n.id == "46182" && !n.small).expect("Intense Dose replaces Heartstopping");
        // 2.1.47: loyd.gg moved its builds to the 1.0 tree itself (12.12.) – its own words, its own note.
        assert!(super::super::buildfile::v10_shown(p, "de").is_some_and(|n| n.contains("Gift")), "{:?}", p.v10_text);
        assert_eq!(dose.name.get("en"), Some("Intense Dose"));
        assert!(!p.nodes.iter().any(|n| ["38537", "39369", "13407"].contains(&n.id.as_str())), "removed points gone");
        assert!(!p.nodes.iter().any(|n| !n.small && n.name.get("en") == Some("Oath of the Brotherhood")), "no stealth point as a goal of a bow build");
        for (slug, id, kind) in [("twister-spirit-walker", "56493", "vorlaeufig"), ("lightning-spear-amazon", "19337", "vorlaeufig"), ("ice-strike-invoker", "55835", "veraendert"), ("bonestorm-blood-mage", "23738", "veraendert")] {
            let b = bs.get(slug).unwrap();
            assert_eq!(b.v10, kind, "{slug}");
            assert!(b.nodes.iter().any(|n| n.id == id && !n.small), "{slug}");
        }
        assert_eq!(bs.get("boneshatter-titan").unwrap().v10, "", "unchanged builds: no note");
        // GGG's 1.0 export reused old ids for OTHER points: every point shown (and in the game's
        // planner, buildfile.rs) is the one the build means – id AND name, never another one.
        let tree = super::super::baum::get();
        for b in &bs.builds {
            for n in b.nodes.iter().filter(|n| !n.small) {
                assert!(tree.known_as(n.id.parse().unwrap(), n.name.get("en").unwrap_or("")), "{}: {} {:?}", b.slug, n.id, n.name);
            }
            for gone in ["Distracting Presence", "Splintering Force", "True Strike", "For the Jugular", "Deadly Force", "Serrated Edges", "Dance with Death"] {
                assert!(!b.nodes.iter().any(|n| n.name.get("en") == Some(gone)), "{}: {gone}", b.slug);
            }
        }
        let grenade = bs.get("grenade-mercenary").unwrap();
        assert_eq!(grenade.v10, "vorlaeufig");
        assert!(grenade.nodes.iter().any(|n| n.id == "8810" && !n.small), "Multitasking for Distracting Presence");
        assert!(!grenade.nodes.iter().any(|n| n.id == "44765" && !n.small), "not Momentum (the old id's new point)");
        let skel = bs.get("minion-army-infernalist").unwrap();
        assert_eq!(skel.v10, "", "a safe replacement: no note");
        let armed = skel.nodes.iter().find(|n| n.id == "49088" && !n.small).expect("Armed Force");
        assert!(armed.why.get("de").unwrap().starts_with("Ersatz für „Splintering Force“"), "{:?}", armed.why);
        assert!(bs.get("shield-wall-warbringer").unwrap().nodes.iter().any(|n| n.id == "44765" && n.name.get("en") == Some("Momentum")), "moved: Momentum at its new id");
        let blood = bs.get("bonestorm-blood-mage").unwrap();
        let third = blood.asc_steps.iter().find(|a| a.trial == 3).expect("trial 3 kept");
        // 2.1.52: loyd.gg's build names its own trial-3 point (it changes it over time) – the game's German name.
        assert!(third.node.get("de").is_some_and(|n| !n.is_empty() && !n.contains("vorläufig")), "{:?}", third.node);
        // The notes, in the box and the game's planner.
        assert_eq!(super::super::buildfile::v10_note("veraendert", "de"), Some("In 1.0 deutlich verändert – der Build wird nach dem Start angepasst."));
        let page = include_str!("page.html");
        assert!(page.contains("b.v10 ? `<div class=\"pnote\">🆕 ${esc(b.v10)}</div>`"));
        // The previews (the loyd.gg chat's seven, build-1-0.json): each shown for its class, beside
        // loyd.gg's builds of that class too, marked, with its way and its Ascendancy from GGG's 1.0 data.
        for x in v10()["vorschau"].as_array().unwrap() {
            let slug = x["slug"].as_str().unwrap();
            // 2.1.52: merged into a loyd.gg build (`nachfolger`): that one is shown instead.
            if let Some(next) = bs.successors.get(slug) {
                assert!(bs.get(slug).is_none() && bs.get(next).is_some(), "{slug} → {next}");
                continue;
            }
            let b = bs.get(slug).unwrap_or_else(|| panic!("{slug} shown"));
            assert_eq!(b.v10, "vorschau", "{slug}");
            assert!(bs.for_class(&b.cls).iter().any(|y| y.slug == slug), "{slug} in its class's list");
            assert!(b.nodes.len() >= 9 && !b.asc_steps.is_empty(), "{slug}: way and Ascendancy");
        }
        assert!(bs.get("shield-wall-smith-of-kitava").is_some() && bs.for_class("Krieger").len() >= 3, "loyd.gg's warrior builds (the preview merged)");
        // The previews' points at a start two classes share: one id, a name per class (GGG's
        // options – "Battle-hardened" for a Mercenary is "Untouchable" for a Duelist), not a reused id.
        let t = super::super::baum::get();
        for (id, cls, en, other, theirs) in [(56910, "Duelist", "Untouchable", "Mercenary", "Battle-hardened"), (41210, "Duelist", "Armed to the Teeth", "Mercenary", "Ricochet"), (34168, "Shadow", "Assassinate", "Monk", "Crashing Wave"), (7344, "Shadow", "Reaping", "Monk", "Life from Death")] {
            assert_eq!((t.name_en(id, cls), t.name_en(id, other)), (Some(en), Some(theirs)), "{id}");
            assert!(t.known_as(id, en));
        }
        for x in v10()["vorschau"].as_array().unwrap() {
            let cls = super::super::baum::class_of(x["cls"].as_str().unwrap());
            for n in x["passivWeg"][0]["knoten"].as_array().unwrap() {
                assert_eq!(t.name_en(n["id"].as_u64().unwrap() as u32, cls), n["en"].as_str(), "{}: id and name agree for the class", x["slug"]);
            }
            for a in x["aszendenzWeg"].as_array().unwrap() {
                let asc = x["asc"]["en"].as_str().unwrap();
                assert!(t.asc_node(asc, a["knoten"]["id"].as_u64().map(|i| i as u32), a["knoten"]["en"].as_str().unwrap()).is_some(), "{a}");
            }
        }
        // loyd.gg takes one over (the same slug): shown once, not twice; another of loyd.gg's: both.
        let mut v: Value = serde_json::from_str(BUILT_IN).unwrap();
        let knight = v10()["vorschau"].as_array().unwrap().iter().find(|x| x["slug"] == "duelist-knight-1-0").unwrap().clone();
        let mut other = knight.clone();
        other["slug"] = json!("loydgg-duelist");
        v["builds"].as_array_mut().unwrap().extend([knight, other]);
        let with = Builds::parse(&v.to_string(), &serde_json::from_str(BUILT_IN_FIELDS).unwrap()).unwrap();
        let duel: Vec<&str> = with.for_class("Duellant").iter().map(|b| b.slug.as_str()).collect();
        assert_eq!(duel.iter().filter(|s| **s == "duelist-knight-1-0").count(), 1, "{duel:?}");
        assert!(duel.contains(&"loydgg-duelist") && !duel.contains(&"duelist-master-at-arms-1-0"), "2.1.52: the merged preview is not listed");
    }

    /// 2.3.1 (a wrong ✓, and the gem was gone): „←“ brings the gem before back – at once, hours and levels later, and again.
    #[test]
    fn a_gem_ticked_by_mistake_comes_back() {
        for b in &Builds::parse(BUILT_IN, &serde_json::from_str(BUILT_IN_FIELDS).unwrap()).unwrap().builds {
            let mut p = Progress::default();
            assert_eq!(gem_before(b, &p, 1), None, "{}: nothing to go back to", b.slug);
            gem_back(b, &mut p, 1);
            assert_eq!(p, Progress::default());
            let shown = |p: &Progress, l: u32| b.next_gems(p, l).first().map(|g| g.0);
            assert_eq!(shown(&p, 1), Some(0));
            toggle(b, &mut p, "g:0", 1);
            toggle(b, &mut p, "g:1", 1);
            assert_eq!(shown(&p, 1), Some(2));
            // Kept in the file, read again hours later.
            let mut p: Progress = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
            gem_back(b, &mut p, 1);
            assert_eq!(shown(&p, 1), Some(1), "{}", b.slug);
            gem_back(b, &mut p, 1);
            assert_eq!(shown(&p, 1), Some(0));
            // One the level has passed comes back too, and a ✓ takes it away again.
            let mut p = Progress::default();
            let late = 60;
            if let Some(i) = gem_before(b, &p, late) {
                gem_back(b, &mut p, late);
                assert_eq!(shown(&p, late), Some(i), "{}", b.slug);
                toggle(b, &mut p, &format!("g:{i}"), late);
                assert_ne!(shown(&p, late), Some(i));
            }
            // All done: the arrow still works.
            let mut p = Progress { ticked: (0..b.gems.len()).map(|i| format!("g:{i}")).collect(), ..Default::default() };
            assert_eq!(shown(&p, 1), None);
            gem_back(b, &mut p, 1);
            assert_eq!(shown(&p, 1), Some(b.gems.len() - 1));
        }
        let page = include_str!("page.html");
        assert!(page.contains("data-bdo=\"gemback\" data-tip=\"gemBack\"") && page.contains("until: Date.now() + 8000"), "the arrow, and „Rückgängig“ for 8 s");
    }

    /// 2.3.1: „So spielst du den Build“ – every build has it in three languages; nothing of loyd.gg's words is lost.
    #[test]
    fn how_to_play_is_there_for_every_build() {
        let bs = Builds::parse(BUILT_IN, &serde_json::from_str(BUILT_IN_FIELDS).unwrap()).unwrap();
        let (mut apart, mut with) = (0, 0);
        for b in &bs.builds {
            for lang in ["de", "en", "fr"] {
                let v = play_json(b, lang);
                if b.play.get(lang).is_none() {
                    // A first look at a new class (loyd.gg's previews have no such text): nothing shown, no empty box.
                    assert!(v.is_null() && b.v10 == "vorschau", "{} {lang}", b.slug);
                    continue;
                }
                with += 1;
                let whole = b.play.get(lang).unwrap().trim();
                let got = match v["all"].as_str() {
                    Some(a) => a.to_string(),
                    None => {
                        apart += 1;
                        assert!(!v["packs"].as_str().unwrap().is_empty() && v["bosses"].as_str().unwrap().to_lowercase().contains("boss"));
                        format!("{} {}", v["packs"].as_str().unwrap(), v["bosses"].as_str().unwrap())
                    }
                };
                assert_eq!(got.split_whitespace().collect::<Vec<_>>(), whole.split_whitespace().collect::<Vec<_>>(), "{} {lang}", b.slug);
            }
        }
        assert_eq!(with, 28 * 3, "loyd.gg's 28 builds in three languages");
        assert!(apart > 30, "packs and bosses apart: {apart}");
        let page = include_str!("page.html");
        // An own build's step is called „Ab Stufe 22“: „Gemmen ab Stufe 22“, not „Gemmen für Ab Stufe 22“.
        assert!(page.contains("(?:für|for|pour) (Ab|From|Dès) "));
        assert!(page.contains("play: \"So spielst du den Build\"") && page.contains("data-bfold=\"play\"") && include_str!("../hub.html").contains("p === \"build\" ? playBox() : \"\""));
    }

    /// 2.3.1: „Im Spiel anzeigen“ and „Händler-Suche“ with their words, folded or open, in „Dein Build“ and in the bar.
    #[test]
    fn the_two_buttons_people_missed_are_always_there() {
        let page = include_str!("page.html");
        assert!(page.contains("<span>${esc(t.bFile)}</span>") && page.contains("<span>${esc(t.bVendor)}</span>"));
        assert!(page.contains("barHasBuild() ? buildMainHtml(t) + buildMsgHtml(t) : buildBtnsHtml(t, b)"));
        assert!(!page.contains("(simple ? \"\" : btns())"), "also in „Einfach“ when folded");
        assert!(page.contains("return buildMainHtml(t) + `<div class=\"bb"), "the bar has them too");
        assert_eq!(page.matches("id=\"vendor\"").count() + page.matches("id=\"bfile\"").count(), 2, "one place makes them");
        assert!(page.contains("<span class=\"chev more\">${esc(T231().more)}"), "that the line opens is seen");
    }

    /// 2.1.43: the format the loyd.gg chat delivers its builds in (datenimport/BEISPIEL-build-1-0.json):
    /// the gems per act (skill, supports, Spirit gems, the switch to the main skill), the Ascendancy
    /// in order with the game's choices, labels, strong and weak sides – read and shown.
    #[test]
    fn the_new_build_format_reads_and_shows() {
        if !super::super::baum::get().is_1_0() {
            return;
        }
        let ex: Value = serde_json::from_str(include_str!("../../../../src/loyd/datenimport/BEISPIEL-build-1-0.json")).unwrap();
        let text = json!({ "builds": ex["vorschau"] }).to_string();
        let bs = Builds::parse(&text, &serde_json::from_str(BUILT_IN_FIELDS).unwrap()).unwrap();
        let b = bs.get("beispiel-waffenmeister-1-0").expect("read");
        assert_eq!(b.marks, ["vorschau", "community-favorit"]);
        assert_eq!((b.plan.len(), b.plan[0].act, b.plan[1].act, b.plan[1].main), (2, Some(1), Some(3), true));
        assert_eq!(b.plan[0].groups[0].supports.len(), 1);
        assert!(b.plan[1].groups[1].spirit, "Herald of Ash is a Spirit gem");
        // The choices: by effect with the name, by option point, by effect alone (the game's words).
        let choice = |t: u32| b.asc_steps.iter().find(|a| a.trial == t).and_then(|a| a.choice.as_ref()).and_then(|c| c.get("en")).map(str::to_string);
        assert_eq!(choice(1).as_deref(), Some("Forge of the Molten One"));
        assert_eq!(choice(2).as_deref(), Some("Maraketh Artefacts"));
        assert!(choice(3).is_some_and(|c| c.starts_with("Deflect Hits")), "{:?}", choice(3));
        assert_eq!(choice(4), None, "Manifold Master has no choice");
        // Act 2: still the act-1 gems, the main skill comes in act 3; in act 3: from here.
        let card = card_json(&bs, b, &Progress::default(), 20, 2, "de");
        assert_eq!(card["plan"]["title"], "Akt 1");
        assert_eq!(card["plan"]["mainAt"], "Akt 3");
        assert_eq!(card["plan"]["groups"][0]["supports"][0], "Schnelle Angriffe I");
        let card3 = card_json(&bs, b, &Progress::default(), 35, 3, "en");
        assert_eq!((card3["plan"]["title"].as_str(), card3["plan"]["main"].as_bool()), (Some("Act 3"), Some(true)));
        assert_eq!(card["marks"][1], "Community-Favorit vor dem Start");
        assert_eq!(card["ascAll"][0]["text"], "Lektionen aus dem Krieg → Forge of the Molten One", "2.1.46: the game's German name, the choice as the game has it");
        assert!(card["asc"]["nodes"][0].as_str().unwrap().contains("→ Forge of the Molten One"));
        let picker = bs.picker_json("Duellant", "de");
        let it = picker["builds"].as_array().unwrap().iter().find(|x| x["slug"] == "beispiel-waffenmeister-1-0").unwrap();
        assert_eq!((it["fav"].as_str(), it["plus"].as_str(), it["minus"].as_str()), (Some("Community-Favorit vor dem Start"), Some("Viel Flächenschaden"), Some("Braucht Angriffstempo")));
        // loyd.gg's builds: their sections give the plan too (act from the title "Act 2").
        let spear = builds().get("lightning-spear-amazon").cloned().unwrap();
        assert!(plan_for(&spear, 1, 1).is_some_and(|p| p.act == Some(1) && !p.groups.is_empty()));
        // The page: folded like "Nächste Schritte"; the helpers exist once (a second "const folded" broke the page).
        let page = include_str!("page.html");
        assert!(page.contains("function planHtml(b, t, own)") && page.contains("function ascAllHtml(b, t, own)"));
        assert!(page.matches("const folded = (id)").count() == 1 && !page.contains("const folded = (k)"));
        // The file's own build and our previews of the class side by side.
        let all: Vec<&str> = bs.for_class("Duellant").iter().map(|b| b.slug.as_str()).collect();
        assert!(all.contains(&"beispiel-waffenmeister-1-0") && all.contains(&"duelist-knight-1-0"), "{all:?}");
    }

    /// 2.1.41: the skeleton for the first Duelist and Shadow builds reads like loyd.gg's builds.json
    /// (filled after the 1.0 import, then given to loyd.gg); it is not one of the app's builds.
    #[test]
    fn the_skeleton_for_the_new_classes_reads() {
        let text = include_str!("../../../../src/data/poe2/builds-1-0-geruest.json");
        let g = Builds::parse(text, &serde_json::from_str(BUILT_IN_FIELDS).unwrap()).expect("skeleton");
        // Its own two (the app's previews come after them, build-1-0.json).
        let own: Vec<&Build> = g.builds.iter().filter(|b| b.v10 != "vorschau").collect();
        let cls: Vec<&str> = own.iter().map(|b| b.cls.as_str()).collect();
        assert_eq!(cls, ["duelist", "shadow"]);
        assert!(own.iter().all(|b| b.title.get("de").is_some_and(|t| t.contains("Platzhalter"))));
        // 2.1.41: the app shows its own first builds for them, as "Launch-Vorschau" (build-1-0.json).
        // 2.1.51: loyd.gg has full builds for them now. 2.1.52 (14.12. 13:40): of the previews only the one with
        // the same skill and Ascendancy stays merged (Master-at-Arms); the others are own builds again.
        let ds: BTreeSet<String> = builds().builds.iter().filter(|b| matches!(b.cls.as_str(), "duelist" | "shadow") && b.v10 == "vorschau").map(|b| b.slug.clone()).collect();
        assert_eq!(ds, BTreeSet::from(["duelist-knight-1-0".to_string(), "shadow-infiltrator-1-0".into(), "shadow-assassin-1-0".into()]));
        for b in &g.builds {
            assert_eq!(class_id(b.asc.get("de").unwrap_or("")), Some(b.cls.as_str()), "{}", b.slug);
        }
    }

    #[test]
    fn the_real_file_reads_and_builds_go_by_class() {
        let bs = builds();
        assert!(bs.builds.len() >= 15);
        assert!(bs.builds.iter().all(|b| !b.nodes.is_empty() && !b.gems.is_empty() && (b.url.is_some() || b.v10 == "vorschau")), "every build has points, gems, a page");
        assert_eq!(bs.for_class("Hexe").iter().map(|b| b.cls.as_str()).collect::<BTreeSet<_>>(), BTreeSet::from(["witch"]));
        // After the trial the log names the Ascendancy: its builds (loyd.gg adds more over time).
        let inf = bs.for_class("Infernalistin");
        assert!(inf.len() >= 2 && inf.len() < bs.builds.len() && inf.iter().all(|b| b.cls == "witch"), "after the trial the log names the Ascendancy");
        assert_eq!(bs.for_class("Sorcière")[0].cls, "witch");
        assert!(bs.for_class("Unbekannt").is_empty(), "a class the app does not know (1.0): none, \"Builds folgen\"");
        assert_eq!(bs.for_class("").len(), bs.builds.len(), "not known yet: all");
        // 2.1.41: with the 1.0 tree a first build each (Launch-Vorschau), else "Builds folgen".
        if super::super::baum::get().is_1_0() {
            let duel: std::collections::BTreeSet<&str> = bs.for_class("Duellant").iter().map(|b| b.slug.as_str()).collect();
            // 2.1.52: loyd.gg's builds and the previews that are no successor's (the knight is its own build again).
            assert_eq!(duel, std::collections::BTreeSet::from(["charged-slash-knight", "cyclone-master-at-arms", "duelist-knight-1-0"]));
            let shadow = bs.picker_json("Schatten", "de");
            let slugs: Vec<&str> = shadow["builds"].as_array().unwrap().iter().filter_map(|b| b["slug"].as_str()).collect();
            for s in ["trap-infiltrator", "blade-of-night-assassin", "blade-vortex-infiltrator", "shadow-infiltrator-1-0", "shadow-assassin-1-0"] {
                assert!(slugs.contains(&s), "{s}: {slugs:?}");
            }
        } else {
            assert!(bs.for_class("Duellant").is_empty() && bs.picker_json("Schatten", "de")["newClass"] == true);
        }
        // 2.1.40 (1.0): the two new classes and their Ascendancies, in every spelling the log may use.
        for (name, cls) in [("Duelist", "duelist"), ("Duellant", "duelist"), ("Knight", "duelist"), ("Ritter", "duelist"), ("Master at Arms", "duelist"), ("Master-at-Arms", "duelist"), ("Master of Arms", "duelist"), ("Waffenmeister", "duelist"),
                            ("Shadow", "shadow"), ("Schatten", "shadow"), ("Assassin", "shadow"), ("Assassine", "shadow"), ("Infiltrator", "shadow")] {
            assert_eq!(class_id(name), Some(cls), "{name}");
        }
        // 2.1.51: the new weapon words of loyd.gg's builds (POE2-OVERLAY-FORMAT.md); traps are no weapon.
        use super::super::items::weapon_kind_of as kind;
        assert_eq!((kind("one-hand-swords"), kind("two-hand-swords"), kind("daggers"), kind("traps")), (Some("sword"), Some("sword"), Some("dagger"), None));
        let all_new = ["trap-infiltrator", "cyclone-master-at-arms", "blade-of-night-assassin", "shield-wall-smith-of-kitava", "charged-slash-knight"];
        // 2.1.52: loyd.gg says „Stand 1.0 (aktualisiert am …)“ now – the label „noch nicht getestet“ is gone.
        for s in all_new {
            let b = bs.get(s).unwrap_or_else(|| panic!("{s}"));
            assert!(!b.untested, "{s}");
        }
        assert!(untested_of(&serde_json::json!({ "neu": true, "neuHinweis": { "de": "Noch nicht von Loyd im Spiel getestet" } })), "the old wording still marks it");
        assert!(!bs.get("volcano-oracle").unwrap().untested, "an older new build: tested");
        assert_eq!(bs.get("cyclone-master-at-arms").unwrap().asc.get("en"), Some("Master-at-Arms"));
        assert!(super::super::baum::same_asc("Master-at-Arms", "Master at Arms") && !super::super::baum::same_asc("Knight", "Master at Arms"));
        assert!(is_base_class("Duellant") && is_base_class("Shadow") && !is_base_class("Knight") && !is_base_class("Assassine"));
        assert_eq!((Values::of_class("duelist").weapons, Values::of_class("shadow").weapons), (vec!["Sword".to_string()], vec!["Dagger".to_string()]));
        for c in ["Knight", "Waffenmeister", "Infiltrator"] {
            let p = bs.picker_json(c, "de");
            if super::super::baum::get().is_1_0() {
                // 2.1.41: the class's first build (Launch-Vorschau).
                assert!(p["newClass"] == false && p["builds"].as_array().is_some_and(|l| !l.is_empty()), "{c}");
            } else {
                assert!(p["newClass"] == true && p["builds"].as_array().is_some_and(|l| l.is_empty()), "{c}: no builds yet – \"folgen\", nothing hangs");
            }
        }
        let p = bs.picker_json("Hexe", "de");
        let list = p["builds"].as_array().unwrap();
        assert_eq!(list[0]["slug"], "minion-army-infernalist", "the recommended one first");
        assert_eq!(list[0]["recommended"], true);
        assert!(list.iter().all(|b| b["tier"].is_string() && b["diff"].is_string() && b["forWhom"].is_string()));
        assert!(p["note"].as_str().is_some_and(|n| n.contains("1.0")), "loyd.gg's note on its builds");
        for cls in ["warrior", "ranger", "huntress", "witch", "sorceress", "mercenary", "monk", "druid"] {
            assert_eq!(bs.builds.iter().filter(|b| b.cls == cls && b.recommended).count(), 1, "one recommendation for {cls}");
        }
        assert_eq!(bs.trials.len(), 4);
    }

    /// 2.1.25: the real icons (bundled), the trials and the tree from
    /// builds.json.
    #[test]
    fn icons_trials_and_the_tree_from_loyd_gg() {
        let bs = builds();
        let b = bs.get("boneshatter-titan").unwrap();
        // 2.1.47: at level 6 point 5 is the one to take (Brutal, with its picture).
        let card = card_json(&bs, b, &Progress::default(), 6, 1, "de");
        assert!(card["node"]["icon"].as_str().is_some_and(|i| i.starts_with("/poe2/img/knoten/")), "{}", card["node"]);
        assert!(card["gem"]["icon"].is_string() || card["gem"]["icon"].is_null());
        let with_icon = bs.builds.iter().flat_map(|b| b.gems.iter()).filter(|g| icon_url(&g.icon).is_some()).count();
        assert!(with_icon > 100, "gem icons bundled: {with_icon}");
        assert_eq!(icon_url("/img/poe2/gems/nothing-like-this.webp"), None, "not bundled: a shape");
        assert_eq!(bs.trials.iter().find(|t| t.nr == 3).map(|t| (t.act, t.level)), Some((0, 60)), "act null: endgame");
        assert_eq!(card["tree"], "https://loyd.gg/poe2/passivbaum?build=boneshatter-titan&stufe=6");
        assert_eq!(tree_url("arc-stormweaver", 20, "fr"), "https://loyd.gg/fr/poe2/passivbaum?build=arc-stormweaver&stufe=20");
    }

    /// TEST-14: `ab: null` read as level 1; now between its neighbours.
    #[test]
    fn sections_without_a_level_sit_between_their_neighbours() {
        assert_eq!(fill_levels(&[Some(1), None, None, Some(16), Some(33)]), vec![1, 6, 11, 16, 33]);
        assert_eq!(fill_levels(&[Some(46), None]), vec![46, 56]);
        // loyd.gg filled them in (2.1.25): every section has its level, rising.
        for b in &builds().builds {
            let froms: Vec<u32> = b.gems.iter().map(|g| g.from).collect();
            assert!(froms.windows(2).all(|w| w[0] <= w[1]), "{}: {froms:?}", b.slug);
        }
    }

    /// TEST-14: a level-16 character started at point 5 and gem "ab 1".
    /// Done follows the level without a click; the current section stays.
    #[test]
    fn a_level_16_character_is_where_it_is() {
        let bs = builds();
        let b = bs.get("minion-army-infernalist").unwrap();
        let mut pick = Pick::default();
        picked(&bs, b, &mut pick, 16);
        let p = pick.progress().unwrap().clone();
        let next = b.next_nodes(&p, 16)[0];
        // 2.1.47: at level 16 you have 15 points – point 15 is the one to take now (not one too far).
        assert_eq!(next.point, 15, "the point to take at level 16: {}", next.point);
        let (_, g) = b.next_gems(&p, 16)[0];
        assert_eq!(g.from, 16, "the section begun at 16 is shown, not one from level 1 and not 33");
        let card = card_json(&bs, b, &p, 16, 1, "de");
        assert!(card["progress"]["points"].as_u64().unwrap() > 0);
    }

    /// Ticks and unticks; another build and back keeps both builds' progress.
    #[test]
    fn progress_is_kept_per_build() {
        let bs = builds();
        let inf = bs.get("minion-army-infernalist").unwrap();
        let lich = bs.get("essence-drain-lich").unwrap();
        let mut pick = Pick::default();
        picked(&bs, inf, &mut pick, 16);
        let first = inf.next_nodes(pick.progress().unwrap(), 16)[0].id.clone();
        ahead(inf, pick.progress().unwrap(), 16);
        assert_ne!(inf.next_nodes(pick.progress().unwrap(), 16)[0].id, first, "ticked ahead");
        let old = inf.nodes.iter().find(|n| n.point < 16).unwrap().id.clone();
        toggle(inf, pick.progress().unwrap(), &format!("n:{old}"), 16);
        assert_eq!(inf.next_nodes(pick.progress().unwrap(), 16)[0].id, old, "unticked: shown again");
        picked(&bs, lich, &mut pick, 16);
        picked(&bs, inf, &mut pick, 16);
        assert!(pick.progress().unwrap().unticked.contains(&format!("n:{old}")), "back: nothing lost");
        // 2.1.22's format moves into its build.
        let mut old_pick: Pick = serde_json::from_str(r#"{"slug":"minion-army-infernalist","ticked":["n:1"],"told_sections":[1]}"#).unwrap();
        old_pick.migrate();
        assert!(old_pick.builds["minion-army-infernalist"].ticked.contains("n:1"));
    }

    /// The official names (game data): the log's class in any language.
    #[test]
    fn official_class_and_ascendancy_names() {
        assert_eq!(class_id("Nekromantin"), Some("witch"));
        assert_eq!(class_id("Magicienne"), Some("sorceress"));
        assert_eq!(class_id("Tisseuse d'orages"), Some("sorceress"));
        assert_eq!(class_id("Waldläuferin"), Some("ranger"));
        assert!(is_base_class("Hexe") && !is_base_class("Infernalistin") && !is_base_class("Titan"));
        let bs = builds();
        assert_eq!(bs.get("essence-drain-lich").unwrap().asc.get("de"), Some("Nekromantin"), "official over builds.json");
        assert_eq!(bs.get("arc-stormweaver").unwrap().asc.get("fr"), Some("Tisseuse d'orages"));
        assert_eq!(img_key("Disciple of Varashta"), "disciple-of-varashta");
        let card = card_json(&bs, bs.get("minion-army-infernalist").unwrap(), &Progress::default(), 17, 1, "de");
        assert_eq!(card["progress"]["points"], 16, "points as the game counts them");
        assert!(card["progress"]["pointsTotal"].as_u64().unwrap() >= 90);
    }

    /// TEST-15: after the update the pick was gone. The 2.1.22 file, as the
    /// player had it, read by this version: the pick stays.
    #[test]
    fn the_pick_survives_the_update() {
        let old = r#"{ "Loydd": { "slug": "minion-army-infernalist", "none": false, "ticked": [], "told_sections": [1, 16], "told_trials": [] } }"#;
        let picks = read_picks(old);
        let p = picks.get("Loydd").expect("the character's pick");
        assert_eq!(p.slug.as_deref(), Some("minion-army-infernalist"));
        assert!(p.builds["minion-army-infernalist"].told_sections.contains(&16), "moved into its build");
    }

    /// 2.1.38 (TEST: "Raw Power" is not in the game): every passive point is named
    /// as the game names it for the build's class, every gem is one the game has.
    #[test]
    fn names_are_the_games() {
        let bs = builds();
        let tree = super::super::baum::get();
        for b in &bs.builds {
            let class = super::super::baum::class_of(&b.cls);
            for n in &b.nodes {
                let id: u32 = n.id.parse().unwrap();
                // An attribute point says which attribute to pick ("Attribute: Strength").
                if tree.name_en(id, class) == Some("Attribute") && n.name.get("en").is_some_and(|x| x.starts_with("Attribute: ")) {
                    continue;
                }
                assert_eq!(n.name.get("en"), tree.name_en(id, class), "{} point {}", b.slug, n.point);
            }
            assert!(b.nodes.len() as u32 >= b.points_total.saturating_sub(12), "{}: every point on the way ({} of {})", b.slug, b.nodes.len(), b.points_total);
            for g in &b.gems {
                for t in [Some(&g.gem), g.support.as_ref()].into_iter().flatten() {
                    assert!(!matches!(t.get("en"), Some("Spectre" | "Companion")), "{}: {:?}", b.slug, t);                }
            }
        }
        // 2.1.39 (TEST-38): Skelettkrieger is the sceptre's skill – a real one, named as the game does.
        let sw: Vec<&GemStep> = bs.get("minion-army-infernalist").unwrap().gems.iter().filter(|g| g.gem.get("en") == Some("Skeletal Warrior")).collect();
        assert!(sw.len() >= 4, "the skill and its supports: {}", sw.len());
        assert_eq!((sw[0].gem.get("de"), sw[0].gem.get("fr")), (Some("Skelettkrieger"), Some("Invocation de Guerriers squelettiques")));
        let deadeye = bs.get("lightning-arrow-deadeye").unwrap();
        // 25.12.2026: loyd.gg took „Bestie zähmen“ out of this build; „Stromschlagpfeil“ is new.
        assert!(deadeye.gems.iter().any(|g| g.gem.get("de") == Some("Stromschlagpfeil")));
        let witch = bs.get("minion-army-infernalist").unwrap();
        assert!(witch.nodes.iter().any(|n| n.name.get("en") == Some("Raw Destruction")));
        assert!(!witch.nodes.iter().any(|n| n.name.get("en") == Some("Raw Power")));
        assert!(witch.gems.iter().any(|g| g.gem.get("de") == Some("Schemen unterwerfen")));
    }

    /// Level 1 to 40 with Boneshatter Titan: the notes come at the right
    /// levels, a section once, the first trial with its nodes.
    #[test]
    fn levels_one_to_forty() {
        let bs = builds();
        let b = bs.get("boneshatter-titan").unwrap();
        let mut pick = Pick::default();
        picked(&bs, b, &mut pick, 1);
        let mut notes = Vec::new();
        for level in 2..=40 {
            if let Some(n) = level_up_note(&bs, b, pick.progress().unwrap(), level, "de") {
                notes.push((level, n));
            }
        }
        let at = |l: u32| notes.iter().find(|(x, _)| *x == l).map(|(_, n)| n.clone()).unwrap_or_default();
        // 2.1.38: every point on the way – after each level up exactly the next one.
        assert!((2..=12).all(|l| at(l).contains("Passivpunkt: Nimm als Nächstes")), "{:?}", &notes[..10]);
        assert!((2..=12).any(|l| at(l).contains("Nimm als Nächstes Brutal")), "{:?}", &notes[..10]);
        // 2.1.47: level 2 = point 1, level 3 = point 2 (the attribute).
        assert!(at(2).contains("Nahkampfschaden"), "{}", at(2));
        assert!(at(3).contains("Attribut: Stärke"), "an attribute point says which one: {}", at(3));
        assert!(at(16).contains("Schmiedehammer") && at(16).contains("ungeschnittenen Gemmen"), "{}", at(16));
        assert!(notes.iter().any(|(_, n)| n.contains("Aszendenz 1: nimm Kolossale Kapazität")), "trial 1");
        assert_eq!(notes.iter().filter(|(_, n)| n.contains("Schmiedehammer")).count(), 1, "a section is told once");
        let card = card_json(&bs, b, pick.progress().unwrap(), 40, 3, "de");
        assert!(card["node"]["point"].as_u64().unwrap() >= 39, "{card}");
        assert_eq!(card["url"], "https://loyd.gg/poe2/starter-builds/boneshatter-titan");
        assert!(card["asc"]["due"].as_bool().unwrap(), "act 3, trial 1 open: reminder");
    }

    /// 2.2.0 (a player, arc-stormweaver, level 8: skills and uncut supports apart, for beginners): the plan's
    /// skills and supports in two lists with their uncut gem's level; Lightning Bolt (Schleuderblitz) comes from
    /// a staff, not an uncut gem (tier 0: „nicht schneidbar“).
    #[test]
    fn skills_and_supports_apart_with_their_uncut_gem() {
        let bs = builds();
        let b = bs.get("arc-stormweaver").unwrap();
        let card = card_json(&bs, b, &Progress::default(), 8, 1, "de");
        let plan = &card["plan"];
        let skills = plan["skills"].as_array().unwrap();
        let sups = plan["supports"].as_array().unwrap();
        assert!(!skills.is_empty() && !sups.is_empty(), "{plan}");
        // 25.12.2026: loyd.gg took „Schleuderblitz“ (from the staff) out; the sceptre's skill shows the same.
        assert!(!skills.iter().any(|g| g["name"] == "Schleuderblitz"));
        let witch = card_json(&bs, bs.get("minion-army-infernalist").unwrap(), &Progress::default(), 8, 1, "de");
        let sw = witch["plan"]["skills"].as_array().unwrap().iter().find(|g| g["name"] == "Skelettkrieger").expect("Skelettkrieger").clone();
        assert_eq!(sw["tier"], 0, "not cut: from the sceptre");
        assert!(sups.iter().all(|u| u["into"].is_string() && u["name"].is_string()));
        let names: Vec<&str> = sups.iter().filter_map(|u| u["name"].as_str()).collect();
        let mut uniq = names.clone();
        uniq.sort();
        uniq.dedup();
        assert_eq!(uniq.len(), names.len(), "each support once");
        assert!(sups.iter().any(|u| u["tier"].as_u64().is_some_and(|t| t >= 1)), "{sups:?}");
    }

    /// 2.4.0: every gem of every build has its label; what comes from an item or the tree is never offered to cut or buy.
    #[test]
    fn every_gem_is_labelled_and_nothing_given_is_to_buy() {
        let t = |en: &str| Text(BTreeMap::from(["de", "en", "fr"].map(|l| (l.to_string(), en.to_string()))));
        for (en, linked, want) in [("Boneshatter", false, "skill"), ("Brutality I", true, "support"), ("Elemental Weakness", true, "skill"), ("Parry", false, "item"), ("Skeletal Warrior", false, "item"), ("Primal Bounty", false, "tree"), ("Weapon basic attack", false, "weapon"), ("Herald of Ash", false, "skill"), ("Not A Gem", false, "skill"), ("Not A Gem", true, "support")] {
            assert_eq!(gem_kind(&t(en), linked), want, "{en}");
        }
        let bs = builds();
        let mut kinds = BTreeSet::new();
        for b in &bs.builds {
            for (i, g) in b.gems.iter().enumerate() {
                let kind = Build::step_kind(g);
                kinds.insert(kind);
                assert_eq!(given(kind), !b.to_get(g) && !b.not_to_cut(g), "{}: g:{i}", b.slug);
                for (lang, no) in [("de", "nicht kaufen"), ("en", "don’t buy it"), ("fr", "ne l’achète pas")] {
                    assert_eq!(b.step_text(g, lang).ends_with(no), given(kind) && g.support.is_none(), "{}: {}", b.slug, b.step_text(g, lang));
                }
            }
            for level in [1u32, 12, 30, 50, 80] {
                let c = card_json(&bs, b, &Progress::default(), level, 1, "de");
                for l in ["skills", "supports"] {
                    for g in c["plan"][l].as_array().into_iter().flatten() {
                        assert!(["skill", "support", "item", "tree", "weapon"].contains(&g["kind"].as_str().unwrap()), "{g}");
                        assert!(l == "supports" || g["kind"] != "support", "{}: {g}", b.slug);
                    }
                }
                assert!(c["cutKind"].is_null() || c["cutKind"] == "skill" || c["cutKind"] == "support", "{}", c["cutKind"]);
                assert_eq!(c["cutKind"].is_null(), c["cutNext"].as_array().unwrap().is_empty());
            }
        }
        assert!(kinds.is_superset(&["skill", "support", "item"].into()), "{kinds:?}");
    }

    /// 2.2.0 (Loyd's log: „: Loydtwitchtv (Infernalistin) hat Stufe 28 erreicht.“): every Ascendancy's official
    /// name in German, English and French belongs to its base class; base classes are no Ascendancy.
    #[test]
    fn ascendancy_names_belong_to_their_class() {
        let all = official();
        assert!(all.len() >= 37, "{}", all.len());
        for (en, (cls, de, fr, base)) in all {
            for n in [en.as_str(), de.as_str(), fr.as_str()] {
                assert_eq!(class_id(n), Some(cls.as_str()), "{n}");
                assert_eq!(is_ascendancy(n), !base, "{n}");
                assert_eq!(is_base_class(n), *base, "{n}");
            }
        }
        assert!(is_ascendancy("Infernalistin") && is_ascendancy("Infernaliste") && is_ascendancy("Infernalist"));
        assert!(!is_ascendancy("Hexe") && !is_ascendancy("") && !is_ascendancy("Unbekannt"));
        assert_eq!(class_id("Infernalistin"), Some("witch"));
        assert_eq!(ascendancy_en("Infernalistin"), Some("Infernalist"));
        // Its builds first in the picker.
        let bs = builds();
        let list = bs.for_class("Infernalistin");
        assert!(list.iter().all(|b| b.cls == "witch") && list.len() > 1);
        assert_eq!(list[0].asc.get("en"), Some("Infernalist"), "{:?}", list.iter().map(|b| &b.slug).collect::<Vec<_>>());
        let hexe = bs.for_class("Hexe");
        assert_eq!(hexe.len(), list.len(), "the same class");
    }
}

#[cfg(test)]
mod asc46 {
    use super::*;

    fn all() -> Builds {
        let f: Fields = serde_json::from_str(BUILT_IN_FIELDS).unwrap();
        Builds::parse(BUILT_IN, &f).unwrap()
    }

    /// 2.1.46 (Loyd live: two points after the Trial of the Sekhemas, the card already on "Aszendenz 2"):
    /// the points of a trial done stay on the card – the node, what it does, how to find it, what comes
    /// after – until ✓; only then the next. For every build of every class, in the build's order.
    #[test]
    fn ascendancy_points_stay_until_taken() {
        let bs = all();
        for b in &bs.builds {
            let mut p = Progress::default();
            assert!(card_json(&bs, b, &p, 10, 1, "de")["ascNow"].is_null(), "{}: no trial done, nothing to take", b.slug);
            let mut seen = 0;
            for t in 1..=4u32 {
                p.trials_done.insert(t);
                loop {
                    let c = card_json(&bs, b, &p, 40, 3, "de");
                    let a = &c["ascNow"];
                    if a.is_null() {
                        break;
                    }
                    let key = a["key"].as_str().unwrap().to_string();
                    let i: usize = key[2..].parse().unwrap();
                    assert_eq!(i, seen, "{}: in the build's order", b.slug);
                    assert!(b.asc_steps[i].trial <= t, "{}: only nodes of trials done", b.slug);
                    assert!(a.get("points").is_none() && !a["node"].as_str().unwrap().is_empty() && !a["search"].as_str().unwrap().is_empty(), "{}: {a}", b.slug);
                    toggle(b, &mut p, &key, 40);
                    seen += 1;
                }
            }
            assert_eq!(seen, b.asc_steps.len(), "{}: every node once", b.slug);
        }
        // The Infernalistin: two points after trial 1 – loyd.gg's first node (2.1.52: Vasall von K'Tash), then the next.
        let b = bs.get("minion-army-infernalist").unwrap();
        let mut p = Progress::default();
        p.trials_done.insert(1);
        let c = card_json(&bs, b, &p, 22, 2, "de");
        let a = &c["ascNow"];
        let first = b.asc_steps[0].node.get("de").unwrap().to_string();
        // 2.2.0m: never a number of points.
        assert_eq!((a["points"].as_u64(), a["node"].as_str(), a["search"].as_str()), (None, Some(first.as_str()), Some(first.as_str())), "{a}");
        assert!(a["why"].as_str().is_none_or(|w| !w.contains(&format!("{first}“"))), "{a}");
        assert_eq!(a["after"].as_str(), b.asc_steps[1].node.get("de"));
        toggle(b, &mut p, "x:0", 22);
        let c = card_json(&bs, b, &p, 22, 2, "de");
        assert!(c["ascNow"].is_null() && c["ascAll"][0]["done"] == true && c["ascAll"][1]["done"] == false, "{c}");
        // Gem plan: the order to cut, one gem then the next.
        assert!(!c["cutNext"].as_array().unwrap().is_empty(), "{c}");
        let page = include_str!("page.html");
        assert!(page.contains("ascNowHtml(b, t) + (b.node && b.node.free") && page.contains("k === \"plan\" && !NEOON ? localStorage.getItem(FOLDS[k]) !== \"0\""), "banner on the card; the gem plan open by default only in the old look (Umbau 2: closed)");
        assert!(page.contains("${esc(L.approx)} ${esc(x.pct)} % XP"), "Umbau 2: the XP share is an estimate – „ca.“");
        for k in ["bAscPts: \"", "bAscHow: \"", "bAscGot: \"", "bCutNext: \""] {
            assert_eq!(page.matches(k).count(), 3, "{k} DE/EN/FR");
        }
    }

    /// 2.1.46 (Nachtrag – Prüfliste): every starter build (Duellant and Schatten too) has its Ascendancy for all
    /// four trials, its weapon kinds and a gem plan.
    #[test]
    fn every_build_is_complete() {
        let bs = all();
        let mut missing = Vec::new();
        for b in &bs.builds {
            for t in 1..=4u32 {
                if !b.asc_steps.iter().any(|a| a.trial == t) {
                    missing.push(format!("{}: Aszendenz {t}", b.slug));
                }
            }
            if !b.values.weapons.iter().any(|w| super::super::items::weapon_kind_of(w).is_some()) {
                missing.push(format!("{}: Waffen", b.slug));
            }
            if b.plan.iter().all(|s| s.groups.is_empty()) {
                missing.push(format!("{}: Gemmen-Plan", b.slug));
            }
        }
        // Known gaps of loyd.gg's data (reported to Loyd, PRUEFLISTE-2.1.46.md): the bow builds have 3 trials.
        let known = ["lightning-arrow-deadeye: Aszendenz 4", "poisonburst-arrow-pathfinder: Aszendenz 4"];
        let new: Vec<&String> = missing.iter().filter(|m| !known.contains(&m.as_str())).collect();
        assert!(new.is_empty(), "{new:?}");
    }
}

#[cfg(test)]
mod fit47 {
    use super::*;
    use crate::loyd::poe2::fits::Fit;

    fn all() -> Builds {
        let f: Fields = serde_json::from_str(BUILT_IN_FIELDS).unwrap();
        Builds::parse(BUILT_IN, &f).unwrap()
    }

    /// 2.1.47 (Loyd live: Loyalität on Höllenhund, Aufladen on Herold des Donners): every support of every
    /// build checked against the 1.0 game data. One that does not fit is marked in the steps and the plan,
    /// never offered to cut, never put into the game's planner – and a new one shows up here (loyd.gg must
    /// fix its build: PRUEFLISTE / BUILD-KORREKTUREN).
    #[test]
    fn every_support_fits_its_skill_or_is_marked() {
        let bs = all();
        let mut bad: Vec<String> = Vec::new();
        for b in &bs.builds {
            for (i, g) in b.gems.iter().enumerate() {
                let Some(s) = &g.support else { continue };
                if b.support_fit(&g.gem, s) != Fit::No {
                    continue;
                }
                bad.push(format!("{}: {} -> {}", b.slug, s.get("en").unwrap_or(""), g.gem.get("en").unwrap_or("")));
                let text = b.step_text(g, "de");
                assert!(text.starts_with("⚠️") && text.contains("nicht schneiden"), "{text}");
                for lang in ["en", "fr"] {
                    assert!(b.step_text(g, lang).starts_with("⚠️"), "{lang}");
                }
                // Not to cut at any level, not in the planner file.
                for level in [1u32, 10, 20, 40, 60] {
                    let mut p = Progress::default();
                    for j in 0..i {
                        p.ticked.insert(format!("g:{j}"));
                    }
                    let c = card_json(&bs, b, &p, level, 1, "de");
                    let cut: Vec<&str> = c["cutNext"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
                    assert!(!cut.contains(&crate::loyd::poe2::gems10::shown(s, "de").as_str()) || b.gems.iter().any(|o| o.support.as_ref() == Some(s) && b.support_fit(&o.gem, s) != Fit::No), "{}: {cut:?}", b.slug);
                }
            }
        }
        bad.sort();
        bad.dedup();
        // What the game data says does not fit (12.12.2026, PoB PoE2 1.0) – reported to loyd.gg.
        // 12.12.2026: loyd.gg replaced all six (BUILD-KORREKTUREN-1-0.md), our preview too (Innervate → Shock):
        // none left. A new one shows up here at once.
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// The cut line and the next steps say the same gem (Loyd live: above "danach Fressrausch I", below
    /// "Loyalität"): the first gem to cut is always among the steps.
    #[test]
    fn the_cut_line_and_the_steps_agree() {
        let bs = all();
        for b in &bs.builds {
            for level in [1u32, 5, 12, 20, 30, 45] {
                let c = card_json(&bs, b, &Progress::default(), level, 1, "de");
                let Some(first) = c["cutNext"][0].as_str() else { continue };
                let steps: Vec<&str> = c["steps"].as_array().unwrap().iter().filter(|s| s["done"] == false).filter_map(|s| s["text"].as_str()).collect();
                assert!(steps.iter().any(|s| s.contains(first)), "{} L{level}: {first} not in {steps:?}", b.slug);
            }
        }
    }

    /// The plan says it too (Loyalty on the hound, as the Infernalistin's build had it before 12.12.).
    #[test]
    fn the_plan_marks_it() {
        let bs = all();
        let mut b = bs.get("minion-army-infernalist").unwrap().clone();
        let t = |en: &str, de: &str| Text(BTreeMap::from([("en".into(), en.to_string()), ("de".into(), de.to_string()), ("fr".into(), en.to_string())]));
        let (hound, loyalty) = (t("Summon Infernal Hound", "Höllenhund beschwören"), t("Loyalty", "Loyalität"));
        b.plan[0].groups.push(GemGroup { gem: hound.clone(), supports: vec![loyalty.clone()], spirit: false });
        let marked = b.plan.iter().flat_map(|s| &s.groups).any(|g| g.supports.iter().any(|u| b.support_shown(&g.gem, u, "de").contains("passt in 1.0 nicht")));
        assert!(marked);
        let step = GemStep { from: 10, gem: hound, support: Some(loyalty), why: Text::default(), icon: String::new() };
        assert!(b.not_to_cut(&step) && b.step_text(&step, "de").starts_with("⚠️ Loyalität passt in 1.0 nicht auf Höllenhund beschwören"), "{}", b.step_text(&step, "de"));
    }
}

#[cfg(test)]
mod points47 {
    use super::*;

    fn all() -> Builds {
        let f: Fields = serde_json::from_str(BUILT_IN_FIELDS).unwrap();
        Builds::parse(BUILT_IN, &f).unwrap()
    }

    /// 2.1.47 (Vogti, duelist-knight: "immer einen Punkt zu weit"): at level L the point to take is L − 1,
    /// for every build; "← Zurück" opens the last one again; ↺ always undoes; ‹ › only looks.
    #[test]
    fn the_point_to_take_now_and_back() {
        let bs = all();
        for b in &bs.builds {
            if b.nodes.len() < 12 {
                continue;
            }
            for level in [2u32, 5, 10] {
                let p = Progress::default();
                assert_eq!(b.next_nodes(&p, level)[0].point, level - 1, "{} L{level}", b.slug);
            }
            let mut p = Progress::default();
            let key = |n: &Node| format!("n:{}", n.id);
            let nine = key(b.next_nodes(&p, 10)[0]);
            toggle(b, &mut p, &nine, 10);
            assert_eq!(b.next_nodes(&p, 10)[0].point, 10, "{}: ticked → the next", b.slug);
            back(b, &mut p, 10);
            assert_eq!(b.next_nodes(&p, 10)[0].point, 9, "{}: ← Zurück", b.slug);
            back(b, &mut p, 10);
            assert_eq!(b.next_nodes(&p, 10)[0].point, 8, "{}: ← Zurück again, also a point the level gave", b.slug);
            // ↺ on a point ticked AND reached by the level: open again.
            let mut q = Progress::default();
            let three = b.nodes.iter().find(|n| n.point == 3).map(key).unwrap();
            q.ticked.insert(three.clone());
            toggle(b, &mut q, &three, 10);
            assert!(!b.done(&q, &three, 10), "{}: ↺ undoes", b.slug);
            // ‹ ›: the points before and after, nothing changed.
            let c = card_json(&bs, b, &Progress::default(), 10, 1, "de");
            let br = c["browse"].as_array().unwrap();
            assert!(br.iter().any(|x| x["done"] == true) && br.iter().any(|x| x["key"] == c["node"]["key"]), "{}", b.slug);
        }
        // 2.1.47: every attribute point says which attribute (and why), only those the build names.
        for b in &bs.builds {
            for n in b.nodes.iter().filter(|n| n.attr.is_some()) {
                let a = n.attr.as_deref().unwrap();
                assert!(["str", "dex", "int"].contains(&a), "{}: point {} has no attribute", b.slug, n.point);
                assert!(n.name.get("de").is_some_and(|x| x.starts_with("Attribut: ")) && n.why.get("de").is_some_and(|w| w.starts_with("+5 ")), "{}: {:?}", b.slug, n.why);
            }
            let file = super::super::buildfile::build_json(b, "de").to_string();
            if b.nodes.iter().any(|n| n.attr.as_deref().is_some_and(|a| !a.is_empty())) {
                assert!(file.contains(" empfohlen}"), "{}: the hover text in the game", b.slug);
            }
        }
        let inf = bs.get("minion-army-infernalist").unwrap();
        assert!(inf.nodes.iter().filter_map(|n| n.attr.as_deref()).all(|a| a == "int" || a == "str" || a == "dex"));
        // 2.1.52: the knight preview merged into loyd.gg's knight build.
        let knight = bs.get("charged-slash-knight").expect("the knight");
        let c = card_json(&bs, knight, &Progress::default(), 6, 1, "de");
        assert!(c["node"]["point"].as_u64().is_some_and(|p| (1..=6).contains(&p)), "the knight at level 6 takes a point up to 5: {}", c["node"]);
    }
}

/// 2.1.50 (Noonyha's report on loyd.gg: "Feuer-Anfälligkeit", a tier 4 support, for level 6–30 – it drops from
/// area level 45): no build names a gem before it can be had, the same rules as loyd.gg's
/// `scripts/poe2-gemmen-erhaeltlich.mjs` (BUILD-KORREKTUREN-ERHAELTLICH.md). Tiers: 1.0 game data
/// (`gemmen-stufen-1-0.json`, Path of Building PoE2's Gems.lua). Uncut supports of tier 1–5 from area
/// level 1/16/33/45/55; skills of tier 1/3/5/7/9/11/13 need character level 1/6/14/22/31/41/52.
/// A gem may stand in a section when it can be had at the latest at the section's end.
#[cfg(test)]
mod available {
    use serde_json::Value;

    const SUPPORT_FROM: [Option<u32>; 6] = [None, Some(1), Some(16), Some(33), Some(45), Some(55)];
    const SKILL_REQ: [u32; 21] = [0, 1, 3, 6, 10, 14, 18, 22, 26, 31, 36, 41, 46, 52, 58, 64, 66, 72, 78, 84, 90];
    const ACT: [(u32, u32); 7] = [(1, 15), (16, 32), (33, 45), (46, 53), (54, 60), (61, 64), (65, 100)];
    /// The builds' names → the game data's (loyd.gg's `spielName`, gemmen-kompat-1-0.json).
    const ALIAS: [(&str, &str); 16] = [
        ("Upheaval I", "Upheaval"), ("Mark for Death", "Mark for Death I"), ("Blind I", "Surprise Attack"), ("Blind II", "Blinding Potency"),
        ("Companion", "Companion: {0}"), ("Projectile Acceleration I", "Projectile Acceleration"), ("Mark of Siphoning", "Mark of Siphoning I"),
        ("Mirage Archer", "Projected Mirage"), ("Spectre", "Spectre: {0}"), ("Bind Spectre", "Spectre: {0}"), ("Remnant Potency II", "Remnant Resonance"),
        ("Remnant Potency I", "Remnant Potency"), ("Crescendo III", "Ancestral Crescendo"), ("Pin I", "Pin"), ("Galvanic Shards", "Shockburst Shards"),
        ("Living Lightning", "Living Lightning I"),
    ];

    fn tiers() -> Value {
        serde_json::from_str::<Value>(include_str!("../../../../src/data/poe2/gemmen-stufen-1-0.json")).unwrap()["gemmen"].clone()
    }

    /// (tier, from which level) – None: unknown or never cut (tier 0).
    fn from(t: &Value, name: &str) -> Option<(u64, u32)> {
        let n = ALIAS.iter().find(|(a, _)| *a == name).map_or(name, |(_, b)| b);
        let s = t.get(n)?;
        let tier = s[1].as_u64()?;
        let lv = if s[0] == "u" { (*SUPPORT_FROM.get(tier as usize)?)? } else if tier > 0 { *SKILL_REQ.get(tier as usize)? } else { return None };
        Some((tier, lv))
    }

    /// A number after position `i` (spaces skipped): (value, end).
    fn num(s: &[char], mut i: usize) -> Option<(u32, usize)> {
        while i < s.len() && s[i] == ' ' {
            i += 1;
        }
        let st = i;
        while i < s.len() && s[i].is_ascii_digit() {
            i += 1;
        }
        (i > st).then(|| (s[st..i].iter().collect::<String>().parse().unwrap(), i))
    }

    /// "Stufe X–Y" anywhere in the name.
    fn stufe_range(t: &str) -> Option<(u32, u32)> {
        let c: Vec<char> = t.chars().collect();
        let lower: Vec<char> = t.to_lowercase().chars().collect();
        let w: Vec<char> = "stufe".chars().collect();
        for i in (0..lower.len().saturating_sub(4)).filter(|&i| lower[i..].starts_with(&w)) {
            if let Some((a, e)) = num(&c, i + 5) {
                let mut j = e;
                while j < c.len() && c[j] == ' ' {
                    j += 1;
                }
                if j < c.len() && (c[j] == '–' || c[j] == '-') {
                    if let Some((b, _)) = num(&c, j + 1) {
                        return Some((a, b));
                    }
                }
            }
        }
        None
    }

    /// "Stufe 6–30", "Akt 2", "Akt 5–6 (ab Stufe 41)", "Ab Akt 3", "Ab Stufe 14", "Stufe 3" → (from, to).
    fn range(t: &str) -> Option<(u32, Option<u32>)> {
        if let Some((a, b)) = stufe_range(t) {
            return Some((a, Some(b)));
        }
        let c: Vec<char> = t.chars().collect();
        let lower: Vec<char> = t.to_lowercase().chars().collect();
        let find = |w: &str, from: usize| -> Option<usize> {
            let w: Vec<char> = w.chars().collect();
            (from..lower.len().saturating_sub(w.len() - 1)).find(|&i| lower[i..].starts_with(&w))
        };
        let ab_st = find("ab stufe", 0).and_then(|i| num(&c, i + 8)).map(|x| x.0);
        let open = ["ende", "karten", "endgame", "zwischenspiel"].iter().any(|w| find(w, 0).is_some()) || t.to_lowercase().starts_with("ab akt");
        if let Some(i) = find("akt", 0) {
            if let Some((a, e)) = num(&c, i + 3).filter(|(a, _)| (1..=7).contains(a)) {
                let mut b = a;
                let mut j = e;
                while j < c.len() && c[j] == ' ' {
                    j += 1;
                }
                if j < c.len() && (c[j] == '–' || c[j] == '-') {
                    if let Some((x, _)) = num(&c, j + 1) {
                        b = x;
                    }
                }
                return Some((ab_st.unwrap_or(ACT[a as usize - 1].0), (!open).then(|| ACT[b as usize - 1].1)));
            }
        }
        if let Some(a) = ab_st {
            return Some((a, None));
        }
        if t.starts_with("Stufe") {
            return num(&c, 5).map(|(a, _)| (a, Some(a)));
        }
        None
    }

    fn en(v: &Value) -> Option<&str> {
        v.get("en").and_then(Value::as_str).or_else(|| v.as_str())
    }

    /// Every place a build names a gem before it can be had.
    fn check(b: &Value, t: &Value) -> Vec<String> {
        let slug = b["slug"].as_str().unwrap_or("?");
        let mut out = Vec::new();
        let mut add = |wo: &str, to: Option<u32>, f: Option<&str>, u: Option<&str>| {
            let Some(name) = u.or(f) else { return };
            if let (Some((tier, lv)), Some(to)) = (from(t, name), to) {
                if lv > to {
                    let s = format!("{slug} · {wo}: {}{} (Stufe {tier}, ab {lv})", f.unwrap_or("–"), u.map(|u| format!(" + {u}")).unwrap_or_default());
                    if !out.contains(&s) {
                        out.push(s);
                    }
                }
            }
        };
        let empty = vec![];
        let g = b["gemmen"].as_array().unwrap_or(&empty);
        for (i, s) in g.iter().enumerate() {
            let de = s["abschnitt"]["de"].as_str().unwrap_or("");
            let r = range(de);
            let own = s["ab"].as_u64().map(|x| x as u32);
            let next = g[i + 1..].iter().filter_map(|x| x["ab"].as_u64()).find(|&x| own.is_some_and(|o| x as u32 > o));
            let explicit = stufe_range(de).is_some();
            let to = if explicit { r.and_then(|r| r.1) } else if let Some(n) = next { Some(n as u32 - 1) } else { r.and_then(|r| r.1) };
            for gr in s["gruppen"].as_array().unwrap_or(&empty) {
                let f = en(&gr["gemme"]);
                add(de, to, f, None);
                for u in gr["unterstuetzungen"].as_array().unwrap_or(&empty) {
                    add(de, to, f, en(u));
                }
            }
            for n in s["neu"].as_array().unwrap_or(&empty) {
                let f = en(&n["gemme"]);
                match n["art"].as_str() {
                    Some("unterstuetzung") if !n["unterstuetzung"].is_null() => add(de, to, f, en(&n["unterstuetzung"])),
                    Some("gemme") => add(de, to, f, None),
                    _ => {}
                }
            }
        }
        for s in b["gemmenPlan"].as_array().unwrap_or(&empty) {
            let akt = s["akt"].as_str().unwrap_or("");
            let Some(r) = range(akt) else { continue };
            for gr in s["gruppen"].as_array().unwrap_or(&empty) {
                let f = en(&gr["gemme"]);
                add(akt, r.1, f, None);
                for u in gr["supports"].as_array().into_iter().chain(gr["unterstuetzungen"].as_array()).flatten() {
                    add(akt, r.1, f, en(u));
                }
            }
        }
        for l in b["level"].as_array().unwrap_or(&empty) {
            let at = l["at"]["de"].as_str().unwrap_or("");
            let Some(r) = range(at) else { continue };
            for gm in l["gems"].as_array().unwrap_or(&empty) {
                add(at, Some(r.1.unwrap_or(r.0)), en(gm), None);
            }
        }
        out
    }

    fn builds(text: &str) -> Vec<Value> {
        let v: Value = serde_json::from_str(text).unwrap();
        let mut all = v["builds"].as_array().cloned().unwrap_or_default();
        let preview = v["vorschau"].as_array().or_else(|| v["vorschau"]["builds"].as_array()).cloned().unwrap_or_default();
        for p in preview {
            if !all.iter().any(|b| b["slug"] == p["slug"]) {
                all.push(p);
            }
        }
        all
    }

    #[test]
    fn no_gem_before_it_can_be_had() {
        let t = tiers();
        // The rules (Noonyha's report; "Fluchmaximierer" is tier 5 in 1.0).
        assert_eq!(from(&t, "Fire Exposure"), Some((4, 45)));
        assert_eq!(from(&t, "Heightened Curse"), Some((5, 55)));
        assert_eq!(from(&t, "Volcano").map(|x| x.1), Some(1));
        assert_eq!(from(&t, "Galvanic Shards"), Some((9, 31)));
        assert_eq!(range("Stufe 6–30"), Some((6, Some(30))));
        assert_eq!(range("Akt 2"), Some((16, Some(32))));
        assert_eq!(range("Akt 5–6 (ab Stufe 41)"), Some((41, Some(64))));
        assert_eq!(range("Akt 1 (Stufe 1–12)"), Some((1, Some(12))));
        assert_eq!(range("Ab Akt 3"), Some((33, None)));
        assert_eq!(range("Ab Stufe 14"), Some((14, None)));
        // Noonyha's case is found …
        let noon = serde_json::json!({ "slug": "t", "gemmen": [{ "abschnitt": { "de": "Stufe 6–30" }, "ab": 6, "gruppen": [{ "gemme": { "en": "Volcano" }, "unterstuetzungen": [{ "en": "Fire Exposure" }] }] }, { "abschnitt": { "de": "Stufe 41–60" }, "ab": 41, "gruppen": [] }] });
        assert_eq!(check(&noon, &t).len(), 1);
        // … and gone from every build the app has (each build, the preview builds too).
        let all = builds(super::BUILT_IN);
        assert!(all.len() >= 27, "20 builds and 7 previews");
        let found: Vec<String> = all.iter().flat_map(|b| check(b, &t)).collect();
        assert!(found.is_empty(), "{} gem(s) too early:\n{}", found.len(), found.join("\n"));
        // loyd.gg's corrections, the same as on the site (BUILD-KORREKTUREN-ERHAELTLICH.md).
        let get = |slug: &str| all.iter().find(|b| b["slug"] == slug).unwrap().to_string();
        assert!(get("ice-strike-invoker").contains("\"Rage I\"") && get("minion-army-infernalist").contains("\"Minion Splash I\"") && get("walking-calamity-shaman").contains("\"Fist of War I\""));
        let volcano = all.iter().find(|b| b["slug"] == "volcano-oracle").unwrap();
        let early = volcano["gemmen"].as_array().unwrap().iter().find(|s| s["ab"] == 6).unwrap();
        assert!(!early.to_string().contains("Fire Exposure"), "Noonyha: not for level 6–30");
    }

    /// The data before the correction (13.12.) had the early gems – the check sees them.
    #[test]
    fn the_check_finds_early_gems() {
        let t = tiers();
        let b = serde_json::json!({ "slug": "x", "level": [{ "at": { "de": "Ab Stufe 14" }, "gems": [{ "en": "Galvanic Shards" }] }],
            "gemmen": [{ "abschnitt": { "de": "Akt 2" }, "ab": 16, "gruppen": [{ "gemme": { "en": "Despair" }, "unterstuetzungen": [{ "en": "Heightened Curse" }] }] }] });
        assert_eq!(check(&b, &t).len(), 2);
    }
}
