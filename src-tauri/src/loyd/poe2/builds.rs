//! Build-Begleiter: the player picks a build from loyd.gg's `builds.json`
//! (per character); at each level up (Client.txt) a short note says which
//! passive point to take next, which new gems a section brings, and which
//! Ascendancy node after a trial. On the card: next point, next gem, the
//! next three steps, ticks, "Ich bin weiter", the build's page on loyd.gg.
//!
//! Points: the file names only the important nodes (notable, keystone),
//! each with the point it is taken with (`punkt`); the small nodes in
//! between just count. Points spent ≈ level − 1 (quest points come on top,
//! so the player may be ahead: ticks and "Ich bin weiter" follow them).
//! Gems: sections from a level on (`ab`), each with what is new (`neu`).
//! Ascendancy: trial 1 to 4; when a trial is due is a level guess
//! (`aszendenzStufen` in the field names), confirmed by a tick.
//!
//! Loaded like the route: loyd.gg, a copy kept, the copy built in; field
//! names in `builds-fields.json` (a copy in the app's folder overrides).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::route::{Text, fetch_first, keep};

pub const BUILT_IN: &str = include_str!("../../../../src/data/poe2/builds.json");
pub const BUILT_IN_FIELDS: &str = include_str!("../../../../src/data/poe2/builds-fields.json");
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
    /// The levels the trials are about due at (a guess; a tick confirms).
    pub asc_levels: Vec<u32>,
}

impl Fields {
    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join("poe2-builds-fields.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| serde_json::from_str(BUILT_IN_FIELDS).expect("built-in build field names"))
    }
}

#[derive(Debug, Clone, Default)]
pub struct Node {
    pub id: String,
    pub name: Text,
    pub point: u32,
}

#[derive(Debug, Clone, Default)]
pub struct GemStep {
    pub from: u32,
    pub gem: Text,
    pub support: Option<Text>,
}

#[derive(Debug, Clone, Default)]
pub struct AscStep {
    pub trial: u32,
    pub node: Text,
}

#[derive(Debug, Clone, Default)]
pub struct Build {
    pub slug: String,
    pub title: Text,
    pub url: Option<String>,
    pub cls: String,
    pub asc: Text,
    pub diff: String,
    pub tier: String,
    pub sum: i64,
    pub nodes: Vec<Node>,
    pub gems: Vec<GemStep>,
    pub asc_steps: Vec<AscStep>,
}

#[derive(Debug, Clone, Default)]
pub struct Builds {
    pub builds: Vec<Build>,
    pub note: Text,
    diff_names: BTreeMap<String, Text>,
    asc_levels: Vec<u32>,
}

fn pick<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    v.get(k)
}

impl Builds {
    pub fn parse(text: &str, f: &Fields) -> Option<Self> {
        let v: Value = serde_json::from_str(text).ok()?;
        let builds: Vec<Build> = pick(&v, &f.builds)?
            .as_array()?
            .iter()
            .filter_map(|b| {
                let mut nodes: Vec<Node> = pick(b, &f.passive)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .flat_map(|s| pick(s, &f.nodes).and_then(Value::as_array).cloned().unwrap_or_default())
                    .filter_map(|n| {
                        Some(Node {
                            id: pick(&n, &f.node_id).map(|x| x.to_string().trim_matches('"').to_string())?,
                            name: Text::from(Some(&n)),
                            point: pick(&n, &f.point)?.as_u64()? as u32,
                        })
                    })
                    .collect();
                nodes.sort_by_key(|n| n.point);
                let gems: Vec<GemStep> = pick(b, &f.gems)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .flat_map(|s| {
                        let from = pick(s, &f.from).and_then(Value::as_u64).unwrap_or(1) as u32;
                        pick(s, &f.new).and_then(Value::as_array).cloned().unwrap_or_default().into_iter().map(move |x| (from, x))
                    })
                    .map(|(from, x)| GemStep {
                        from,
                        gem: Text::from(pick(&x, &f.gem)),
                        support: (pick(&x, &f.kind).and_then(Value::as_str) != Some("gemme")).then(|| Text::from(pick(&x, &f.support))).filter(|t| !t.0.is_empty()),
                    })
                    .collect();
                let asc_steps = pick(b, &f.asc_path)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|a| Some(AscStep { trial: pick(a, &f.trial)?.as_u64()? as u32, node: Text::from(pick(a, &f.asc_node)) }))
                    .collect();
                Some(Build {
                    slug: pick(b, &f.slug)?.as_str()?.to_string(),
                    title: Text::from(pick(b, &f.title)),
                    url: pick(b, &f.url).and_then(Value::as_str).map(|u| if u.starts_with('/') { format!("{SITE}{u}") } else { u.to_string() }).filter(|u| u.starts_with(&format!("{SITE}/"))),
                    cls: pick(b, &f.cls).and_then(Value::as_str).unwrap_or("").to_string(),
                    asc: Text::from(pick(b, &f.asc)),
                    diff: pick(b, &f.diff).and_then(Value::as_str).unwrap_or("").to_string(),
                    tier: pick(b, &f.tier).and_then(Value::as_str).unwrap_or("").to_string(),
                    sum: pick(b, &f.sum).and_then(Value::as_i64).unwrap_or(0),
                    nodes,
                    gems,
                    asc_steps,
                })
            })
            .collect();
        let diff_names = pick(&v, &f.diff_names)
            .and_then(Value::as_object)
            .map(|m| m.iter().map(|(k, x)| (k.clone(), Text::from(Some(x)))).collect())
            .unwrap_or_default();
        (!builds.is_empty()).then(|| Builds { builds, note: Text::from(pick(&v, &f.note)), diff_names, asc_levels: f.asc_levels.clone() })
    }

    pub fn load(dir: &Path, f: &Fields) -> Self {
        std::fs::read_to_string(dir.join("poe2-builds.json"))
            .ok()
            .and_then(|t| Self::parse(&t, f))
            .or_else(|| Self::parse(BUILT_IN, f))
            .unwrap_or_default()
    }

    pub fn get(&self, slug: &str) -> Option<&Build> {
        self.builds.iter().find(|b| b.slug == slug)
    }

    /// The builds for the class the log names (its base class, or the
    /// Ascendancy after a trial), best first; an unknown class: all.
    pub fn for_class(&self, class: &str) -> Vec<&Build> {
        let c = class.trim().to_lowercase();
        let id = class_id(&c).map(str::to_string).or_else(|| {
            self.builds.iter().find(|b| b.asc.0.values().any(|n| n.to_lowercase() == c)).map(|b| b.cls.clone())
        });
        let mut out: Vec<&Build> = self.builds.iter().filter(|b| id.as_deref().is_none_or(|i| b.cls == i)).collect();
        out.sort_by_key(|b| -b.sum);
        out
    }

    /// The picker: builds for `class`, with rank and difficulty, in `lang`.
    pub fn picker_json(&self, class: &str, lang: &str) -> Value {
        let list: Vec<Value> = self
            .for_class(class)
            .iter()
            .map(|b| {
                json!({
                    "slug": b.slug, "title": b.title.get(lang), "tier": b.tier,
                    "diff": self.diff_names.get(&b.diff).and_then(|t| t.get(lang)).unwrap_or(&b.diff),
                })
            })
            .collect();
        json!({ "builds": list, "note": self.note.get(lang) })
    }
}

/// A class's id from its name in the log (German, English, French).
pub fn class_id(name: &str) -> Option<&'static str> {
    const NAMES: [(&str, [&str; 4]); 8] = [
        ("warrior", ["warrior", "krieger", "kriegerin", "guerrier"]),
        ("ranger", ["ranger", "waldläuferin", "waldläufer", "rôdeuse"]),
        ("huntress", ["huntress", "jägerin", "chasseresse", "jäger"]),
        ("witch", ["witch", "hexe", "sorcière", "hexer"]),
        ("sorceress", ["sorceress", "zauberin", "ensorceleuse", "zauberer"]),
        ("mercenary", ["mercenary", "söldner", "mercenaire", "söldnerin"]),
        ("monk", ["monk", "mönch", "moine", "mönchin"]),
        ("druid", ["druid", "druide", "druidin", "druidesse"]),
    ];
    let n = name.trim().to_lowercase();
    NAMES.iter().find(|(_, ns)| ns.contains(&n.as_str())).map(|(id, _)| *id)
}

/// One character's build and what is done.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Pick {
    /// The build; None with `none`: "Keinen Build".
    pub slug: Option<String>,
    pub none: bool,
    /// Ticked: "n:<node id>", "g:<index>", "a:<index>".
    pub ticked: BTreeSet<String>,
    /// Gem sections (their level) and trials already told about.
    pub told_sections: BTreeSet<u32>,
    pub told_trials: BTreeSet<u32>,
}

pub type Picks = BTreeMap<String, Pick>;

/// One step to show: what, its tick key, about when.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub key: String,
    pub text: String,
    pub level: u32,
}

fn t3<'a>(lang: &str, de: &'a str, en: &'a str, fr: &'a str) -> &'a str {
    match lang {
        "en" => en,
        "fr" => fr,
        _ => de,
    }
}

fn name(t: &Text, lang: &str) -> String {
    t.get(lang).unwrap_or("?").to_string()
}

impl Build {
    pub fn next_nodes(&self, p: &Pick) -> Vec<&Node> {
        self.nodes.iter().filter(|n| !p.ticked.contains(&format!("n:{}", n.id))).collect()
    }

    pub fn next_gems(&self, p: &Pick) -> Vec<(usize, &GemStep)> {
        self.gems.iter().enumerate().filter(|(i, _)| !p.ticked.contains(&format!("g:{i}"))).collect()
    }

    fn gem_text(g: &GemStep, lang: &str) -> String {
        match &g.support {
            Some(s) => format!("{} {} {} {}", t3(lang, "Verbinde", "Link", "Lie"), name(s, lang), t3(lang, "mit", "to", "à"), name(&g.gem, lang)),
            None => format!("{} {}", t3(lang, "Neu:", "New:", "Nouveau :"), name(&g.gem, lang)),
        }
    }

    /// The next steps (points, gems, Ascendancy) in the order they come.
    pub fn steps(&self, p: &Pick, levels: &[u32], lang: &str, n: usize) -> Vec<Step> {
        let mut out: Vec<Step> = Vec::new();
        for node in self.next_nodes(p).into_iter().take(n) {
            out.push(Step { key: format!("n:{}", node.id), text: format!("{} {}", t3(lang, "Passivpunkt:", "Passive point:", "Point passif :"), name(&node.name, lang)), level: node.point + 1 });
        }
        for (i, g) in self.next_gems(p).into_iter().take(n) {
            out.push(Step { key: format!("g:{i}"), text: Self::gem_text(g, lang), level: g.from });
        }
        for (i, a) in self.asc_steps.iter().enumerate().filter(|(i, _)| !p.ticked.contains(&format!("a:{i}"))).take(1) {
            let at = levels.get(a.trial.saturating_sub(1) as usize).copied().unwrap_or(99);
            out.push(Step { key: format!("a:{i}"), text: format!("{} {}: {}", t3(lang, "Aszendenz", "Ascendancy", "Ascendance"), a.trial, name(&a.node, lang)), level: at });
        }
        out.sort_by_key(|s| s.level);
        out.truncate(n);
        out
    }
}

/// What the level up to `level` brings, as one short note (None: nothing),
/// remembering which gem sections and trials were told about.
pub fn level_up_note(b: &Build, p: &mut Pick, levels: &[u32], level: u32, lang: &str) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    // Passive: points spent ≈ level − 1.
    let spent = level.saturating_sub(1);
    if let Some(n) = b.next_nodes(p).first() {
        let to_go = n.point.saturating_sub(spent);
        parts.push(if to_go <= 1 {
            format!("{} {}", t3(lang, "Passivpunkt: Nimm als Nächstes", "Passive point: take next", "Point passif : prends ensuite"), name(&n.name, lang))
        } else {
            format!("{} {to_go} {} {}", t3(lang, "Passivpunkt:", "Passive point:", "Point passif :"), t3(lang, "Punkte Richtung", "points towards", "points vers"), name(&n.name, lang))
        });
    }
    // A new gem section.
    let sections: BTreeSet<u32> = b.gems.iter().map(|g| g.from).filter(|f| *f <= level && !p.told_sections.contains(f)).collect();
    if let Some(&from) = sections.iter().max() {
        p.told_sections.extend(sections.iter().copied());
        let new: Vec<&GemStep> = b.gems.iter().filter(|g| g.from == from).collect();
        if let Some(first) = new.first() {
            let more = new.len().saturating_sub(1);
            let mut s = Build::gem_text(first, lang);
            if more > 0 {
                s.push_str(&format!(" (+{more} {})", t3(lang, "weitere", "more", "autres")));
            }
            s.push_str(t3(lang, " – aus ungeschliffenen Gemmen schleifen", " – cut them from uncut gems", " – à tailler dans des gemmes brutes"));
            parts.push(s);
        }
    }
    // A trial about due.
    for (i, at) in levels.iter().enumerate() {
        let trial = i as u32 + 1;
        if level >= *at && !p.told_trials.contains(&trial) {
            p.told_trials.insert(trial);
            let nodes: Vec<String> = b.asc_steps.iter().filter(|a| a.trial == trial).map(|a| name(&a.node, lang)).collect();
            if !nodes.is_empty() {
                parts.push(format!("{} {trial}: {} {}", t3(lang, "Aszendenz", "Ascendancy", "Ascendance"), t3(lang, "nimm", "take", "prends"), nodes.join(", ")));
            }
        }
    }
    (!parts.is_empty()).then(|| format!("{} {level} – {}", t3(lang, "Stufe", "Level", "Niveau"), parts.join(" · ")))
}

/// A build picked now: what lies before `level` is not told again.
pub fn picked(b: &Build, levels: &[u32], level: u32) -> Pick {
    let mut p = Pick { slug: Some(b.slug.clone()), ..Default::default() };
    p.told_sections = b.gems.iter().map(|g| g.from).filter(|f| *f <= level).collect();
    p.told_trials = levels.iter().enumerate().filter(|(_, at)| level >= **at).map(|(i, _)| i as u32 + 1).collect();
    p
}

/// "Ich bin weiter": everything up to `level` ticked (points and gems).
pub fn catch_up(b: &Build, p: &mut Pick, level: u32) {
    let spent = level.saturating_sub(1);
    for n in b.nodes.iter().filter(|n| n.point <= spent) {
        p.ticked.insert(format!("n:{}", n.id));
    }
    for (i, _) in b.gems.iter().enumerate().filter(|(_, g)| g.from <= level) {
        p.ticked.insert(format!("g:{i}"));
    }
}

/// The card's build part, in `lang`.
pub fn card_json(bs: &Builds, b: &Build, p: &Pick, level: u32, lang: &str) -> Value {
    let steps = b.steps(p, &bs.asc_levels, lang, 3);
    let node = b.next_nodes(p).first().map(|n| json!({ "key": format!("n:{}", n.id), "name": name(&n.name, lang), "point": n.point, "spent": level.saturating_sub(1) }));
    let gem = b.next_gems(p).first().map(|(i, g)| json!({ "key": format!("g:{i}"), "text": Build::gem_text(g, lang), "from": g.from }));
    json!({
        "slug": b.slug, "title": b.title.get(lang), "url": b.url, "note": bs.note.get(lang),
        "node": node, "gem": gem,
        "steps": steps.iter().map(|s| json!({ "key": s.key, "text": s.text, "level": s.level })).collect::<Vec<_>>(),
    })
}

/// Fetch from loyd.gg; Ok(true): a new copy kept.
pub fn download(dir: &Path, f: &Fields) -> Result<bool, String> {
    let text = fetch_first(&URLS, |t| Builds::parse(t, f).is_some())?;
    keep(dir, "poe2-builds.json", &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn builds() -> Builds {
        Builds::parse(BUILT_IN, &serde_json::from_str(BUILT_IN_FIELDS).unwrap()).expect("built-in builds")
    }

    #[test]
    fn the_real_file_reads_and_builds_go_by_class() {
        let bs = builds();
        assert!(bs.builds.len() >= 15);
        assert!(bs.builds.iter().all(|b| !b.nodes.is_empty() && !b.gems.is_empty() && b.url.is_some()), "every build has points, gems, a page");
        assert_eq!(bs.for_class("Hexe").iter().map(|b| b.cls.as_str()).collect::<BTreeSet<_>>(), BTreeSet::from(["witch"]));
        assert_eq!(bs.for_class("Infernalistin").len(), 2, "after the trial the log names the Ascendancy");
        assert_eq!(bs.for_class("Sorcière")[0].cls, "witch");
        assert_eq!(bs.for_class("Unbekannt").len(), bs.builds.len(), "unknown: all");
        let p = bs.picker_json("Krieger", "de");
        assert!(p["builds"].as_array().unwrap().iter().all(|b| b["tier"].is_string() && b["diff"].is_string()));
        assert!(p["note"].as_str().unwrap().contains("0.5"));
    }

    /// Level 1 to 40 with Boneshatter Titan: a note on most level ups, the
    /// first notable at about its point, Act 2's gems at 16, a trial.
    #[test]
    fn levels_one_to_forty() {
        let bs = builds();
        let b = bs.get("boneshatter-titan").unwrap();
        let mut p = picked(b, &bs.asc_levels, 1);
        let mut notes = Vec::new();
        for level in 2..=40 {
            if let Some(n) = level_up_note(b, &mut p, &bs.asc_levels, level, "de") {
                notes.push((level, n));
            }
            // The player takes the shown node when its point is reached.
            let spent = level - 1;
            let due: Vec<String> = b.next_nodes(&p).iter().filter(|n| n.point <= spent).map(|n| format!("n:{}", n.id)).collect();
            p.ticked.extend(due);
        }
        let at = |l: u32| notes.iter().find(|(x, _)| *x == l).map(|(_, n)| n.clone()).unwrap_or_default();
        assert!(at(6).contains("Nimm als Nächstes Brutal") || at(7).contains("Nimm als Nächstes Brutal"), "{:?}", &notes[..6]);
        assert!(at(3).contains("Punkte Richtung Brutal"), "{}", at(3));
        assert!(at(16).contains("Schmiedehammer") && at(16).contains("ungeschliffenen Gemmen"), "{}", at(16));
        assert!(notes.iter().any(|(_, n)| n.contains("Aszendenz 1: nimm Steinhaut")), "trial 1");
        assert!(notes.iter().all(|(_, n)| n.starts_with("Stufe ")));
        assert_eq!(notes.iter().filter(|(_, n)| n.contains("Schmiedehammer")).count(), 1, "a section is told once");
        let card = card_json(&bs, b, &p, 40, "de");
        assert!(card["node"]["point"].as_u64().unwrap() > 39, "points up to 39 ticked: {card}");
        assert_eq!(card["steps"].as_array().unwrap().len(), 3);
        assert_eq!(card["url"], "https://loyd.gg/poe2/starter-builds/boneshatter-titan");
    }

    #[test]
    fn picked_late_and_caught_up() {
        let bs = builds();
        let b = bs.get("boneshatter-titan").unwrap();
        let mut p = picked(b, &bs.asc_levels, 25);
        assert!(p.told_sections.contains(&16) && p.told_trials.contains(&1), "nothing old told again");
        catch_up(b, &mut p, 25);
        assert!(b.next_nodes(&p)[0].point > 24);
        assert!(b.next_gems(&p).iter().all(|(_, g)| g.from > 25));
        let n = level_up_note(b, &mut p, &bs.asc_levels, 26, "en").unwrap();
        assert!(n.starts_with("Level 26 – Passive point") && !n.contains("Ascendancy 1"), "{n}");
    }
}
