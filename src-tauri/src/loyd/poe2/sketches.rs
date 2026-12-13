//! 2.1.37b Gebiets-Guide (was 2.1.37 Gebietskarte): what to do in each campaign
//! area in words first – the goal here, how to find the way (things that stay the
//! same however the area is built), what is worth a detour (permanent rewards),
//! what can be skipped – and a large sketch whose numbers 1-2-3 belong to those
//! lines. The text is the main thing; an area without a sure sketch shows the
//! text alone. Lines come from the route (its steps and rewards) and this file's
//! sentence; loyd.gg can give its own lines (`guide`) and its own drawing
//! (`skizze`, e.g. traced from Loyd's stream in the admin) per area.
//!
//! The 2.1.37 data, still read: our own sketch of each campaign area ("loyd-poe2-karten",
//! LOYDGG-WUENSCHE.md §16). PoE2 builds each area anew, so a sketch is only its
//! basic shape (corridor, open, loop, branching, cave, floors, town, arena),
//! where the waypoint, the boss and the goal usually are on the way from the
//! entrance to the exit, side paths, and one sentence in DE/EN/FR. Areas not
//! checked well enough show only the sentence and "wird zum Launch geprüft".
//!
//! Built in (src/data/poe2/gebietskarten.json); loyd.gg can send a newer copy
//! like the endgame data (data.rs), so new or changed areas on the launch day
//! (acts 5/6, 1.0) come without an app update. Only data, never code: a copy
//! that does not read as this format, or has far fewer areas, is dropped.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

pub const BUILT_IN: &str = include_str!("../../../../src/data/poe2/gebietskarten.json");
pub const URLS: [&str; 2] = ["https://loyd.gg/data/poe2/gebietskarten.json", "https://poe2-hub.loyd-gg.pages.dev/data/poe2/gebietskarten.json"];
pub const KEPT: &str = "poe2-gebietskarten.json";
pub const FORMAT: &str = "loyd-poe2-karten";
pub const SHAPES: [&str; 8] = ["schlauch", "offen", "ring", "verzweigt", "hoehle", "stockwerke", "stadt", "arena"];
pub const SPOTS: [&str; 5] = ["anfang", "mitte", "ende", "seite", "ueberall"];

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Area {
    pub id: Option<String>,
    /// The area's names as the log writes them, per language.
    pub namen: BTreeMap<String, Vec<String>>,
    pub form: Option<String>,
    pub geprueft: bool,
    pub wegpunkt: Option<String>,
    pub boss: Option<String>,
    pub ziel: Option<String>,
    /// Side paths (other areas' English names).
    pub neben: Vec<String>,
    pub weg: BTreeMap<String, String>,
    /// 2.1.37b: loyd.gg's own lines for this area (replace the ones made from the route).
    pub guide: Option<Guide>,
    /// 2.1.37b: loyd.gg's own drawing (replaces the sketch made from `form`).
    pub skizze: Option<Drawing>,
    /// 2.1.46: our own correction (Loyd's stream maps) – kept over a copy from loyd.gg until it has it.
    pub eigen: bool,
    /// 2.1.47: loyd.gg's page for the area ("/poe2/sekhemas"), a small link under the guide.
    pub loydgg: Option<String>,
}

/// loyd.gg's own guide lines (each a text in DE/EN/FR, `nr` its point on the sketch).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Guide {
    pub ziel: Vec<Line>,
    pub weg: Vec<Line>,
    pub lohnt: Vec<Line>,
    pub skip: Vec<Line>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Line {
    pub nr: Option<u8>,
    pub de: Option<String>,
    pub en: Option<String>,
    pub fr: Option<String>,
}

impl Line {
    fn get(&self, lang: &str) -> Option<&str> {
        let mine = match lang { "de" => self.de.as_deref(), "fr" => self.fr.as_deref(), _ => self.en.as_deref() };
        mine.or(self.de.as_deref()).or(self.en.as_deref()).filter(|t| !t.trim().is_empty())
    }
}

/// loyd.gg's own drawing in a 280×150 box: paths (SVG path data, numbers and
/// letters only) and numbered points.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Drawing {
    /// The recommended way (one line, the numbers lie on it).
    pub wege: Vec<String>,
    /// 2.1.39: the walkable area's outline(s), drawn as faint ground.
    pub flaeche: Vec<String>,
    /// 2.1.39: side paths (to side areas, optional bosses), drawn dashed.
    pub nebenwege: Vec<String>,
    pub punkte: Vec<Point>,
    /// Who drew it ("loyd.gg").
    pub von: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Point {
    /// 1–9: its number on the way (the guide line with the same place); 0: no number.
    pub nr: u8,
    pub x: f64,
    pub y: f64,
    /// "eingang", "ausgang", "wegpunkt", "boss", "bossopt" (optional boss), "ziel", "neben".
    pub art: String,
    /// 2.1.39: the area an exit or side point leads to (English name, as the route
    /// names it) – its guide line gets this point's number.
    pub gebiet: String,
    /// 2.1.39: a short label (DE/EN/FR, at most 24 characters).
    pub text: BTreeMap<String, String>,
    /// 2.1.39: where the label stands: "l", "r", "o" (above), "u" (below); empty: by itself.
    pub lage: String,
}

pub const POINT_KINDS: [&str; 7] = ["eingang", "ausgang", "wegpunkt", "boss", "bossopt", "ziel", "neben"];

/// 2.1.39: where a label stands so it lies whole in the 280×150 box (the overlay's
/// drawing does the same): the wished side, else the other side, else above/below.
/// Width estimated for 11 px bold Inter. Returns (side, left edge, right edge, top, bottom).
pub fn label_box(x: f64, y: f64, numbered: bool, text: &str, lage: &str) -> (&'static str, f64, f64, f64, f64) {
    let w = text.chars().count() as f64 * 6.7;
    let d = if numbered { 14.0 } else { 9.0 };
    let at = |pos: &str| -> (f64, f64, f64, f64) {
        match pos {
            "r" => (x + d, x + d + w, y - 7.0, y + 5.0),
            "l" => (x - d - w, x - d, y - 7.0, y + 5.0),
            "o" => (x - w / 2.0, x + w / 2.0, y - d - 9.0, y - d + 3.0),
            _ => (x - w / 2.0, x + w / 2.0, y + d - 1.0, y + d + 11.0),
        }
    };
    let fits = |b: (f64, f64, f64, f64)| b.0 >= 1.0 && b.1 <= 279.0 && b.2 >= 1.0 && b.3 <= 149.0;
    let first = match lage { "l" | "r" | "o" | "u" => lage, _ if x < 200.0 => "r", _ => "l" };
    let order: [&'static str; 4] = match first { "l" => ["l", "r", "u", "o"], "r" => ["r", "l", "u", "o"], "o" => ["o", "u", "l", "r"], _ => ["u", "o", "l", "r"] };
    let pick = order.iter().copied().find(|p| fits(at(p))).unwrap_or(order[0]);
    let b = at(pick);
    (pick, b.0, b.1, b.2, b.3)
}

/// 2.1.39: our own drawings per area are shown (the old shape sketches stay off, `SHOW_SKETCHES`).
pub const SHOW_DRAWN: bool = true;

impl Drawing {
    /// Only path data and points inside the box: never markup, never a link.
    fn clean(mut self) -> Option<Self> {
        let path_ok = |p: &String| p.len() <= 2000 && !p.is_empty() && p.chars().all(|c| "MLCQSHVZAmlcqshvza0123456789 .,-".contains(c));
        self.wege.retain(path_ok);
        self.wege.truncate(12);
        self.flaeche.retain(path_ok);
        self.flaeche.truncate(6);
        self.nebenwege.retain(path_ok);
        self.nebenwege.truncate(12);
        self.punkte.retain(|p| p.nr <= 9 && (0.0..=280.0).contains(&p.x) && (0.0..=150.0).contains(&p.y) && POINT_KINDS.contains(&p.art.as_str()));
        for p in &mut self.punkte {
            p.text.retain(|l, t| ["de", "en", "fr"].contains(&l.as_str()) && t.chars().count() <= 24);
            p.gebiet.truncate(60);
            if !["l", "r", "o", "u"].contains(&p.lage.as_str()) {
                p.lage.clear();
            }
        }
        self.punkte.truncate(16);
        self.von.truncate(40);
        (!self.wege.is_empty()).then_some(self)
    }
}

/// What the guide needs from the route about an area (route.rs), in the player's language.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    /// Steps: (text, optional, boss, reward text if any and permanent).
    pub steps: Vec<(String, bool, bool, Option<String>)>,
    /// The area's own permanent rewards.
    pub rewards: Vec<String>,
    pub town: bool,
}

/// A side path's facts: its name in the player's language, whether it must be
/// done, its permanent reward (if any).
pub struct Side {
    pub name: String,
    pub needed: bool,
    pub reward: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Sketches {
    pub areas: Vec<Area>,
    pub stand: String,
    /// 2.1.38b: sketches drawn at all. Off: Loyd found in the game that our shape
    /// sketches look nearly alike in every area and do not match the real maps
    /// (Lichtfall branches, the Grelwood is a large open field) – they mislead.
    /// The guide shows only its lines. Code and format stay for 2.1.39 (own
    /// sketches per area from Loyd's checkpoint map screenshots).
    pub show: bool,
}

/// 2.1.38b: our sketches off until real ones per area exist (2.1.39).
pub const SHOW_SKETCHES: bool = false;

/// 2.1.38b: an optional step as a short name for "Optional – kannst du auslassen:
/// Dornengeist, Areagne": a boss step without its verb, article and title
/// ("Den Dornengeist besiegen" → "Dornengeist", "Defeat Areagne, Forgotten
/// Witch" → "Areagne", "Vaincre La Cloche" → "Cloche"); other steps as written.
pub fn short_name(text: &str, lang: &str, boss: bool) -> String {
    let t = text.trim();
    if !boss {
        return t.to_string();
    }
    let t = match lang {
        "de" => t.strip_suffix(" besiegen").unwrap_or(t),
        "fr" => t.strip_prefix("Vaincre ").unwrap_or(t),
        _ => t.strip_prefix("Defeat ").unwrap_or(t),
    };
    let articles: &[&str] = match lang {
        "de" => &["Den ", "Die ", "Das ", "Der "],
        "fr" => &["le ", "la ", "les ", "Le ", "La ", "Les ", "l’", "l'", "L’", "L'"],
        _ => &["The ", "the "],
    };
    let t = articles.iter().find_map(|a| t.strip_prefix(a)).unwrap_or(t);
    let t = t.split(", ").next().unwrap_or(t).trim().trim_end_matches(',');
    t.to_string()
}

impl Sketches {
    /// The text as loyd.gg's format; None for anything else. Unknown shapes
    /// or places are dropped from that area (it keeps its sentence), never guessed.
    pub fn parse(text: &str) -> Option<Self> {
        let v: Value = super::names::fill_text(text)?; // 2.1.37b: the game's German and French names
        if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return None;
        }
        let mut areas: Vec<Area> = serde_json::from_value(v.get("gebiete")?.clone()).ok()?;
        for a in &mut areas {
            let ok = |x: &Option<String>| x.as_deref().is_none_or(|s| SPOTS.contains(&s));
            if !a.form.as_deref().is_some_and(|f| SHAPES.contains(&f)) {
                a.form = None;
                a.geprueft = false;
            }
            if !ok(&a.wegpunkt) || !ok(&a.boss) || !ok(&a.ziel) {
                a.geprueft = false;
            }
            a.neben.truncate(4);
            a.skizze = a.skizze.take().and_then(Drawing::clean);
            a.weg.retain(|_, s| s.chars().count() <= 200);
        }
        areas.retain(|a| a.id.is_some() || !a.namen.is_empty());
        (!areas.is_empty()).then(|| Sketches { areas, stand: v.get("stand").and_then(Value::as_str).unwrap_or("").to_string(), show: SHOW_SKETCHES })
    }

    /// loyd.gg's copy kept in the app's folder, else the one built in.
    pub fn load(dir: &Path) -> Self {
        let mut s = std::fs::read_to_string(dir.join(KEPT)).ok().and_then(|t| Self::parse(&t)).unwrap_or_else(|| Self::parse(BUILT_IN).unwrap_or_default());
        s.keep_ours(&Self::parse(BUILT_IN).unwrap_or_default());
        s
    }

    /// 2.1.46: our corrections (`eigen`, from Loyd's stream maps: areas built anew each visit, the
    /// Sekhemas guide) over the same areas of a copy from loyd.gg; ones it lacks are added.
    pub fn keep_ours(&mut self, built_in: &Sketches) {
        for o in built_in.areas.iter().filter(|a| a.eigen) {
            let same = |a: &Area| match (&a.id, &o.id) {
                (Some(x), Some(y)) => x == y,
                _ => a.namen.get("en").zip(o.namen.get("en")).is_some_and(|(x, y)| x.iter().any(|n| y.contains(n))),
            };
            match self.areas.iter_mut().find(|a| same(a)) {
                Some(a) => *a = o.clone(),
                None => self.areas.push(o.clone()),
            }
        }
    }

    /// The area by the route's id, else by a name the log wrote.
    /// 2.1.51: by the route area's id or one it had before (`frueher` – the drawings know the old ids).
    pub fn find_ids(&self, ids: &[&str], names: &[&str]) -> Option<&Area> {
        ids.iter().find_map(|id| self.areas.iter().find(|a| a.id.as_deref() == Some(*id))).or_else(|| self.find(None, names))
    }

    pub fn find(&self, route_id: Option<&str>, names: &[&str]) -> Option<&Area> {
        route_id
            .and_then(|id| self.areas.iter().find(|a| a.id.as_deref() == Some(id)))
            .or_else(|| self.areas.iter().find(|a| a.namen.values().flatten().any(|n| names.iter().any(|m| n.eq_ignore_ascii_case(m)))))
    }

    /// What the "Gebiets-Guide" window shows: the lines (goal, way, worth it,
    /// skip), each with the number of its place on the sketch, and the sketch
    /// (our shape or loyd.gg's drawing) only where it is sure.
    pub fn json(&self, area: Option<&Area>, lang: &str, facts: Option<&Facts>, side: &dyn Fn(&str) -> Side) -> Value {
        if area.is_none() && facts.is_none() {
            return json!({ "known": false });
        }
        let empty = Area::default();
        let a = area.unwrap_or(&empty);
        let way = a.weg.get(lang).or_else(|| a.weg.get("en")).or_else(|| a.weg.get("de")).cloned();
        let drawn = a.skizze.as_ref();
        let sketch = (SHOW_DRAWN && drawn.is_some()) || (self.show && a.geprueft && a.form.is_some());
        // The places on our sketch a line can point at, in the order they get numbers.
        let open_ended = !matches!(a.form.as_deref(), Some("stadt") | Some("arena"));
        let place_of = |what: &str| -> Option<&'static str> {
            if !sketch || drawn.is_some() {
                return None;
            }
            match what {
                "boss" if a.boss.is_some() => Some("boss"),
                "boss" | "goal" if a.ziel.is_some() => Some("goal"),
                "goal" if a.boss.is_some() => Some("boss"),
                "exit" if open_ended => Some("exit"),
                "side" if !a.neben.is_empty() => Some("side"),
                _ => None,
            }
        };
        // 2.1.39: on our own drawing, a line's number is its point's (by kind; a side
        // area by the area the point leads to).
        let drawn_nr = |what: &str, to: Option<&str>| -> Option<u8> {
            let d = drawn.filter(|_| sketch)?;
            let arts: &[&str] = match what {
                "boss" => &["boss", "bossopt"],
                "bossopt" => &["bossopt", "boss"],
                "goal" => &["ziel", "boss"],
                "exit" => &["ausgang"],
                "side" => &["neben", "ausgang"],
                _ => &[],
            };
            // The first kind named wins (a required boss before an optional one).
            arts.iter().find_map(|art| d.punkte.iter().filter(|p| p.nr > 0 && p.art == *art).find(|p| to.is_none_or(|n| p.gebiet.eq_ignore_ascii_case(n))).map(|p| p.nr))
        };
        let mut points: Vec<(String, u8)> = Vec::new();
        let mut lines: Vec<Value> = Vec::new();
        let mut push = |kind: &str, text: Option<String>, side_name: Option<String>, at: Option<&str>, nr: Option<u8>| {
            let nr = nr.or_else(|| {
                let at = at?;
                Some(match points.iter().find(|(p, _)| p == at) {
                    Some((_, n)) => *n,
                    None => {
                        let n = points.len() as u8 + 1;
                        points.push((at.to_string(), n));
                        n
                    }
                })
            });
            lines.push(json!({ "kind": kind, "text": text, "side": side_name, "nr": nr }));
        };
        // 2.1.47: our guide's lines first; the route's facts fill what the guide leaves out (Keth's guide
        // tells the way, the route still its reward and its optional boss).
        let own = |k: &str| a.guide.as_ref().is_some_and(|g| match k { "ziel" => !g.ziel.is_empty(), "weg" => !g.weg.is_empty(), "lohnt" => !g.lohnt.is_empty(), _ => !g.skip.is_empty() });
        if let Some(g) = &a.guide {
            for (kind, list) in [("ziel", &g.ziel), ("weg", &g.weg), ("lohnt", &g.lohnt), ("skip", &g.skip)] {
                for l in list {
                    if let Some(t) = l.get(lang) {
                        push(kind, Some(t.to_string()), None, None, l.nr.filter(|_| sketch));
                    }
                }
            }
        }
        if a.guide.is_none() || facts.is_some() {
            let f = facts.cloned().unwrap_or_default();
            if !own("ziel") {
                for (text, optional, boss, _) in f.steps.iter().filter(|s| !s.1) {
                    let _ = optional;
                    push("ziel", Some(text.clone()), None, place_of(if *boss { "boss" } else { "goal" }), drawn_nr(if *boss { "boss" } else { "goal" }, None));
                }
            }
            if let Some(w) = way.as_ref().filter(|_| !own("weg") && a.guide.is_none()) {
                push("weg", Some(w.clone()), None, place_of("exit"), drawn_nr("exit", None));
            }
            // 2.1.47 (Loyd live, Keth: "Lohnt sich: 2 Waffenset-Punkte" and "Optional – kannst du auslassen: Kabala"
            // at once): an optional boss the area's reward is for is said once – "Optional, lohnt sich aber".
            let named: Vec<String> = f.steps.iter().filter(|s| s.1 && s.3.is_none()).map(|(text, _, boss, _)| short_name(text, lang, *boss)).filter(|n| !n.is_empty()).collect();
            let worth_it = |r: &str| named.iter().find(|n| r.contains(n.as_str())).cloned();
            let mut paid: Vec<String> = Vec::new();
            for r in &f.rewards {
                // An area reward mostly comes from an optional boss (Crowbell, Candlemass), else the boss.
                match worth_it(r) {
                    Some(n) => {
                        paid.push(n);
                        push("optLohnt", Some(r.clone()), None, place_of("boss"), drawn_nr("bossopt", None));
                    }
                    None => push("lohnt", Some(r.clone()), None, place_of("boss"), drawn_nr("bossopt", None)),
                }
            }
            for (text, _, boss, reward) in f.steps.iter().filter(|s| s.1 && s.3.is_some()) {
                push("lohnt", Some(format!("{text} – {}", reward.clone().unwrap_or_default())), None, place_of(if *boss { "boss" } else { "goal" }), drawn_nr(if *boss { "bossopt" } else { "goal" }, None));
            }
            for n in &a.neben {
                let s = side(n);
                if s.needed {
                    continue;
                }
                match s.reward {
                    Some(r) => push("lohnt", Some(r), Some(s.name), place_of("side"), drawn_nr("side", Some(n))),
                    None => push("skip", None, Some(s.name), place_of("side"), drawn_nr("side", Some(n))),
                }
            }
            // 2.1.38b ("Den Dornengeist besiegen" under "Überspringen" read like an
            // order): the optional steps as one line of short names.
            let optional: Vec<String> = named.iter().filter(|n| !paid.contains(n)).cloned().collect();
            if !optional.is_empty() && !own("skip") {
                push("skip", Some(optional.join(", ")), None, None, None);
            }
            // The whole area: a side path of another area (a dead end like the Mud
            // Burrow) with nothing to do and nothing to keep. Not an area on the way
            // (the Grelwood: its bosses are optional, the way leads through it).
            let side_path = a.namen.get("en").into_iter().flatten().any(|n| self.areas.iter().any(|o| o.neben.iter().any(|x| x.eq_ignore_ascii_case(n))));
            if side_path && facts.is_some() && !f.town && !f.steps.is_empty() && f.steps.iter().all(|s| s.1 && s.3.is_none()) && f.rewards.is_empty() {
                push("skip", None, None, None, None);
            }
        }
        let points: Vec<Value> = match drawn {
            Some(d) => d.punkte.iter().map(|p| json!({ "nr": (p.nr > 0).then_some(p.nr), "x": p.x, "y": p.y, "art": p.art, "label": p.text.get(lang).or_else(|| p.text.get("en")), "pos": p.text.get(lang).or_else(|| p.text.get("en")).map(|t| label_box(p.x, p.y, p.nr > 0, t, &p.lage).0) })).collect(),
            None => points.iter().map(|(at, n)| json!({ "nr": n, "at": at })).collect(),
        };
        let mut v = json!({
            "known": true,
            "link": a.loydgg.as_deref().filter(|p| super::lexikon::path_ok(p)),
            "checked": sketch,
            "lines": lines,
            "points": points,
            "way": way,
        });
        if let Some(d) = drawn {
            v["drawn"] = json!({ "paths": d.wege, "area": d.flaeche, "sidePaths": d.nebenwege, "by": d.von });
        } else if sketch {
            v["shape"] = json!(a.form);
            v["waypoint"] = json!(a.wegpunkt);
            v["boss"] = json!(a.boss);
            v["goal"] = json!(a.ziel);
            v["sideExits"] = json!(a.neben.iter().map(|n| side(n).name).collect::<Vec<_>>());
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_sketches_read_and_cover_acts_one_to_four() {
        let mut s = Sketches::parse(BUILT_IN).expect("built-in sketches");
        s.show = true; // the drawing logic, kept for 2.1.39
        assert!(s.areas.len() >= 80, "acts 1–4 and the interludes");
        let route = super::super::route::Route::from_json(super::super::route::BUILT_IN_ROUTE, &serde_json::from_str(super::super::route::BUILT_IN_FIELDS).unwrap()).unwrap();
        // 2.1.51: acts 1–4 (and their interludes) by the game's id or the old one in `frueher`.
        for a in route.areas.iter().filter(|a| a.act <= 4) {
            let ids: Vec<&str> = std::iter::once(a.id.as_str()).chain(a.earlier.iter().map(String::as_str)).collect();
            assert!(s.find_ids(&ids, &[]).is_some(), "every route area of acts 1–4 has an entry: {} {:?}", a.id, a.earlier);
        }
        for a in &s.areas {
            for l in ["de", "en", "fr"] {
                assert!(a.weg.get(l).is_some_and(|w| !w.is_empty()), "a sentence in {l}: {:?}", a.namen);
            }
            if a.geprueft {
                assert!(a.form.is_some());
            }
        }
        // Checked ones have a sketch; unsure ones only the lines.
        let side = |n: &str| Side { name: n.to_string(), needed: false, reward: None };
        // 2.1.38: the Riverbank's layout is not described by the source – only its lines.
        assert!(!s.find(Some("G1_1"), &[]).unwrap().geprueft);
        // An old shape sketch (Keth, shown only when switched on). 2.1.47: our guide (landmarks, the relic), and
        // its optional boss with the reward said once – "Optional, lohnt sich aber" (Loyd live).
        let keth = s.find(Some("x2_keth"), &[]).unwrap();
        let f = Facts { steps: vec![("Kabala besiegen".into(), true, true, None)], rewards: vec!["2 Waffenset-Passivpunkte (für Kabala)".into()], town: false };
        let v = s.json(Some(keth), "de", Some(&f), &side);
        assert_eq!(v["checked"], true);
        assert_eq!(v["shape"], "offen");
        assert_eq!(v["lines"][0]["kind"], "ziel");
        assert!(v["lines"][0]["text"].as_str().unwrap().contains("Die Verlorene Stadt"), "{v}");
        let lines = v["lines"].as_array().unwrap();
        assert!(lines.iter().any(|l| l["kind"] == "optLohnt" && l["text"].as_str().is_some_and(|t| t.contains("Waffenset"))), "{v}");
        assert!(!lines.iter().any(|l| l["kind"] == "skip" && l["text"].as_str().is_some_and(|t| t.contains("Kabala"))), "not also under skip: {v}");
        assert!(lines.iter().any(|l| l["text"].as_str().is_some_and(|t| t.contains("Kabala-Clan-Relikt"))), "where the relic drops: {v}");
        // Mastodon-Ödlande: both exits, the main way first; the Well of Souls explained.
        let m = s.find(None, &["Mastodon-Ödlande"]).unwrap();
        let v = s.json(Some(m), "de", None, &side);
        assert!(v["lines"][0]["text"].as_str().unwrap().contains("Die Knochengruben"), "{v}");
        let w = s.find(None, &["The Well of Souls"]).unwrap();
        let v = s.json(Some(w), "de", None, &side).to_string();
        assert!(v.contains("verhülltem entweihtem Modifikator") && v.contains("Weltkarte"), "{v}");
        // 2.1.39: our own drawing (Ogham Manor) – its numbers are the guide lines' numbers.
        let manor = s.find(Some("x1_ogham_manor"), &[]).unwrap();
        let f = Facts { steps: vec![("Graf Geonor besiegen".into(), false, true, None), ("Lichtmess besiegen".into(), true, true, None)], rewards: vec!["+20 Leben".into()], town: false };
        let v = s.json(Some(manor), "de", Some(&f), &side);
        assert_eq!(v["checked"], true);
        assert!(v.get("shape").is_none() && !v["drawn"]["paths"].as_array().unwrap().is_empty());
        assert_eq!((v["lines"][0]["kind"].as_str(), v["lines"][0]["nr"].as_u64()), (Some("ziel"), Some(2)), "Geonor is point 2: {v}");
        let reward = v["lines"].as_array().unwrap().iter().find(|l| l["kind"] == "lohnt").unwrap();
        assert_eq!(reward["nr"], 1, "the life reward is Candlemass, point 1");
        assert!(v["points"].as_array().unwrap().iter().any(|p| p["label"] == "Etage 1"));
        let shrines = s.find(Some("x2_buried_shrines"), &[]).unwrap();
        let v = s.json(Some(shrines), "fr", None, &side);
        assert_eq!(v["checked"], false);
        assert!(v.get("shape").is_none(), "no sketch where we are not sure");
        assert!(v["lines"].as_array().unwrap().iter().all(|l| l["nr"].is_null()), "no numbers without a sketch");
        assert!(v["way"].as_str().unwrap().contains("couronne"));
        // An area not in the route, found by the name in the log – any language.
        assert!(s.find(None, &["Kedge Bay"]).is_some());
        assert!(s.find(None, &["Holten-Anwesen"]).is_some(), "an interlude area in a German game");
        assert!(s.find(None, &["Le Domaine de Holten"]).is_some(), "… and in a French one");
        assert_eq!(s.json(s.find(None, &["Nowhere"]), "de", None, &side)["known"], false);
    }

    /// Worth a detour, skip it: permanent rewards are worth it, an optional step or
    /// side path without one can be skipped; a dead end with nothing says so.
    #[test]
    fn the_guide_says_what_is_worth_it_and_what_to_skip() {
        let mut s = Sketches::parse(BUILT_IN).unwrap();
        s.show = true;
        let clearfell = s.find(Some("x1_clearfell"), &[]).unwrap();
        let f = Facts { steps: vec![("Besiegen: Beira".into(), false, true, None)], rewards: vec!["+10 % Kälteresistenz".into()], town: false };
        let v = s.json(Some(clearfell), "de", Some(&f), &|n| Side { name: format!("[{n}]"), needed: false, reward: None });
        let kinds: Vec<&str> = v["lines"].as_array().unwrap().iter().map(|l| l["kind"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["ziel", "weg", "lohnt", "skip"]);
        assert_eq!(v["lines"][3]["side"], "[Mud Burrow]", "the side path without a reward can be skipped");
        assert_eq!(v["lines"][2]["nr"], v["lines"][0]["nr"], "the reward is where the boss is");
        let burrow = s.find(Some("x1_mud_burrow"), &[]).unwrap();
        let f = Facts { steps: vec![("Besiegen: Der Verschlinger".into(), true, true, None)], rewards: vec![], town: false };
        let v = s.json(Some(burrow), "de", Some(&f), &|n| Side { name: n.into(), needed: false, reward: None });
        let last = v["lines"].as_array().unwrap().last().unwrap().clone();
        assert!(last["kind"] == "skip" && last["text"].is_null() && last["side"].is_null(), "the whole area can be skipped: {v}");
        // The Grelwood: only optional bosses, but the way leads through it – never "skip it all".
        let grelwood = s.find(Some("x1_grelwood"), &[]).unwrap();
        let f = Facts { steps: vec![("Der Dornengeist".into(), true, true, None)], rewards: vec![], town: false };
        let v = s.json(Some(grelwood), "de", Some(&f), &|n| Side { name: n.into(), needed: true, reward: None });
        assert!(v["lines"].as_array().unwrap().iter().all(|l| !(l["kind"] == "skip" && l["text"].is_null() && l["side"].is_null())), "{v}");
    }

    /// 2.1.38 (a tester saw a clearly wrong sketch): a sketch only where the source
    /// (poe2db.tw, acts 1–4, read 07.12.2026) describes the area's layout and it fits
    /// our shape; a point only where its place is written there. A wrong sketch is
    /// worse than none – this list changes only with a source.
    #[test]
    fn only_areas_the_source_describes_have_a_sketch() {
        let s = Sketches::parse(BUILT_IN).unwrap();
        let mut checked: Vec<(&str, &str)> = s.areas.iter().filter(|a| a.geprueft).map(|a| (a.namen["en"][0].as_str(), a.form.as_deref().unwrap())).collect();
        checked.sort();
        let mut want = vec![
            ("Aggorat", "offen"), ("Apex of Filth", "offen"), ("Cemetery of the Eternals", "offen"), ("Hunting Grounds", "offen"),
            ("Jungle Ruins", "offen"), ("Keth", "offen"), ("Mastodon Badlands", "offen"), ("Mawdun Mine", "schlauch"),
            ("Mud Burrow", "schlauch"), ("Ogham Farmlands", "offen"), ("Ogham Manor", "stockwerke"), ("Temple of Kopec", "stockwerke"),
            ("The Bone Pits", "offen"), ("The Drowned City", "offen"), ("The Grim Tangle", "schlauch"),
            ("The Molten Vault", "schlauch"), ("The Titan Grotto", "hoehle"), ("The Venom Crypts", "hoehle"),
            ("Tomb of the Consort", "hoehle"), ("Utzaal", "offen"), ("Valley of the Titans", "offen"), ("Volcanic Warrens", "hoehle"),
        ];
        // 2.1.46: the Grelwood and the Red Vale are built anew each visit (Loyd's stream maps) – no sketch.
        want.sort();
        assert_eq!(checked, want);
        // Points only where the source names the place.
        for a in s.areas.iter().filter(|a| a.geprueft) {
            let en = a.namen["en"][0].as_str();
            assert!(a.wegpunkt.is_none(), "no waypoint place is written in the source: {en}");
            let boss_ok = matches!((en, a.boss.as_deref()), (_, None) | ("Ogham Manor" | "Temple of Kopec" | "The Molten Vault", Some("ende")) | ("Apex of Filth", Some("mitte")));
            assert!(boss_ok, "boss place from the source only: {en}");
        }
    }

    /// 2.1.39: our own sketches for act 1 – every area of the act on the way has one,
    /// each different, inside the box, with an entrance, numbers 1–9 only once, and
    /// side/exit points that name an area of the data.
    #[test]
    fn our_own_act_one_sketches() {
        let at_g = |d: &Drawing, art: &str| d.punkte.iter().find(|p| p.art == art).map(|p| (p.x, p.y)).unwrap();
        let s = Sketches::parse(BUILT_IN).unwrap();
        // 2.1.46: not the Grelwood and the Red Vale (built anew each visit, Loyd's stream maps).
        let ids = ["G1_1", "x1_clearfell", "x1_mud_burrow", "x1_grim_tangle", "x1_cemetery", "x1_tomb_consort",
            "x1_mausoleum", "x1_hunting_grounds", "x1_freythorn", "x1_ogham_farmlands", "x1_ogham_village", "x1_manor_ramparts", "x1_ogham_manor"];
        let mut seen: Vec<String> = Vec::new();
        for id in ids {
            let a = s.find(Some(id), &[]).unwrap();
            let d = a.skizze.as_ref().unwrap_or_else(|| panic!("{id}: a drawing"));
            assert!(!d.flaeche.is_empty() && !d.wege.is_empty(), "{id}");
            assert!(d.punkte.iter().any(|p| p.art == "eingang"), "{id}: an entrance");
            let mut nrs: Vec<u8> = d.punkte.iter().map(|p| p.nr).filter(|n| *n > 0).collect();
            let n0 = nrs.len();
            nrs.sort();
            nrs.dedup();
            assert_eq!(nrs.len(), n0, "{id}: each number once");
            for p in &d.punkte {
                if !p.gebiet.is_empty() {
                    assert!(s.find(None, &[p.gebiet.as_str()]).is_some(), "{id}: {} is an area", p.gebiet);
                }
                for l in ["de", "en", "fr"] {
                    if !p.text.is_empty() {
                        assert!(p.text.get(l).is_some_and(|t| !t.is_empty()), "{id}: label in {l}");
                    }
                }
            }
            let key = format!("{:?}{:?}", d.flaeche, d.wege);
            assert!(!seen.contains(&key), "{id}: like another one");
            seen.push(key);
        }
        // Loyd's own checkpoint maps (karten-screenshots): Clearfell – entrance left, waypoint and Mud
        // Burrow together at the bottom right of the middle, the exit on the right in the upper half.
        let c = s.find(Some("x1_clearfell"), &[]).unwrap().skizze.clone().unwrap();
        let at = |art: &str| c.punkte.iter().find(|p| p.art == art).map(|p| (p.x, p.y)).unwrap();
        assert!(at("eingang").0 < 40.0 && at("wegpunkt").1 > 100.0 && (100.0..180.0).contains(&at("wegpunkt").0));
        assert!(at("ausgang").0 > 220.0 && at("ausgang").1 < 75.0 && at("neben").1 > 100.0);
        assert!((at("neben").0 - at("wegpunkt").0).abs() < 25.0, "Mud Burrow beside the waypoint");
        // 2.1.46: the Grelwood is built anew each visit (Loyd's stream: waypoint top left, Red Vale right) – no fixed places.
        assert!(s.find(Some("x1_grelwood"), &[]).unwrap().skizze.is_none());
        let _ = at_g;
    }

    /// 2.1.39 (Loyd: "Glockenkrähe", "Draven", "Dorf Ogham" ran over the edge; "Clearfell" in a
    /// German sentence): every label lies whole in the box in DE/EN/FR; no English area name
    /// is left in a German or French guide text or label.
    #[test]
    fn labels_inside_and_names_in_the_players_language() {
        let s = Sketches::parse(BUILT_IN).unwrap();
        let english: Vec<(String, String, String)> = super::super::names::all_areas().into_iter().map(|(en, de, fr)| (en.to_string(), de.to_string(), fr.to_string())).collect();
        let word_in = |text: &str, w: &str| {
            text.match_indices(w).any(|(i, _)| {
                let before = text[..i].chars().next_back();
                let after = text[i + w.len()..].chars().next();
                !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
            })
        };
        let mut checked = 0;
        for a in &s.areas {
            for (lang, idx) in [("de", 1), ("fr", 2)] {
                let mut texts: Vec<String> = a.weg.get(lang).cloned().into_iter().collect();
                if let Some(d) = &a.skizze {
                    texts.extend(d.punkte.iter().filter_map(|p| p.text.get(lang).cloned()));
                }
                for t in &texts {
                    for (en, de, fr) in &english {
                        let own = if idx == 1 { de } else { fr };
                        // An English name that differs in this language must not stand there.
                        if own != en && !own.contains(en.as_str()) && en.len() > 4 {
                            assert!(!word_in(t, en), "{lang}: \"{en}\" in \"{t}\" ({:?})", a.namen);
                        }
                    }
                    checked += 1;
                }
            }
            let Some(d) = &a.skizze else { continue };
            for p in &d.punkte {
                for lang in ["de", "en", "fr"] {
                    let Some(t) = p.text.get(lang) else { continue };
                    let (pos, l, r, top, bottom) = label_box(p.x, p.y, p.nr > 0, t, &p.lage);
                    assert!(l >= 1.0 && r <= 279.0 && top >= 1.0 && bottom <= 149.0, "{lang} \"{t}\" ({pos}) at {},{} in {:?}: {l}–{r}", p.x, p.y, a.namen);
                }
            }
        }
        assert!(checked > 150);
        // The file itself too (loyd.gg shows it on its own pages): no English area word in DE/FR.
        let raw: Value = serde_json::from_str(BUILT_IN).unwrap();
        for g in raw["gebiete"].as_array().unwrap() {
            for l in ["de", "fr"] {
                let t = g["weg"][l].as_str().unwrap_or("");
                for w in ["Clearfell", "Grelwood", "Red Vale", "Grim Tangle", "Mud Burrow", "Farmlands", "Hunting Grounds", "Cemetery", "Riverbank", "Encampment", "Lightless"] {
                    assert!(!t.contains(w), "{l}: \"{w}\" in \"{t}\"");
                }
            }
        }
    }

    /// 2.1.38b (Loyd: the sketches look alike and do not match the real maps): no
    /// sketch, no numbers, no "no sketch" note – only the lines; the optional bosses
    /// as one line of short names ("Optional – kannst du auslassen: Dornengeist, Areagne").
    #[test]
    fn sketches_are_off_and_optional_steps_read_as_names() {
        let s = Sketches::parse(BUILT_IN).unwrap();
        assert!(!s.show && !SHOW_SKETCHES);
        let side = |n: &str| Side { name: n.to_string(), needed: true, reward: None };
        // An area without our own drawing (Keth): the old shape sketches stay off.
        let grelwood = s.find(Some("x2_keth"), &[]).unwrap();
        for (lang, steps, want) in [
            ("de", ["Den Dornengeist besiegen", "Areagne, Vergessene Hexe, besiegen"], "Dornengeist, Areagne"),
            ("en", ["Defeat The Brambleghast", "Defeat Areagne, Forgotten Witch"], "Brambleghast, Areagne"),
            ("fr", ["Vaincre Le Spectre des ronces", "Vaincre Areagne, la Sorcière oubliée"], "Spectre des ronces, Areagne"),
        ] {
            let f = Facts { steps: steps.iter().map(|t| (t.to_string(), true, true, None)).collect(), rewards: vec![], town: false };
            let v = s.json(Some(grelwood), lang, Some(&f), &side);
            assert_eq!(v["checked"], false);
            assert!(v.get("shape").is_none() && v["points"].as_array().unwrap().is_empty());
            let lines = v["lines"].as_array().unwrap();
            assert!(lines.iter().all(|l| l["nr"].is_null()), "no numbers without a sketch");
            let skip: Vec<&Value> = lines.iter().filter(|l| l["kind"] == "skip").collect();
            assert_eq!(skip.len(), 1, "{lang}: one line");
            assert_eq!(skip[0]["text"], want, "{lang}");
        }
        assert_eq!(short_name("Quest Tradition’s Toll erledigen", "de", false), "Quest Tradition’s Toll erledigen", "not a boss: as written");
        assert_eq!(short_name("Ervig, the Rotten Druid besiegen", "de", true), "Ervig");
    }

    /// loyd.gg's own lines and drawing replace ours; a drawing is only paths and points.
    #[test]
    fn loydgg_can_send_its_own_lines_and_drawing() {
        let s = Sketches::parse(r#"{"format":"loyd-poe2-karten","gebiete":[{"id":"G1_1","weg":{"de":"x"},"guide":{"ziel":[{"nr":1,"de":"Zum Müller","en":"To the miller"}],"skip":[{"de":"Kisten"}]},
          "skizze":{"wege":["M10 140 L140 20","<script>"],"punkte":[{"nr":1,"x":140,"y":20,"art":"boss"},{"nr":2,"x":900,"y":20,"art":"boss"},{"nr":3,"x":5,"y":5,"art":"bild"}],"von":"loyd.gg"}}]}"#).unwrap();
        let mut s = s;
        s.show = true;
        let a = &s.areas[0];
        let d = a.skizze.as_ref().unwrap();
        assert_eq!(d.wege, ["M10 140 L140 20"], "markup is dropped");
        assert_eq!(d.punkte.len(), 1, "points outside the box or of unknown kind are dropped");
        let v = s.json(Some(a), "en", None, &|n| Side { name: n.into(), needed: false, reward: None });
        assert_eq!(v["checked"], true);
        assert_eq!(v["lines"][0]["text"], "To the miller");
        assert_eq!(v["lines"][0]["nr"], 1);
        assert_eq!(v["lines"][1]["text"], "Kisten", "German when there is no English");
        assert_eq!(v["drawn"]["paths"][0], "M10 140 L140 20");
    }

    #[test]
    fn only_our_format_and_known_shapes() {
        assert!(Sketches::parse(r#"{"format":"loyd-endgame","gebiete":[]}"#).is_none());
        assert!(Sketches::parse("<html>").is_none());
        let s = Sketches::parse(r#"{"format":"loyd-poe2-karten","gebiete":[{"id":"G5_1","form":"spirale","geprueft":true,"weg":{"de":"x"}},{"id":"G5_2","form":"ring","boss":"irgendwo","geprueft":true,"weg":{"de":"y"}},{"id":"G5_3","form":"ring","boss":"ende","geprueft":true,"neben":["a","b","c","d","e"],"weg":{"de":"z"}}]}"#).unwrap();
        assert!(!s.areas[0].geprueft && s.areas[0].form.is_none(), "an unknown shape is no sketch");
        assert!(!s.areas[1].geprueft, "an unknown place is no sketch");
        assert!(s.areas[2].geprueft && s.areas[2].neben.len() == 4);
    }
}

#[cfg(test)]
mod ours46 {
    use super::*;

    /// 2.1.46 (Loyd's stream maps: the Grelwood and the Red Vale built otherwise than our sketch, the Sekhemas
    /// without a guide): areas built anew each visit claim no directions; our corrections and the Sekhemas guide
    /// stay over a copy from loyd.gg.
    #[test]
    fn our_corrections_stay_over_loyd_ggs_copy() {
        let ours = Sketches::parse(BUILT_IN).unwrap();
        let mut theirs = ours.clone();
        theirs.areas.retain(|a| a.id.is_some());
        for a in theirs.areas.iter_mut() {
            a.eigen = false;
            if a.id.as_deref() == Some("x1_grelwood") {
                a.weg.insert("de".into(), "Wegpunkt unten, das Rote Tal oben links".into());
            }
        }
        theirs.keep_ours(&ours);
        let g = theirs.find(Some("x1_grelwood"), &[]).unwrap();
        assert!(g.weg["de"].contains("Aufbau wechselt") && g.skizze.is_none() && !g.geprueft, "no fixed directions");
        let s = theirs.find(None, &["Prüfung der Sekhemas"]).expect("the Sekhemas guide");
        let guide = s.guide.as_ref().unwrap();
        assert!(guide.weg.iter().any(|l| l.de.as_deref().is_some_and(|t| t.contains("Ehre"))) && guide.skip.iter().any(|l| l.de.as_deref().is_some_and(|t| t.contains("Schlüssel"))));
        let t = theirs.find(Some("x2_traitors_passage"), &[]).unwrap();
        assert!(t.weg["de"].contains("Runensiegel"));
        assert!(theirs.find(Some("x1_mausoleum"), &[]).unwrap().skizze.is_some(), "the Mausoleum matched the stream – its drawing stays");
    }
}
