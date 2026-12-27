//! 2.4.0 „Eigenes Build“: the player's own builds, kept in the app's folder (`poe2-own-builds.json`) – up to `MAX`, each
//! with its name, the chosen stage and what the code said (`buildcode::Raw`, nothing of who made it). At the start they are
//! made anew (`ownbuild::make`), so new game data counts at once, and hung behind loyd.gg's builds. Nothing is sent.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::buildcode::{self, Problem, Raw};
use super::builds::{Build, Builds, class_id};
use super::buildfile;
use super::ownbuild::{self, Choice, Own, WhichClass};
use super::route::Text;

pub const FILE: &str = "poe2-own-builds.json";
pub const MAX: usize = 5;
/// The longest name (characters).
const NAME_MAX: usize = 30;
const LANGS: [&str; 3] = ["de", "en", "fr"];
const CLASSES: [&str; 10] = ["warrior", "ranger", "huntress", "mercenary", "monk", "witch", "sorceress", "druid", "duelist", "shadow"];

/// One build as kept in the file.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// Kept, not worked out again: the ticks hang on it.
    pub slug: String,
    /// The player's name for it; empty: „Mein Build · Titan“.
    pub name: String,
    pub class: Option<String>,
    pub stage: Option<usize>,
    pub raw: Raw,
}

impl Kept {
    fn make(&self) -> Result<Own, WhichClass> {
        let mut o = ownbuild::make(&self.raw, &Choice { class: self.class.clone(), stage: self.stage })?;
        if !self.slug.is_empty() {
            o.build.slug = self.slug.clone();
        }
        Ok(o)
    }
}

/// Why a build was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum No {
    Problem(Problem),
    /// Its class cannot be told: one of these.
    Class(Vec<&'static str>),
    Full,
}

#[derive(Debug, Clone, Default)]
pub struct Shelf {
    list: Vec<(Kept, Own)>,
    /// Kept ones that could not be made now: they stay in the file.
    odd: Vec<Kept>,
}

/// A name without line breaks and the game's markup, at most `NAME_MAX` long.
fn clean(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).filter(|c| !matches!(c, '{' | '}' | '<' | '>')).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(NAME_MAX).collect::<String>().trim_end().to_string()
}

fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect::<String>().trim_end().to_string()
}

/// „Mein Titan“, „Meine Amazone“, „Ma Sorcière“ – or „Mein Build“ when it is too long for the game's list.
fn game_name(b: &Build, lang: &str) -> String {
    let who = b.asc.get(lang).filter(|n| !n.is_empty()).map_or_else(|| buildfile::class_name(&b.cls, lang).to_string(), str::to_string);
    let she = matches!(b.cls.as_str(), "ranger" | "huntress" | "witch" | "sorceress");
    let vowel = who.chars().next().is_some_and(|c| "aeiouyhéèêâîôAEIOUYHÉÈÊÂÎÔ".contains(c));
    let my = match lang { "en" => "My", "fr" if she && !vowel => "Ma", "fr" => "Mon", _ if she => "Meine", _ => "Mein" };
    let s = format!("{my} {who}");
    if !who.is_empty() && s.chars().count() <= buildfile::NAME_MAX { s } else { match lang { "en" => "My build", "fr" => "Mon build", _ => "Mein Build" }.to_string() }
}

impl Shelf {
    pub fn load(dir: &Path) -> Self {
        let kept: Vec<Kept> = std::fs::read_to_string(dir.join(FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let mut s = Shelf::default();
        for k in kept {
            match k.make() {
                Ok(o) => s.list.push((k, o)),
                Err(_) => s.odd.push(k),
            }
        }
        s
    }

    pub fn save(&self, dir: &Path) -> bool {
        let all: Vec<&Kept> = self.list.iter().map(|(k, _)| k).chain(&self.odd).collect();
        crate::atomic_file::write(&dir.join(FILE), serde_json::to_string(&all).unwrap_or_default().as_bytes()).is_ok()
    }

    /// A pasted code. The same code again: the one kept (no second one). Returns its slug.
    pub fn add(&mut self, code: &str, class: Option<&str>) -> Result<String, No> {
        let raw = buildcode::read(code).map_err(No::Problem)?;
        let class = class.and_then(class_id).map(str::to_string);
        let mut k = Kept { class, raw, ..Default::default() };
        let own = k.make().map_err(|WhichClass(l)| No::Class(if l.is_empty() { CLASSES.to_vec() } else { l }))?;
        if own.build.nodes.is_empty() && own.build.gems.is_empty() {
            return Err(No::Problem(Problem::NothingInIt));
        }
        k.slug = own.build.slug.clone();
        if let Some((old, made)) = self.list.iter_mut().find(|(o, _)| o.slug == k.slug) {
            // Another class said this time: that one, name and stage stay.
            if k.class.is_some() && k.class != old.class {
                old.class = k.class;
                if let Ok(o) = old.make() {
                    *made = o;
                }
            }
            return Ok(k.slug);
        }
        if self.list.len() >= MAX {
            return Err(No::Full);
        }
        let slug = k.slug.clone();
        self.list.push((k, own));
        Ok(slug)
    }

    pub fn own(&self, slug: &str) -> Option<&Own> {
        self.list.iter().find(|(k, _)| k.slug == slug).map(|(_, o)| o)
    }

    pub fn rename(&mut self, slug: &str, name: &str) -> bool {
        self.list.iter_mut().find(|(k, _)| k.slug == slug).map(|(k, _)| k.name = clean(name)).is_some()
    }

    /// Another of the author's trees.
    pub fn set_stage(&mut self, slug: &str, stage: usize) -> bool {
        let Some((k, o)) = self.list.iter_mut().find(|(k, _)| k.slug == slug) else { return false };
        if stage >= o.stages.len() {
            return false;
        }
        let before = k.stage.replace(stage);
        match k.make() {
            Ok(new) => { *o = new; true }
            Err(_) => { k.stage = before; false }
        }
    }

    pub fn drop(&mut self, slug: &str) -> bool {
        let n = self.list.len();
        self.list.retain(|(k, _)| k.slug != slug);
        self.list.len() < n
    }

    /// The builds as the app uses them: with their names, in the game's list each its own.
    pub fn builds(&self) -> Vec<Build> {
        let mut used: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let mut titles: BTreeMap<String, u32> = BTreeMap::new();
        self.list
            .iter()
            .map(|(k, o)| {
                let mut b = o.build.clone();
                let mut short = BTreeMap::new();
                for l in LANGS {
                    let first = if k.name.is_empty() { game_name(&b, l) } else { cut(&k.name, buildfile::NAME_MAX) };
                    let had = used.entry(l).or_default();
                    let mut name = first.clone();
                    let mut n = 2;
                    while had.contains(&name) {
                        name = format!("{} {n}", cut(&first, buildfile::NAME_MAX - 2));
                        n += 1;
                    }
                    had.push(name.clone());
                    short.insert(l.to_string(), name);
                }
                b.short = Text(short);
                if !k.name.is_empty() {
                    b.title = Text(LANGS.iter().map(|l| (l.to_string(), k.name.clone())).collect());
                }
                // Two Titans: „Mein Build · Titan“ and „Mein Build · Titan 2“.
                let key = b.title.get("en").unwrap_or("").to_string();
                let n = titles.entry(key).or_insert(0);
                *n += 1;
                if *n > 1 {
                    b.title.0.values_mut().for_each(|t| *t = format!("{t} {n}"));
                }
                b
            })
            .collect()
    }

    /// Behind loyd.gg's builds (which are read anew when loyd.gg has new ones).
    pub fn attach(&self, bs: &mut Builds) {
        bs.builds.retain(|b| !ownbuild::is_own(&b.slug));
        bs.builds.extend(self.builds());
    }

    /// The window's list; `now`: the build picked.
    pub fn json(&self, now: Option<&str>, lang: &str) -> Value {
        let list: Vec<Value> = self
            .builds()
            .iter()
            .zip(&self.list)
            .map(|(b, (k, o))| {
                let who = b.asc.get(lang).filter(|a| !a.is_empty()).unwrap_or_else(|| buildfile::class_name(&b.cls, lang));
                json!({
                    "slug": b.slug, "title": b.title.get(lang), "name": k.name, "who": who, "points": b.points_total, "game": buildfile::short_name(b, lang),
                    "on": now == Some(b.slug.as_str()), "stages": o.stages, "stage": o.stage, "notes": o.notes(lang),
                })
            })
            .collect();
        json!({ "lang": lang, "list": list, "max": MAX, "full": self.list.len() >= MAX })
    }
}

impl No {
    pub fn json(&self, lang: &str) -> Value {
        match self {
            No::Problem(p) => json!({ "ok": false, "text": p.words(lang) }),
            No::Class(l) => json!({ "ok": false, "ask": l.iter().map(|c| json!([c, buildfile::class_name(c, lang)])).collect::<Vec<_>>() }),
            No::Full => json!({ "ok": false, "full": true, "text": match lang { "en" => "You already have 5 builds. Delete one first.", "fr" => "Tu as déjà 5 builds. Supprimes-en un d’abord.", _ => "Du hast schon 5 eigene Builds. Lösch zuerst eins." } }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::buildcode::tests::{CODES, code};
    use super::super::builds;
    use super::*;

    fn dir(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("loyd-own-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn five_at_most_the_same_code_once() {
        let mut s = Shelf::default();
        let mut slugs = Vec::new();
        for (_, c) in CODES.iter().take(5) {
            slugs.push(s.add(c, None).unwrap());
        }
        assert_eq!(s.add(CODES[5].1, None), Err(No::Full));
        assert_eq!(s.add(CODES[2].1, None).as_ref(), Ok(&slugs[2]), "the same one: no second, also when full");
        assert_eq!(s.builds().len(), 5);
        assert!(s.drop(&slugs[0]) && !s.drop(&slugs[0]));
        assert!(s.add(CODES[5].1, None).is_ok());
        for bad in ["", "https://pobb.in/abc", "nonsense!!", "eNrt"] {
            let n = s.builds().len();
            assert!(matches!(s.add(bad, None), Err(No::Problem(_))), "{bad}");
            assert_eq!(s.builds().len(), n);
        }
    }

    #[test]
    fn kept_and_read_back_the_same() {
        let d = dir("keep");
        let mut s = Shelf::load(&d);
        assert!(s.builds().is_empty(), "no file: none");
        let a = s.add(code("titan"), None).unwrap();
        let b = s.add(code("klasse-huntress"), None).unwrap();
        assert!(s.rename(&b, "  Speer {kalt}\n<b>  "));
        assert!(s.save(&d));
        let back = Shelf::load(&d);
        let ids = |s: &Shelf| s.builds().iter().map(|b| (b.slug.clone(), b.title.get("fr").unwrap().to_string(), b.nodes.iter().map(|n| n.id.clone()).collect::<Vec<_>>())).collect::<Vec<_>>();
        assert_eq!(ids(&s), ids(&back));
        assert_eq!(back.builds()[1].title.get("de"), Some("Speer kalt b"));
        assert!(back.own(&a).is_some());
        // Nothing of who made it, no code, in the file.
        let file = std::fs::read_to_string(d.join(FILE)).unwrap();
        assert!(!file.contains("accountName") && !file.contains(&code("titan")[..40]) && !file.contains("http"));
        // A broken file: none, no crash.
        std::fs::write(d.join(FILE), "[{\"raw\":").unwrap();
        assert!(Shelf::load(&d).builds().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// In the game's list: short, each its own, no name of loyd.gg's builds on another's.
    #[test]
    fn names_for_the_game() {
        for l in LANGS {
            let mut s = Shelf::default();
            for (_, c) in CODES.iter().take(5) {
                s.add(c, None).unwrap();
            }
            let names: Vec<String> = s.builds().iter().map(|b| buildfile::short_name(b, l)).collect();
            assert!(names.iter().all(|n| n.chars().count() <= buildfile::NAME_MAX && !n.starts_with(buildfile::NAME_PREFIX)), "{names:?}");
            assert_eq!(names.iter().collect::<std::collections::BTreeSet<_>>().len(), 5, "{names:?}");
        }
        let mut s = Shelf::default();
        let t = s.add(code("titan"), None).unwrap();
        assert_eq!(buildfile::short_name(&s.builds()[0], "de"), "Mein Titan");
        assert_eq!(buildfile::short_name(&s.builds()[0], "en"), "My Titan");
        // Two of the same: each its own name.
        let other = s.add(CODES.iter().map(|(_, c)| *c).find(|c| *c != code("titan")).unwrap(), None).unwrap();
        s.rename(&t, "Hammer");
        s.rename(&other, "Hammer");
        let bs = s.builds();
        assert_eq!([bs[0].title.get("de"), bs[1].title.get("de"), Some(buildfile::short_name(&bs[1], "de").as_str())], [Some("Hammer"), Some("Hammer 2"), Some("Hammer 2")]);
        s.rename(&t, "Erdbeben mit Stampfen");
        assert_eq!(buildfile::short_name(&s.builds()[0], "de"), "Erdbeben mit S");
        s.rename(&t, "   ");
        assert!(s.builds()[0].title.get("de").unwrap().starts_with("Mein Build"), "an empty name: the first one again");
    }

    #[test]
    fn another_stage_the_same_build() {
        let (_, c) = CODES.iter().find(|(_, c)| ownbuild::make(&buildcode::read(c).unwrap(), &Choice::default()).unwrap().stages.len() > 1).expect("a code with stages");
        let mut s = Shelf::default();
        let slug = s.add(c, None).unwrap();
        let (n, last) = (s.own(&slug).unwrap().stages.len(), s.own(&slug).unwrap().stage);
        let all = s.builds()[0].nodes.len();
        let other = (0..n).find(|i| *i != last).unwrap();
        assert!(s.set_stage(&slug, other) && !s.set_stage(&slug, 99));
        assert_eq!((s.builds()[0].slug.as_str(), s.own(&slug).unwrap().stage), (slug.as_str(), other));
        assert_ne!(s.builds()[0].nodes.len(), all);
        let d = dir("stage");
        s.save(&d);
        assert_eq!(Shelf::load(&d).own(&slug).unwrap().stage, other, "kept");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// New data from loyd.gg replaces its builds; the own ones hang behind again, once. The picker keeps them apart.
    #[test]
    fn behind_loyds_builds_and_apart_in_the_picker() {
        let fields = serde_json::from_str(builds::BUILT_IN_FIELDS).unwrap();
        let mut bs = Builds::parse(builds::BUILT_IN, &fields).unwrap();
        let ours = bs.builds.len();
        let before = bs.picker_json("Krieger", "de");
        let mut s = Shelf::default();
        s.add(code("titan"), None).unwrap();
        s.attach(&mut bs);
        s.attach(&mut bs);
        assert_eq!(bs.builds.len(), ours + 1);
        let v = bs.picker_json("Krieger", "de");
        assert_eq!(v["builds"], before["builds"], "loyd.gg's list as before");
        assert_eq!(v["own"].as_array().unwrap().len(), 1);
        assert_eq!(before["own"].as_array().unwrap().len(), 0);
        for class in ["", "Hexe", "Krieger"] {
            for all in [false, true] {
                let v = bs.picker_json_with(class, "en", all);
                assert!(v["builds"].as_array().unwrap().iter().all(|b| !ownbuild::is_own(b["slug"].as_str().unwrap())), "{class}");
                assert_eq!(v["own"].as_array().unwrap().len(), 1, "every class sees it");
            }
        }
    }

    /// From the paste to the card, for a character on its way with one of loyd.gg's builds.
    #[test]
    fn pasted_picked_renamed_and_gone() {
        let mut p = super::super::Poe2::for_test();
        p.builds = Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        p.run.character = Some("Me".into());
        p.run.class = Some("Krieger".into());
        p.run.level = 20;
        p.build_do("pick", "minion-army-infernalist");
        // Not taken: the build stays as it is.
        assert_eq!(p.own_add("https://pobb.in/abc", None)["ok"], false);
        assert_eq!(p.picked_slug(), Some("minion-army-infernalist"));
        let r = p.own_add(code("titan"), None);
        assert_eq!(r["ok"], true);
        let slug = r["slug"].as_str().unwrap().to_string();
        assert_eq!(p.picked_slug(), Some(slug.as_str()));
        let card = p.build_json("de");
        assert_eq!((card["own"].as_bool(), card["tree"].is_null(), card["url"].is_null()), (Some(true), true, true));
        assert!(card["node"]["name"].is_string() && card["gem"]["text"].is_string() && card["note"].is_string(), "{card}");
        assert_eq!(card["gameName"], "Mein Titan");
        assert!(p.tree_url().is_none(), "no page of loyd.gg for it");
        // The tree: the way behind the `#`, nothing of it before.
        let tree = |p: &super::super::Poe2, n: Option<&str>| p.tree_url_at(n).unwrap();
        let (q, h) = tree(&p, None).split_once('#').map(|(q, h)| (q.to_string(), h.to_string())).unwrap();
        assert_eq!(q.split_once("/poe2/").unwrap().1, "passivbaum?app=1");
        let field = |h: &str, k: &str| h.split('&').find_map(|f| f.strip_prefix(&format!("{k}="))).unwrap_or("").to_string();
        let b = p.builds.get(&slug).unwrap();
        assert!(h.starts_with("weg=1&klasse=warrior&asz=titan&punkte="));
        assert_eq!(field(&h, "punkte"), b.nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>().join("."));
        assert_eq!((field(&h, "gesetzt"), field(&h, "ziel")), ("18".into(), b.nodes[18].id.clone()), "level 20: 18 taken, the next is the 19th");
        assert_eq!(field(&h, "aszpunkte").split('.').count(), 8);
        assert_eq!((field(&h, "aszgesetzt").as_str(), field(&tree(&p, Some("16725")), "ziel").as_str()), ("0", "16725"));
        assert_eq!((p.report_info("1")["build"].as_str(), p.report_info("1")["buildName"].as_str()), (Some("eigenes"), Some("")), "nothing of it in a report");
        // The big tree: a word, not the build list.
        p.build_picker = false;
        p.need_build();
        assert!(!p.build_picker);
        // A tick stays with a new name and with new data from loyd.gg.
        let point = p.builds.get(&slug).unwrap().nodes[30].id.clone();
        p.build_do("tick", &format!("n:{point}"));
        p.build_do("tick", "x:0");
        assert_ne!(field(&tree(&p, None), "aszgesetzt"), "0");
        p.own_do("name", &slug, "Mein Hammer");
        p.builds = Builds::parse(builds::BUILT_IN, &p.build_fields).unwrap();
        p.attach_own();
        p.migrate_picks(1);
        assert_eq!(p.picked_slug(), Some(slug.as_str()));
        assert_eq!(p.build_json("fr")["title"], "Mein Hammer");
        assert!(p.picks["Me"].builds[&slug].ticked.contains(&format!("n:{point}")) && p.picks["Me"].builds[&slug].ticked.contains("x:0"));
        // To one of loyd.gg's and back.
        p.build_do("pick", "minion-army-infernalist");
        assert!(p.build_json("de")["own"].is_null() && tree(&p, None).contains("?build=minion-army-infernalist"));
        p.own_do("use", &slug, "");
        assert_eq!(p.own_json()["list"][0]["on"], true);
        // Gone: none picked, nothing else touched.
        p.own_do("drop", &slug, "");
        assert!(p.picked_slug().is_none() && p.builds.get(&slug).is_none());
        assert_eq!(p.build_json("de")["none"], true);
        assert!(p.picks["Me"].builds.contains_key("minion-army-infernalist") && !p.picks["Me"].builds.contains_key(&slug));
        p.own_do("drop", "minion-army-infernalist", "");
        assert!(p.builds.get("minion-army-infernalist").is_some(), "never one of loyd.gg's");
    }

    #[test]
    fn every_answer_in_three_languages() {
        for no in Problem::ALL.map(No::Problem).into_iter().chain([No::Full]) {
            let t: std::collections::BTreeSet<String> = LANGS.iter().map(|l| no.json(l)["text"].as_str().unwrap().to_string()).collect();
            assert_eq!(t.len(), 3, "{no:?}");
        }
        let ask = No::Class(CLASSES.to_vec()).json("fr");
        assert!(ask["ask"].as_array().unwrap().iter().all(|p| !p[1].as_str().unwrap().is_empty()));
    }
}
