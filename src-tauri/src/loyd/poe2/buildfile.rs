//! 2.1.39: a build as a `.build` file for PoE2's own Build Planner (GGG's developer docs,
//! "Build File Format", "Version: 1 (Experimental)", pathofexile.com/developer/docs/game).
//! "Im Spiel anzeigen" at the build writes `loydgg-<build>.build` into
//! Dokumente\My Games\Path of Exile 2\BuildPlanner – only on the player's click, only our own
//! file names, never over a file that is not ours; the folder is made only when it is
//! missing (the game's own folder must be there). The same file can be downloaded
//! (`/poe2/buildfile.build?slug=…`, for loyd.gg later).
//!
//! Content from our data only: the passive points of `builds.json`/`passivbaum.json` (the
//! whole way), the gems by level (`neu`), the Ascendancy. The game's ids (passive
//! `stringId`, Ascendancy `internalId`, gem `gameId`) are in `src/data/poe2/build-ids.json`,
//! made from the game data (`src/loyd/buildplaner/LIESMICH.md`) – for 1.0 that file anew.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde_json::{Value, json};

use super::builds::Build;

pub const IDS: &str = include_str!("../../../../src/data/poe2/build-ids.json");
/// The format version of GGG's docs this file follows (checked again at 1.0, UEBERGABE.md).
pub const FORMAT: &str = "1 (Experimental)";
/// Who wrote the file: a file of that name without it is not ours (never overwritten).
pub const AUTHOR: &str = "loyd.gg";

fn ids() -> &'static Value {
    static I: OnceLock<Value> = OnceLock::new();
    I.get_or_init(|| serde_json::from_str(IDS).unwrap_or_default())
}

/// 2.3.3 (#51, #52): the gem ids the game's Build Planner takes, and Path of Building's keys for them.
pub const GEM_IDS: &str = include_str!("../../../../src/data/poe2/gemmen-kennungen.json");

/// 2.3.3 (#51, #52: the planner showed „???“): ONE id the game does not know and it refuses the whole file. loyd.gg's
/// `spielId` is Path of Building's key (`…/SkillGemColdExposureSupport`), not the game's id
/// (`…/SupportGemColdExposure`): translated here. None: surely not an id of the game – the gem stays out, the file works.
pub fn real_gem_id(raw: &str) -> Option<String> {
    static G: OnceLock<(std::collections::HashSet<String>, std::collections::HashMap<String, String>)> = OnceLock::new();
    let (real, from) = G.get_or_init(|| {
        let v: Value = serde_json::from_str(GEM_IDS).unwrap_or_default();
        let real = v["echt"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
        let from = v["aus"].as_object().into_iter().flatten().filter_map(|(k, x)| Some((k.clone(), x.as_str()?.to_string()))).collect();
        (real, from)
    });
    if real.contains(raw) {
        return Some(raw.to_string());
    }
    if let Some(id) = from.get(raw) {
        return Some(id.clone());
    }
    // The right name in the other of the game's two folders ("…/Gem/…", "…/Gems/…").
    let other = if raw.contains("/Gems/") { raw.replacen("/Gems/", "/Gem/", 1) } else { raw.replacen("/Gem/", "/Gems/", 1) };
    if real.contains(&other) {
        return Some(other);
    }
    if let Some(id) = from.get(&other) {
        return Some(id.clone());
    }
    // Newer than this list: kept, unless it has the form only Path of Building uses (no support of the game is „SkillGem…Support“).
    let last = raw.rsplit('/').next().unwrap_or("");
    let stem = ["Two", "Three", "Four", "Five"].iter().find_map(|n| last.strip_suffix(n)).unwrap_or(last);
    (!(last.starts_with("SkillGem") && stem.ends_with("Support"))).then(|| raw.to_string())
}

/// 2.1.39: the game data has this skill or support (a game id in `build-ids.json`).
pub fn known_gem(en: &str) -> bool {
    let id = ids();
    // 2.1.40: also by a name 1.0 gave it (gems10.rs).
    super::gems10::candidates(en).iter().any(|en| id["gemmen"][en].is_string() || id["unterstuetzungen"][en].is_string())
        || [false, true].iter().any(|s| super::builds::live_gem(en, *s).is_some_and(|g| g.id.is_some()))
}

/// Text for the game's markup (`<b>{…}`): no braces or angle brackets of our own.
fn plain(s: &str) -> String {
    s.chars().filter(|c| !matches!(c, '{' | '}' | '<' | '>')).collect::<String>().trim().to_string()
}

/// The file's name: `loydgg-<slug>.build` (letters, digits and "-" only).
pub fn file_name(slug: &str) -> String {
    let s: String = slug.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    format!("loydgg-{}.build", s.trim_matches('-'))
}

/// 2.1.39 (TEST-37/38: "LOYD.GG SKELETT-H…" still cut in the game's Gemmenschneiden tab, the game
/// writes it in wide capitals): a name of at most `NAME_MAX` characters, one per build – our own
/// (builds-extra.json `kurzname`, "loyd Skelett"), else "loyd " and the skill, the Ascendancy,
/// the skill's or the Ascendancy's first word, else cut.
pub const NAME_MAX: usize = 14;
pub const NAME_PREFIX: &str = "loyd ";

pub(crate) fn class_name(cls: &str, lang: &str) -> &'static str {
    let n: [&str; 3] = match cls {
        "warrior" => ["Krieger", "Warrior", "Guerrier"],
        "ranger" => ["Waldläuferin", "Ranger", "Rôdeuse"],
        "huntress" => ["Jägerin", "Huntress", "Chasseresse"],
        "mercenary" => ["Söldner", "Mercenary", "Mercenaire"],
        "monk" => ["Mönch", "Monk", "Moine"],
        "witch" => ["Hexe", "Witch", "Sorcière"],
        "sorceress" => ["Zauberin", "Sorceress", "Ensorceleuse"],
        "druid" => ["Druide", "Druid", "Druide"],
        "duelist" => ["Duellant", "Duelist", "Duelliste"],
        "shadow" => ["Schatten", "Shadow", "Ombre"],
        _ => ["", "", ""],
    };
    match lang { "en" => n[1], "fr" => n[2], _ => n[0] }
}

pub fn short_name(b: &Build, lang: &str) -> String {
    // 2.4.0: an own build says „Mein Titan“ or the player's name (ownstore.rs).
    if let Some(own) = b.short.0.get(lang).map(|s| plain(s)).filter(|s| super::ownbuild::is_own(&b.slug) && !s.is_empty() && s.chars().count() <= NAME_MAX) {
        return own;
    }
    if let Some(own) = b.short.0.get(lang).map(|s| plain(s)).filter(|s| s.starts_with(NAME_PREFIX) && s.chars().count() <= NAME_MAX) {
        return own;
    }
    let title = plain(b.title.get(lang).unwrap_or(b.slug.as_str()));
    let (skill, asc) = title.split_once(" · ").map_or((title.clone(), String::new()), |(s, a)| (s.trim().to_string(), a.trim().to_string()));
    let first = |s: &str| s.split([' ', '-']).next().unwrap_or("").to_string();
    let tries = [skill.clone(), asc.clone(), first(&skill), first(&asc), class_name(&b.cls, lang).to_string()];
    let fits = |s: &String| !s.is_empty() && format!("{NAME_PREFIX}{s}").chars().count() <= NAME_MAX;
    match tries.iter().find(|s| fits(s)) {
        Some(s) => format!("{NAME_PREFIX}{s}"),
        None => format!("{NAME_PREFIX}{skill}").chars().take(NAME_MAX).collect::<String>().trim_end().to_string(),
    }
}

/// 2.1.41: a build's short 1.0 note ("vorlaeufig", "veraendert", "vorschau"; builds.rs `v10`).
/// 2.1.47: the 1.0 note of a build – loyd.gg's own words when it changed the build itself (in the
/// player's language; German only: a short line in theirs), else ours by its status.
pub fn v10_shown(b: &Build, lang: &str) -> Option<String> {
    if let Some(t) = b.v10_text.get(lang).filter(|t| !t.trim().is_empty()) {
        return Some(t.to_string());
    }
    if b.v10_text.get("de").is_some_and(|t| !t.trim().is_empty()) {
        return Some(match lang { "en" => "Changed in 1.0 – loyd.gg has updated this build.", "fr" => "Modifié en 1.0 – loyd.gg a mis ce build à jour.", _ => "In 1.0 geändert – loyd.gg hat den Build angepasst." }.to_string());
    }
    v10_note(&b.v10, lang).map(str::to_string)
}

pub fn v10_note(kind: &str, lang: &str) -> Option<&'static str> {
    Some(match (kind, lang) {
        ("veraendert", "en") => "Changed a lot in 1.0 – the build will be adjusted after the launch.",
        ("veraendert", "fr") => "Très modifié en 1.0 – le build sera ajusté après le lancement.",
        ("veraendert", _) => "In 1.0 deutlich verändert – der Build wird nach dem Start angepasst.",
        ("vorlaeufig", "en") => "1.0: provisional – some points replaced.",
        ("vorlaeufig", "fr") => "1.0 : provisoire – quelques points remplacés.",
        ("vorlaeufig", _) => "1.0: vorläufig – einzelne Punkte ersetzt.",
        ("vorschau", "en") => "Launch preview – adjusted after the launch.",
        ("vorschau", "fr") => "Aperçu de lancement – ajusté après le lancement.",
        ("vorschau", _) => "Launch-Vorschau – wird nach dem Start angepasst.",
        _ => return None,
    })
}

/// 2.1.41: the same as a tag in the build picker.
pub fn v10_tag(kind: &str, lang: &str) -> Option<&'static str> {
    Some(match (kind, lang) {
        ("veraendert", "en") => "1.0: changed",
        ("veraendert", "fr") => "1.0 : modifié",
        ("veraendert", _) => "1.0: verändert",
        ("vorlaeufig", "en") => "1.0: provisional",
        ("vorlaeufig", "fr") => "1.0 : provisoire",
        ("vorlaeufig", _) => "1.0: vorläufig",
        ("vorschau", "en") => "Launch preview",
        ("vorschau", "fr") => "Aperçu",
        ("vorschau", _) => "Launch-Vorschau",
        _ => return None,
    })
}

/// The `Build` object (GGG's docs): name (required), author, link, description,
/// ascendancy, passives (in the order to take them), skills with their supports, each
/// from the character level our build adds it.
pub fn build_json(b: &Build, lang: &str) -> Value {
    let id = ids();
    let mut out = json!({ "name": short_name(b, lang), "author": AUTHOR });
    if let Some(u) = b.url.as_ref().filter(|u| u.starts_with("https://loyd.gg/") || u.starts_with('/')) {
        out["link"] = json!(if u.starts_with('/') { format!("https://loyd.gg{u}") } else { u.clone() });
    }
    let asc_en = b.asc.get("en").unwrap_or("");
    let mut desc = [b.asc.get(lang).unwrap_or(""), b.for_whom.get(lang).unwrap_or("")].iter().filter(|s| !s.is_empty()).map(|s| plain(s)).collect::<Vec<_>>().join(" · ");
    // 2.1.40 (PoE2 1.0, tree reworked): the same note as at the build's way, in the game's planner too.
    if crate::loyd::remote::build_note(crate::clock::now_ms()) {
        let note = match lang {
            "en" => "Path of Exile 2 1.0: the passive tree was reworked – this way is being updated and may differ until then.",
            "fr" => "Path of Exile 2 1.0 : l’arbre passif a été remanié – ce chemin est en cours de mise à jour et peut différer d’ici là.",
            _ => "Path of Exile 2 1.0: Der Passivbaum wurde überarbeitet – dieser Weg wird gerade aktualisiert und kann bis dahin abweichen.",
        };
        desc = if desc.is_empty() { note.to_string() } else { format!("{note} · {desc}") };
    } else if let Some(note) = v10_shown(b, lang) {
        // 2.1.41: the build's own 1.0 note (builds.rs `v10`), in the game's planner too.
        desc = if desc.is_empty() { note.to_string() } else { format!("{note} · {desc}") };
    }
    // 2.1.46 (Loyd live: the planner marks only the passive tree): GGG's format has no place for the
    // Ascendancy's points (only the Ascendancy itself) – their order goes into the description.
    let order: Vec<String> = b.asc_steps.iter().map(|a| format!("{}. {}", a.trial, a.node.get(lang).or(a.node.get("en")).unwrap_or("?"))).collect();
    if !order.is_empty() {
        let label = match lang { "en" => "Ascendancy (pick it yourself)", "fr" => "Ascendance (à choisir toi-même)", _ => "Aszendenz (wählst du selbst)" };
        let line = format!("{label}: {}", order.join(" → "));
        desc = if desc.is_empty() { line } else { format!("{desc} · {line}") };
    }
    if !desc.is_empty() {
        out["description"] = json!(desc);
    }
    // 2.1.51: „Master-at-Arms“ and „Master at Arms“ are one (baum::same_asc).
    let asc_id = id["aszendenz"].as_object().and_then(|m| m.iter().find(|(k, _)| super::baum::same_asc(k, asc_en))).and_then(|(_, v)| v.as_str());
    if let Some(a) = asc_id {
        out["ascendancy"] = json!(a);
    }
    // Passives: every point of the way, in order; a named one says which point it is and why.
    let mut seen = std::collections::HashSet::new();
    let passives: Vec<Value> = b
        .nodes
        .iter()
        .filter_map(|n| {
            let sid = id["passive"][&n.id].as_str()?;
            if !seen.insert(sid.to_string()) {
                return None;
            }
            let why = n.why.get(lang).map(plain).unwrap_or_default();
            // 2.4.0: GGG's `weapon_set` (0: all, 1, 2).
            let point = |text: Option<String>| {
                let mut v = json!({ "id": sid });
                if let Some(t) = text {
                    v["additional_text"] = json!(t);
                }
                if (1..=2).contains(&n.set) {
                    v["weapon_set"] = json!(n.set);
                }
                if v.as_object().is_some_and(|o| o.len() == 1) { json!(sid) } else { v }
            };
            // 2.1.47: GGG's format has no field for the attribute chosen – its own example says it in the
            // hover text ("Strength +5 is recommended"); so do we, with the reason.
            if let Some(a) = n.attr.as_deref().filter(|a| !a.is_empty()) {
                let (de, en, fr) = match a { "str" => ("Stärke", "Strength", "Force"), "dex" => ("Geschick", "Dexterity", "Dextérité"), _ => ("Intelligenz", "Intelligence", "Intelligence") };
                let head = match lang { "en" => format!("{en} +5 is recommended"), "fr" => format!("+5 {fr} recommandé"), _ => format!("+5 {de} empfohlen") };
                return Some(point(Some(format!("<b>{{{}}}\n{}", plain(&head), why))));
            }
            Some(if n.small || why.is_empty() {
                point(None)
            } else {
                point(Some(format!("<b>{{{}}}\n{}", plain(&format!("{} {}", n.point, n.name.get(lang).unwrap_or(""))), why)))
            })
        })
        .collect();
    // 2.2.0 (Loyd: no way in the game's Ascendancy circle): the Ascendancy points too – GGG's own example
    // lists them in `passives` ("AscendancyWarrior1Small3", "AscendancyWarrior1Notable4").
    let mut passives = passives;
    if let Some(a) = asc_id {
        passives.extend(asc_passives(a, &b.asc_steps).into_iter().map(Value::from));
    }
    if !passives.is_empty() {
        out["passives"] = json!(passives);
    }
    // 2.2.0 (a player on 2.1.53: "dauerhaft Fehler" in the game's planner – a support twice): the
    // skills as loyd.gg's own files make them (loyd.gg scripts/poe2-builddateien.mjs, `skills_of`).
    let skills = skills_of(b);
    if !skills.is_empty() {
        out["skills"] = json!(skills);
    }
    out
}

/// 2.2.0: the Ascendancy trees of GGG's export (`make-aszendenz.mjs`): start, points with their ids and links.
pub const ASC_TREE: &str = include_str!("../../../../src/data/poe2/aszendenz-baum.json");

fn asc_tree() -> &'static Value {
    static T: OnceLock<Value> = OnceLock::new();
    T.get_or_init(|| serde_json::from_str(ASC_TREE).unwrap_or_default())
}

/// 2.2.0: a passive point's game id by its number (builds.json → GGG's id, build-ids.json).
pub fn passive_game_id(number: &str) -> Option<String> {
    ids()["passive"][number].as_str().map(str::to_string)
}

/// 2.4.0: a point's number by the game's id – a passive point's or an Ascendancy point's (the way back, for a
/// `.build` file the player pastes).
pub fn point_of(game_id: &str) -> Option<u32> {
    static M: OnceLock<std::collections::HashMap<String, u32>> = OnceLock::new();
    let m = M.get_or_init(|| {
        let main = ids()["passive"].as_object().into_iter().flatten().filter_map(|(n, id)| Some((id.as_str()?.to_string(), n.parse().ok()?)));
        let asc = asc_tree()["baum"].as_object().into_iter().flatten().flat_map(|(_, a)| a["knoten"].as_object().into_iter().flatten()).filter_map(|(n, k)| Some((k["id"].as_str()?.to_string(), n.parse().ok()?)));
        asc.chain(main).collect()
    });
    m.get(game_id).copied()
}

/// 2.4.0: an Ascendancy's English name by the game's internal one ("Witch1" → "Infernalist").
pub fn asc_en_of(internal: &str) -> Option<&'static str> {
    ids()["aszendenz"].as_object()?.iter().find(|(_, v)| v.as_str() == Some(internal)).map(|(k, _)| k.as_str())
}

/// 2.4.0: a point of an Ascendancy circle.
pub struct CirclePoint {
    pub name: String,
    pub links: Vec<u32>,
    /// Not one of the small ones between (a notable, or a choice).
    pub notable: bool,
}

/// 2.4.0: an Ascendancy circle's start and its points by number; empty when the game has none.
pub fn asc_circle(asc_en: &str) -> (u32, std::collections::BTreeMap<u32, CirclePoint>) {
    let t = &asc_tree()["baum"][asc_internal_en(asc_en).unwrap_or("")];
    let num = |v: &Value| v.as_str().and_then(|s| s.parse().ok()).unwrap_or(0u32);
    let point = |k: &Value| Some(CirclePoint { name: k["name"].as_str()?.to_string(), links: k["links"].as_array().into_iter().flatten().map(num).collect(), notable: !k["id"].as_str()?.contains("Small") });
    (num(&t["start"]), t["knoten"].as_object().into_iter().flatten().filter_map(|(n, k)| Some((n.parse().ok()?, point(k)?))).collect())
}

/// 2.4.0: the start of an Ascendancy circle (it costs no point).
pub fn is_asc_start(number: u32) -> bool {
    let n = number.to_string();
    asc_tree()["baum"].as_object().into_iter().flatten().any(|(_, a)| a["start"].as_str() == Some(&n))
}

/// 2.2.0: the build's Ascendancy as the game names it internally ("Witch1").
pub fn asc_internal(b: &Build) -> Option<&'static str> {
    let asc_en = b.asc.get("en").unwrap_or("");
    ids()["aszendenz"].as_object().and_then(|m| m.iter().find(|(k, _)| super::baum::same_asc(k, asc_en))).and_then(|(_, v)| v.as_str())
}

/// 2.2.0l: the game's internal key of an Ascendancy by its English name ("Infernalist" → "Witch1").
pub fn asc_internal_en(asc_en: &str) -> Option<&'static str> {
    ids()["aszendenz"].as_object().and_then(|m| m.iter().find(|(k, _)| super::baum::same_asc(k, asc_en))).and_then(|(_, v)| v.as_str())
}

/// 2.2.0m: an Ascendancy point's name in `lang` by its game id: the build's own label for its notables, else the
/// game's own text (aszendenz-namen.json, from loyd.gg's game texts), else the English name of the tree.
const ASC_NAMES: &str = include_str!("../../../../src/data/poe2/aszendenz-namen.json");
pub fn asc_node_name(b: &super::builds::Build, id: &str, lang: &str) -> String {
    if let Some(a) = b.asc_steps.iter().find(|a| a.id.and_then(|n| asc_game_id(b, n)).as_deref() == Some(id)) {
        if let Some(n) = a.node.get(lang).or_else(|| a.node.get("en")) {
            return n.split(" (").next().unwrap_or(n).to_string();
        }
    }
    static N: OnceLock<Value> = OnceLock::new();
    let names = N.get_or_init(|| serde_json::from_str(ASC_NAMES).unwrap_or_default());
    if lang != "en" {
        if let Some(n) = names["namen"][id][lang].as_str() {
            return n.to_string();
        }
    }
    asc_internal(b)
        .and_then(|k| asc_tree()["baum"][k]["knoten"].as_object().and_then(|m| m.values().find(|v| v["id"] == id)).and_then(|v| v["name"].as_str()))
        .unwrap_or(id)
        .to_string()
}

/// 2.2.0: an Ascendancy point's game id by its number ("13174" → "AscendancyWitch1Notable7").
pub fn asc_game_id(b: &Build, number: u32) -> Option<String> {
    asc_tree()["baum"][asc_internal(b)?]["knoten"][number.to_string()]["id"].as_str().map(str::to_string)
}

/// Umbau 2 (Loyd, 19.12.: „das Spiel lässt im Aszendenz-Kreis keinen Weg leuchten, nur im großen Baum“): a small sketch of
/// the build's Ascendancy circle by GGG's own coordinates (aszendenz-baum.json `xy`) – the points taken bright, the next
/// one orange, the shortest way to it from what is taken (or the start) marked, the build's later points outlined.
/// `on`: GGG ids taken; `next`: the next point's id. Box `SKETCH` px on its longer side.
/// Umbau 3 (Loyd: „zu klein und zu abstrakt“): larger, turned as the game shows the circle – the start at the top –, every
/// point with its name in `lang` (shown when the mouse is on it), the build's later points with their number in its way.
pub const SKETCH: f64 = 240.0;

pub fn asc_sketch(b: &Build, on: &std::collections::BTreeSet<String>, next: &str, lang: &str) -> Option<Value> {
    use std::collections::{BTreeMap, BTreeSet, VecDeque};
    let tree = &asc_tree()["baum"][asc_internal(b)?];
    let (nodes, start) = (tree["knoten"].as_object()?, tree["start"].as_str()?);
    let id_of = |k: &str| nodes.get(k).and_then(|n| n["id"].as_str()).unwrap_or("");
    let raw = |k: &str| -> Option<(f64, f64)> {
        let a = nodes.get(k)?["xy"].as_array()?;
        Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?))
    };
    // Turned around the circle's middle (the mean of its points) so that the start is at the top – GGG's coordinates place
    // each circle around its class in the big tree, so their start points every way. Checked for all 36: the start is the
    // highest point or within the top tenth.
    let all: Vec<(f64, f64)> = nodes.keys().filter_map(|k| raw(k)).collect();
    let n = all.len().max(1) as f64;
    let (cx, cy) = (all.iter().map(|p| p.0).sum::<f64>() / n, all.iter().map(|p| p.1).sum::<f64>() / n);
    let turn = raw(start).map(|(sx, sy)| -std::f64::consts::FRAC_PI_2 - (sy - cy).atan2(sx - cx)).unwrap_or(0.0);
    let xy = |k: &str| -> Option<(f64, f64)> {
        let (x, y) = raw(k)?;
        let (dx, dy) = (x - cx, y - cy);
        Some((dx * turn.cos() - dy * turn.sin(), dx * turn.sin() + dy * turn.cos()))
    };
    let links = |k: &str| -> Vec<String> { nodes.get(k).and_then(|n| n["links"].as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default() };
    let target = nodes.iter().find(|(_, n)| n["id"].as_str() == Some(next)).map(|(k, _)| k.clone())?;
    let taken = |k: &str| k == start || on.contains(id_of(k));
    // The shortest way from the start or a point taken (one search from all of them).
    let mut prev: BTreeMap<String, String> = BTreeMap::new();
    let mut seen: BTreeSet<String> = nodes.keys().filter(|k| taken(k)).cloned().collect();
    let mut queue: VecDeque<String> = seen.iter().cloned().collect();
    while let Some(k) = queue.pop_front() {
        if k == target {
            break;
        }
        for l in links(&k) {
            if nodes.contains_key(&l) && seen.insert(l.clone()) {
                prev.insert(l.clone(), k.clone());
                queue.push_back(l);
            }
        }
    }
    let mut way: BTreeSet<(String, String)> = BTreeSet::new();
    let mut at = target.clone();
    while let Some(p) = prev.get(&at) {
        way.insert((p.clone().min(at.clone()), p.clone().max(at.clone())));
        at = p.clone();
    }
    let on_way: BTreeSet<&String> = way.iter().flat_map(|(a, c)| [a, c]).collect();
    let plan_way = asc_way(b);
    let plan: BTreeSet<String> = plan_way.iter().cloned().collect();
    let pts: Vec<(f64, f64)> = nodes.keys().filter_map(|k| xy(k)).collect();
    if pts.len() < 2 {
        return None;
    }
    let (x0, x1) = pts.iter().fold((f64::MAX, f64::MIN), |(a, c), p| (a.min(p.0), c.max(p.0)));
    let (y0, y1) = pts.iter().fold((f64::MAX, f64::MIN), |(a, c), p| (a.min(p.1), c.max(p.1)));
    let pad = 9.0;
    let k = (SKETCH - 2.0 * pad) / (x1 - x0).max(y1 - y0).max(1.0);
    let pos = |n: &str| xy(n).map(|(x, y)| (((x - x0) * k + pad).round(), ((y - y0) * k + pad).round()));
    let mut lines = Vec::new();
    for (a, n) in nodes {
        for l in links(a).into_iter().filter(|l| a < l) {
            let (Some(p), Some(q)) = (pos(a), pos(&l)) else { continue };
            let kind = if way.contains(&(a.clone(), l.clone())) { "way" } else if taken(a) && taken(&l) { "on" } else { "off" };
            lines.push(json!([p.0, p.1, q.0, q.1, kind]));
        }
        let _ = n;
    }
    let dots: Vec<Value> = nodes
        .iter()
        .filter_map(|(a, n)| {
            let (x, y) = pos(a)?;
            let id = n["id"].as_str().unwrap_or("");
            let kind = if *a == target { "next" } else if taken(a) { "on" } else if on_way.contains(a) { "way" } else if plan.contains(id) { "plan" } else { "off" };
            // The build's later points: their number in the build's way (1 = the first point after the start).
            let nr = if kind == "plan" { plan_way.iter().position(|p| p == id).map(|i| i + 1) } else { None };
            let name = if a == start { String::new() } else { asc_node_name(b, id, lang) };
            Some(json!({ "x": x, "y": y, "k": kind, "big": id.contains("Notable") || a == start, "start": a == start, "n": name, "nr": nr }))
        })
        .collect();
    Some(json!({ "w": ((x1 - x0) * k + 2.0 * pad).round(), "h": ((y1 - y0) * k + 2.0 * pad).round(), "links": lines, "dots": dots }))
}

/// 2.2.0: the build's way through its Ascendancy (as in the file).
pub fn asc_way(b: &Build) -> Vec<String> {
    asc_internal(b).map(|a| asc_passives(a, &b.asc_steps)).unwrap_or_default()
}

/// 2.2.0: the Ascendancy points of a build for the file, in the order of the trials: for each point
/// the way to it from what is taken already (the start first), small points included. GGG's ids.
pub const ASC_POINTS: usize = 8;
/// 2.3.1: Ascendancy passives that come with the Ascendancy and cost no point (loyd.gg, build check of 25.12.2026):
/// „Blutige Magie“ (Blood Mage) and „Meisterwerk des Schmieds“ (Smith of Kitava). GGG's ids.
pub const ASC_FREE: [&str; 2] = ["AscendancyWitch2Notable3", "AscendancyWarrior3Notable6_0"];

pub fn asc_passives(asc: &str, steps: &[super::builds::AscStep]) -> Vec<String> {
    let nodes = &asc_tree()["baum"][asc]["knoten"];
    asc_numbers(asc, steps).iter().filter_map(|k| nodes[k]["id"].as_str().map(str::to_string)).collect()
}

/// The same points by their number in the tree.
pub fn asc_numbers(asc: &str, steps: &[super::builds::AscStep]) -> Vec<String> {
    let tree = &asc_tree()["baum"][asc];
    let (Some(start), Some(nodes)) = (tree["start"].as_str(), tree["knoten"].as_object()) else { return Vec::new() };
    let mut steps: Vec<&super::builds::AscStep> = steps.iter().collect();
    steps.sort_by_key(|s| s.trial);
    let mut taken: Vec<String> = vec![start.to_string()];
    for s in steps {
        // By the number, else by the English name (without a "(1.0: …)" mark).
        let target = s.id.map(|i| i.to_string()).filter(|k| nodes.contains_key(k)).or_else(|| {
            let en = s.node.get("en").unwrap_or("");
            let en = en.split(" (1.0").next().unwrap_or(en).trim();
            nodes.iter().find(|(_, n)| n["name"].as_str() == Some(en)).map(|(k, _)| k.clone())
        });
        let Some(target) = target else { continue };
        if taken.contains(&target) {
            continue;
        }
        // The shortest way from any taken point (breadth first).
        let mut prev: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        let mut queue: std::collections::VecDeque<String> = taken.iter().cloned().collect();
        let mut seen: std::collections::HashSet<String> = taken.iter().cloned().collect();
        while let Some(k) = queue.pop_front() {
            if k == target {
                break;
            }
            for l in nodes[&k]["links"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                if seen.insert(l.to_string()) {
                    prev.insert(l.to_string(), k.clone());
                    queue.push_back(l.to_string());
                }
            }
        }
        if !seen.contains(&target) {
            continue;
        }
        let mut way = vec![target.clone()];
        while let Some(p) = prev.get(way.last().unwrap()).filter(|p| !taken.contains(p)) {
            way.push(p.clone());
        }
        // The game gives 8 Ascendancy points (4 trials × 2): a point beyond them stays out.
        let cost = |l: &[String]| l.iter().skip_while(|k| k.as_str() == start).filter(|k| !nodes[k.as_str()]["id"].as_str().is_some_and(|i| ASC_FREE.contains(&i))).count();
        if cost(&taken) + cost(&way) > ASC_POINTS {
            continue;
        }
        way.reverse();
        taken.extend(way);
    }
    taken.split_off(1)
}

/// Meta gems stay out of the file: GGG's docs, "Meta gems are currently not supported." The same
/// list as loyd.gg's scripts/poe2-builddateien.mjs (`META`).
pub const META: [&str; 6] = ["Projected Mirage", "Blasphemy", "Pounce", "Mortar Cannon", "Hand of Chayula", "Ferocious Roar"];

/// A gem's game id (`build-ids.json`; also by a name 1.0 gave it, or loyd.gg's id for a newer gem).
fn gem_game_id(t: &super::route::Text, support: bool) -> Option<String> {
    let id = ids();
    let table = if support { &id["unterstuetzungen"] } else { &id["gemmen"] };
    let en = t.get("en")?;
    super::gems10::candidates(en)
        .iter()
        .find_map(|en| table[en].as_str().or_else(|| id["gemmen"][en].as_str()).or_else(|| id["unterstuetzungen"][en].as_str()).map(str::to_string))
        .or_else(|| super::builds::live_gem(en, support).or_else(|| super::builds::live_gem(en, !support)).and_then(|g| g.id))
        .and_then(|raw| real_gem_id(&raw))
}

/// One gem section of the build ("ab Stufe X": what is socketed from there): skills `S|id` and
/// supports `U|skill|support`, in order. Every support only once per section – the first skill
/// keeps it (the game takes each support gem once).
fn section_items(groups: &[super::builds::GemGroup]) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    let mut used = std::collections::HashSet::new();
    for g in groups {
        if g.gem.get("en").is_some_and(|en| META.contains(&en)) {
            continue;
        }
        let Some(skill) = gem_game_id(&g.gem, false) else { continue };
        let k = format!("S|{skill}");
        if !items.contains(&k) {
            items.push(k);
        }
        for u in &g.supports {
            if u.get("en").is_some_and(|en| META.contains(&en)) {
                continue;
            }
            let Some(sup) = gem_game_id(u, true) else { continue };
            if !used.insert(sup.clone()) {
                continue;
            }
            let k = format!("U|{skill}|{sup}");
            if !items.contains(&k) {
                items.push(k);
            }
        }
    }
    items
}

/// Sections ("from level", items) to level spans per item: what a later section no longer has
/// ends a level before it; a section followed by one of the same level gives way to it.
pub fn spans(snaps: &[(u32, Vec<String>)]) -> Vec<(String, Vec<[u32; 2]>)> {
    let mut out: Vec<(String, Vec<[u32; 2]>)> = Vec::new();
    for (i, (ab, items)) in snaps.iter().enumerate() {
        let later = &snaps[i + 1..];
        if later.iter().any(|(x, _)| x == ab) {
            continue;
        }
        let bis = later.iter().find(|(x, _)| x > ab).map_or(100, |(x, _)| x - 1);
        for it in items {
            let pos = out.iter().position(|(k, _)| k == it).unwrap_or_else(|| {
                out.push((it.clone(), Vec::new()));
                out.len() - 1
            });
            let list = &mut out[pos].1;
            match list.last_mut() {
                Some(last) if last[1] + 1 == *ab => last[1] = bis,
                _ => list.push([*ab, bis]),
            }
        }
    }
    out
}

/// The file's `skills`: each skill over the levels it is socketed, its supports over theirs.
pub fn skills_of(b: &Build) -> Vec<Value> {
    // 2.4.0: of an own build only what the game's planner takes (no meta gems, nothing granted by the tree).
    let own = super::ownbuild::is_own(&b.slug);
    let groups = |s: &super::builds::GemPlan| -> Vec<super::builds::GemGroup> { s.groups.iter().filter(|g| !own || super::ownbuild::for_file(&g.gem)).cloned().collect() };
    let snaps: Vec<(u32, Vec<String>)> = b.plan.iter().map(|s| (s.from.max(1), section_items(&groups(s)))).collect();
    let sp = spans(&snaps);
    let mut skills: Vec<Value> = Vec::new();
    for (k, list) in &sp {
        let Some(id) = k.strip_prefix("S|") else { continue };
        for &[von, bis] in list {
            let mut sup = Vec::new();
            for (k2, l2) in &sp {
                let Some(uid) = k2.strip_prefix(&format!("U|{id}|")) else { continue };
                for &[a, z] in l2 {
                    let (v, e) = (a.max(von), z.min(bis));
                    if v <= e {
                        sup.push(json!({ "id": uid, "level_interval": [v, e] }));
                    }
                }
            }
            skills.push(json!({ "id": id, "level_interval": [von, bis], "support_skills": sup }));
        }
    }
    skills.sort_by_key(|s| s["level_interval"][0].as_u64().unwrap_or(0));
    skills
}

/// PoE2's Build Planner folder (Dokumente\My Games\Path of Exile 2\BuildPlanner).
pub fn folder() -> Option<PathBuf> {
    super::filter::folder().map(|d| d.join("BuildPlanner"))
}

/// Writes the build into `game` (the game's own folder): its `BuildPlanner` made only when
/// missing; a file of our name that we did not write is never replaced. The file's path,
/// or why not ("noGame", "notOurs", "write").
pub fn write(game: &Path, b: &Build, lang: &str) -> Result<PathBuf, &'static str> {
    if !game.is_dir() {
        return Err("noGame");
    }
    let dir = game.join("BuildPlanner");
    if !dir.is_dir() && std::fs::create_dir(&dir).is_err() {
        return Err("write");
    }
    let path = dir.join(file_name(&b.slug));
    if let Ok(old) = std::fs::read_to_string(&path) {
        let ours = serde_json::from_str::<Value>(&old).ok().is_some_and(|v| v["author"] == AUTHOR);
        if !ours {
            return Err("notOurs");
        }
    }
    let text = serde_json::to_string_pretty(&build_json(b, lang)).map_err(|_| "write")?;
    crate::atomic_file::write(&path, text.as_bytes()).map_err(|_| "write")?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loyd::poe2::builds;

    fn all() -> builds::Builds {
        let fields: builds::Fields = serde_json::from_str(builds::BUILT_IN_FIELDS).unwrap();
        builds::Builds::parse(builds::BUILT_IN, &fields).unwrap()
    }

    fn uint(v: &Value) -> bool {
        v.as_u64().is_some()
    }

    /// GGG's level_interval: a uint or an array of uints.
    fn interval_ok(v: &Value) -> bool {
        uint(v) || v.as_array().is_some_and(|a| !a.is_empty() && a.iter().all(uint))
    }

    fn markup_ok(s: &str) -> bool {
        // Our own text has no braces of its own: every "{" belongs to a "<key>{".
        s.matches('{').count() == s.matches('}').count() && !s.contains("{}")
    }

    /// Every build as GGG's docs describe the file: a `Build` object with the required
    /// `name`, only the documented keys and types; passives as table ids (strings like
    /// "ailments38") or objects with `id`; skills and supports as metadata paths with
    /// `level_interval` and `additional_text`; the Ascendancy as its internal id.
    /// 2.3.1 (a beginner: „der Baum in der App und der Planer im Spiel sind verschieden“): for every build „Nächster Punkt“
    /// goes, point by point, the very way the file gives the game's planner – connected, every point, same order.
    #[test]
    fn the_app_and_the_planner_file_show_the_same_way_for_every_build() {
        let bs = all();
        assert!(bs.builds.len() >= 28, "{} builds", bs.builds.len());
        for b in &bs.builds {
            let v = build_json(b, "de");
            let file: Vec<String> = v["passives"].as_array().unwrap().iter().map(|p| p.as_str().or_else(|| p["id"].as_str()).unwrap().to_string()).filter(|i| !i.starts_with("Ascendancy")).collect();
            // The app: the first point shown at each step, ticked, then the next.
            let mut p = builds::Progress::default();
            let mut app: Vec<String> = Vec::new();
            while let Some(n) = b.next_nodes(&p, 1).first().map(|n| n.id.clone()) {
                app.push(passive_game_id(&n).unwrap_or_else(|| panic!("{}: {n} has no game id", b.slug)));
                p.ticked.insert(format!("n:{n}"));
            }
            assert_eq!(app, file, "{}", b.slug);
            // By level too: at level L the point shown is the file's point L − 1.
            for level in [2u32, 15, 40] {
                let shown = b.next_nodes(&builds::Progress::default(), level).first().and_then(|n| passive_game_id(&n.id));
                assert_eq!(shown.as_ref(), file.get(level as usize - 2), "{} at level {level}", b.slug);
            }
            let ids: Vec<u32> = b.nodes.iter().map(|n| n.id.parse().unwrap()).collect();
            assert_eq!(super::super::baum::get().loose(&b.cls, &ids), Vec::<u32>::new(), "{}: every point hangs on one before it", b.slug);
        }
    }

    #[test]
    fn every_build_is_a_valid_build_file() {
        const TOP: [&str; 8] = ["name", "author", "link", "description", "ascendancy", "passives", "skills", "inventory_slots"];
        for b in &all().builds {
            for lang in ["de", "en", "fr"] {
                let v = build_json(b, lang);
                let o = v.as_object().unwrap();
                assert!(v["name"].as_str().is_some_and(|n| !n.is_empty() && n.chars().count() <= NAME_MAX && n.starts_with(NAME_PREFIX)), "{}: short name {}", b.slug, v["name"]);
                assert!(o.keys().all(|k| TOP.contains(&k.as_str())), "{}: only documented keys {:?}", b.slug, o.keys());
                for k in ["author", "link", "description", "ascendancy"] {
                    assert!(v.get(k).is_none_or(|x| x.is_string()), "{}: {k} a string", b.slug);
                }
                let asc = v["ascendancy"].as_str().unwrap_or_else(|| panic!("{}: ascendancy", b.slug));
                assert!(asc.chars().last().is_some_and(|c| c.is_ascii_digit() || c == 'b') && asc.chars().next().unwrap().is_ascii_uppercase(), "{asc}");
                let passives = v["passives"].as_array().unwrap_or_else(|| panic!("{}: passives", b.slug));
                assert!(passives.len() >= 20, "{}: the way ({})", b.slug, passives.len());
                for p in passives {
                    let id = p.as_str().or_else(|| p["id"].as_str()).unwrap_or_else(|| panic!("{p}"));
                    assert!(!id.is_empty() && !id.chars().all(|c| c.is_ascii_digit()), "a table id, not the number: {id}");
                    if let Some(t) = p.get("additional_text") {
                        assert!(t.as_str().is_some_and(markup_ok), "{t}");
                        assert!(p.as_object().unwrap().keys().all(|k| ["id", "level_interval", "weapon_set", "additional_text"].contains(&k.as_str())));
                    }
                }
                // 2.1.41: a first build of a new class (Launch-Vorschau): its new gems' ids come with the game data.
                let skills = v["skills"].as_array().map(Vec::as_slice).unwrap_or_else(|| {
                    assert_eq!(b.v10, "vorschau", "{}: skills", b.slug);
                    &[]
                });
                for s in skills {
                    assert!(s["id"].as_str().is_some_and(|i| (i.starts_with("Metadata/Items/Gems/") || i.starts_with("Metadata/Items/Gem/"))), "{s}");
                    assert!(interval_ok(&s["level_interval"]), "{s}");
                    assert!(s.as_object().unwrap().keys().all(|k| ["id", "level_interval", "additional_text", "support_skills"].contains(&k.as_str())));
                    for x in s["support_skills"].as_array().into_iter().flatten() {
                        assert!(x["id"].as_str().is_some_and(|i| (i.starts_with("Metadata/Items/Gems/") || i.starts_with("Metadata/Items/Gem/"))) && interval_ok(&x["level_interval"]), "{x}");
                        assert!(x.as_object().unwrap().keys().all(|k| ["id", "level_interval", "additional_text"].contains(&k.as_str())));
                    }
                    assert!(s.get("additional_text").is_none_or(|t| t.as_str().is_some_and(markup_ok)));
                }
            }
        }
    }

    /// The ids of a file: (passives, ascendancy, skills, supports).
    fn ids_in(v: &Value) -> (Vec<String>, Option<String>, Vec<String>, Vec<String>) {
        let passives = v["passives"].as_array().into_iter().flatten().filter_map(|p| p.as_str().or_else(|| p["id"].as_str()).map(str::to_string)).collect();
        let skills: Vec<&Value> = v["skills"].as_array().into_iter().flatten().collect();
        let sk = skills.iter().filter_map(|s| s["id"].as_str().map(str::to_string)).collect();
        let sup = skills.iter().flat_map(|s| s["support_skills"].as_array().into_iter().flatten()).filter_map(|x| x["id"].as_str().map(str::to_string)).collect();
        (passives, v["ascendancy"].as_str().map(str::to_string), sk, sup)
    }

    fn active(iv: &Value, level: u64) -> bool {
        iv.as_array().is_some_and(|a| a.len() == 2 && a[0].as_u64().unwrap() <= level && level <= a[1].as_u64().unwrap())
    }

    /// 2.2.0 (a player on 2.1.53: "dauerhaft Fehler" with arc-stormweaver – a support in the file twice):
    /// at no level is a support gem in the file twice (under two skills or twice under one), nor a
    /// skill twice; no passive twice.
    #[test]
    fn no_gem_twice_at_any_level() {
        for b in &all().builds {
            for lang in ["de", "en", "fr"] {
                let v = build_json(b, lang);
                let skills = v["skills"].as_array().cloned().unwrap_or_default();
                for level in 1..=100u64 {
                    let mut seen_s = std::collections::HashSet::new();
                    let mut seen_u = std::collections::HashSet::new();
                    for s in skills.iter().filter(|s| active(&s["level_interval"], level)) {
                        assert!(seen_s.insert(s["id"].as_str().unwrap()), "{} {lang}: skill {} twice at level {level}", b.slug, s["id"]);
                        for x in s["support_skills"].as_array().into_iter().flatten().filter(|x| active(&x["level_interval"], level)) {
                            assert!(seen_u.insert(x["id"].as_str().unwrap()), "{} {lang}: support {} twice at level {level}", b.slug, x["id"]);
                            assert!(active(&s["level_interval"], level), "a support only while its skill is there");
                        }
                    }
                }
                let (passives, ..) = ids_in(&v);
                let set: std::collections::HashSet<_> = passives.iter().collect();
                assert_eq!(set.len(), passives.len(), "{}: a passive twice", b.slug);
            }
        }
    }

    /// 2.2.0: every id in a file is one of the game export (`build-ids.json`, GGG's tree export and
    /// the game's gem data; `node src/loyd/buildplaner/pruefe-builddateien.mjs` checks it against
    /// the export itself).
    #[test]
    fn every_id_is_from_the_game_export() {
        let id = ids();
        let values = |k: &str| -> std::collections::HashSet<String> { id[k].as_object().unwrap().values().filter_map(|v| v.as_str().map(str::to_string)).collect() };
        let (mut pas, asc, gems, sups) = (values("passive"), values("aszendenz"), values("gemmen"), values("unterstuetzungen"));
        // 2.2.0: and the Ascendancy points (GGG's export, aszendenz-baum.json).
        for a in asc_tree()["baum"].as_object().unwrap().values() {
            pas.extend(a["knoten"].as_object().unwrap().values().filter_map(|n| n["id"].as_str().map(str::to_string)));
        }
        for b in &all().builds {
            for lang in ["de", "en", "fr"] {
                let (p, a, s, u) = ids_in(&build_json(b, lang));
                assert!(p.iter().all(|x| pas.contains(x)), "{}: passive", b.slug);
                assert!(a.as_ref().is_some_and(|x| asc.contains(x)), "{}: ascendancy {a:?}", b.slug);
                assert!(s.iter().all(|x| gems.contains(x) || sups.contains(x)), "{}: skill", b.slug);
                assert!(u.iter().all(|x| sups.contains(x) || gems.contains(x)), "{}: support", b.slug);
            }
        }
    }

    /// 2.3.3 (#51, #52: „Permafrostbolzen · Hexenjäger“ was „???“ in the game's planner, checked in the game 02.01.2027):
    /// every gem id of the app's own list and of every build's file is one the game has.
    #[test]
    fn every_gem_id_is_one_the_game_takes() {
        let v: Value = serde_json::from_str(GEM_IDS).unwrap();
        let real: std::collections::HashSet<&str> = v["echt"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert!(real.len() > 1400, "the game's gem ids: {}", real.len());
        assert!(v["aus"].as_object().unwrap().iter().all(|(k, x)| !real.contains(k.as_str()) && real.contains(x.as_str().unwrap())), "every translation leads to a real id");
        for k in ["gemmen", "unterstuetzungen"] {
            for (en, x) in ids()[k].as_object().unwrap() {
                assert!(real.contains(x.as_str().unwrap()), "build-ids.json, {en}: {x} is not an id of the game");
            }
        }
        for b in &all().builds {
            let (_, _, s, u) = ids_in(&build_json(b, "de"));
            for x in s.iter().chain(&u) {
                assert!(real.contains(x.as_str()), "{}: {x} makes the whole build „???“", b.slug);
            }
        }
        let w = build_json(all().get("permafrost-bolts-witchhunter").unwrap(), "de").to_string();
        assert!(w.contains("Metadata/Items/Gem/SkillGemEmergencyReload") && w.contains("SupportGemColdExposure"), "the two gems are in the file");
    }

    /// 2.3.3: loyd.gg's `spielId` (Path of Building's keys) – every one in builds.json becomes a real id; a wrong one the
    /// app cannot translate never gets into a file, a new gem's id does.
    #[test]
    fn loyd_ggs_gem_ids_are_translated() {
        assert_eq!(real_gem_id("Metadata/Items/Gems/SkillGemEmergencyReload").as_deref(), Some("Metadata/Items/Gem/SkillGemEmergencyReload"));
        assert_eq!(real_gem_id("Metadata/Items/Gems/SkillGemColdExposureSupport").as_deref(), Some("Metadata/Items/Gems/SupportGemColdExposure"));
        assert_eq!(real_gem_id("Metadata/Items/Gem/SkillGemEmergencyReload").as_deref(), Some("Metadata/Items/Gem/SkillGemEmergencyReload"));
        assert_eq!(real_gem_id("Metadata/Items/Gems/SupportGemZenithTwo").as_deref(), Some("Metadata/Items/Gem/SupportGemZenithTwo"), "the other folder");
        assert_eq!(real_gem_id("Metadata/Items/Gems/SkillGemBrandNewSupportTwo"), None, "only Path of Building writes it so");
        assert!(real_gem_id("Metadata/Items/Gems/SkillGemBrandNewStrike").is_some() && real_gem_id("Metadata/Items/Gems/SupportGemBrandNew").is_some());
        let v: Value = serde_json::from_str(GEM_IDS).unwrap();
        let real: std::collections::HashSet<&str> = v["echt"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        fn walk(v: &Value, out: &mut Vec<String>) {
            match v {
                Value::Object(o) => o.iter().for_each(|(k, x)| if k == "spielId" { out.extend(x.as_str().map(str::to_string)) } else { walk(x, out) }),
                Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
                _ => {}
            }
        }
        let mut seen = Vec::new();
        walk(&serde_json::from_str(super::super::builds::BUILT_IN).unwrap(), &mut seen);
        assert!(seen.len() > 100, "builds.json has game ids");
        for id in seen {
            assert!(real_gem_id(&id).is_some_and(|x| real.contains(x.as_str())), "{id} cannot be translated");
        }
    }

    /// 2.2.0: like loyd.gg's files (scripts/poe2-builddateien.mjs): sections become level spans, a
    /// support only once per section (the first skill keeps it), meta gems stay out.
    #[test]
    fn sections_become_spans_like_loyd_gg() {
        let snaps = vec![
            (1, vec!["S|a".to_string(), "U|a|x".to_string()]),
            (5, vec!["S|a".to_string(), "S|b".to_string(), "U|b|x".to_string()]),
            (5, vec!["S|a".to_string(), "S|b".to_string(), "U|a|x".to_string()]),
            (20, vec!["S|b".to_string()]),
        ];
        let sp = spans(&snaps);
        let get = |k: &str| sp.iter().find(|(x, _)| x == k).map(|(_, l)| l.clone()).unwrap_or_default();
        assert_eq!(get("S|a"), vec![[1, 19]], "the later section of level 5 counts");
        assert_eq!(get("U|a|x"), vec![[1, 19]]);
        assert_eq!(get("U|b|x"), Vec::<[u32; 2]>::new(), "the section given way to is not used");
        assert_eq!(get("S|b"), vec![[5, 100]]);
        // Every skill of the plan is in the file, every support (once) under one of them.
        for b in &all().builds {
            let v = build_json(b, "de");
            let (_, _, s, u) = ids_in(&v);
            for g in b.plan.iter().flat_map(|p| &p.groups) {
                if g.gem.get("en").is_some_and(|en| META.contains(&en)) {
                    continue;
                }
                let Some(gid) = gem_game_id(&g.gem, false) else { continue };
                assert!(s.contains(&gid), "{}: {:?} not in the file", b.slug, g.gem.get("en"));
                for x in &g.supports {
                    if x.get("en").is_some_and(|en| META.contains(&en)) {
                        continue;
                    }
                    if let Some(sid) = gem_game_id(x, true) {
                        assert!(u.contains(&sid), "{}: {:?} not in the file", b.slug, x.get("en"));
                    }
                }
            }
        }
        // Loyd's build: Skelettkrieger with Letzter Atemzug, Opferlamm I, Fleischschild II (at some level).
        let w = build_json(all().get("minion-army-infernalist").unwrap(), "de");
        let sw: Vec<&Value> = w["skills"].as_array().unwrap().iter().filter(|s| s["id"] == "Metadata/Items/Gems/SkillGemSkeletalWarriorWeaponSkill").collect();
        assert!(!sw.is_empty(), "Skelettkrieger");
        assert!(w["skills"].as_array().unwrap().iter().any(|s| s["id"] == "Metadata/Items/Gems/SkillGemSummonSpectre"), "Schemen unterwerfen");
        let d = build_json(all().get("lightning-arrow-deadeye").unwrap(), "de");
        assert!(!d["skills"].as_array().unwrap().is_empty(), "25.12.2026: „Bestie zähmen“ is no longer in this build");
    }

    /// 2.3.1: the free Ascendancy passives („Blutige Magie“, „Meisterwerk des Schmieds“) cost none of the 8 points: the
    /// way has 8 points beside them, and they are never the next one to take.
    #[test]
    fn free_ascendancy_passives_cost_no_point() {
        for (asc, free) in [("Witch2", ASC_FREE[0]), ("Warrior3", ASC_FREE[1])] {
            let nodes = asc_tree()["baum"][asc]["knoten"].as_object().unwrap();
            let steps: Vec<super::super::builds::AscStep> = nodes
                .iter()
                .filter(|(_, n)| n["id"].as_str().is_some_and(|i| i.contains("Notable")))
                .map(|(k, _)| super::super::builds::AscStep { trial: 1, id: k.parse().ok(), ..Default::default() })
                .collect();
            let way = asc_passives(asc, &steps);
            assert!(way.iter().any(|i| i == free), "{asc}");
            assert_eq!(way.iter().filter(|i| i.as_str() != free).count(), ASC_POINTS, "{asc}: {way:?}");
        }
        let on = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<std::collections::BTreeSet<String>>();
        assert_eq!(super::super::passives::asc_count(&on(&[ASC_FREE[0], "AscendancyWitch2Small1"])), 1);
    }

    /// 2.2.0: every build's Ascendancy points are in the file – the way from the start to each point of its
    /// trials, GGG's ids of its own Ascendancy, at most 8 points (4 trials × 2), the chosen points included.
    #[test]
    fn the_ascendancy_way_is_in_the_file() {
        for b in &all().builds {
            let v = build_json(b, "de");
            let asc = v["ascendancy"].as_str().unwrap();
            let ids: Vec<&str> = v["passives"].as_array().unwrap().iter().filter_map(|p| p.as_str().or_else(|| p["id"].as_str())).filter(|i| i.starts_with("Ascendancy")).collect();
            assert!(!ids.is_empty(), "{}: no Ascendancy points", b.slug);
            assert!(ids.iter().all(|i| i.starts_with(&format!("Ascendancy{asc}"))), "{}: {ids:?}", b.slug);
            assert!(!ids.iter().any(|i| i.contains("Start")), "{}: the start is not a point", b.slug);
            // 2.3.1: the free ones cost no point.
            let cost = ids.iter().filter(|i| !ASC_FREE.contains(i)).count();
            assert!(cost <= 8, "{}: {cost} points {ids:?}", b.slug);
            let tree = &asc_tree()["baum"][asc]["knoten"];
            // Every chosen point is in – unless the build names more than 8 points' worth (then the later ones).
            let missing: Vec<u32> = b.asc_steps.iter().filter_map(|s| s.id).filter(|s| !tree[s.to_string()]["id"].as_str().is_some_and(|i| ids.contains(&i))).collect();
            assert!(missing.is_empty() || ids.len() >= 6, "{}: points {missing:?} missing with only {} taken", b.slug, ids.len());
            if !missing.is_empty() {
                eprintln!("{}: more than 8 Ascendancy points named, left out {missing:?}", b.slug);
            }
        }
        // 2.4.0: Knight and Infiltrator plan 8 points, not 10 (loyd.gg, VORSCHAU-BUILDS-8-PUNKTE.md) – every point named is in the file.
        for (slug, n) in [("duelist-knight-1-0", 4), ("shadow-infiltrator-1-0", 4)] {
            let list = all();
            let b = list.get(slug).unwrap();
            let way = asc_way(b);
            let tree = &asc_tree()["baum"][asc_internal(b).unwrap()]["knoten"];
            assert_eq!((b.asc_steps.len(), way.len()), (n, ASC_POINTS), "{slug}: {way:?}");
            assert!(b.asc_steps.iter().all(|s| tree[s.id.unwrap().to_string()]["id"].as_str().is_some_and(|i| way.iter().any(|w| w == i))), "{slug}: {way:?}");
        }
        // Loyd's Infernalist: Vassal of K'Tash, Loyal Hellhound, Altered Flesh, Beidat's Will.
        let w = build_json(all().get("minion-army-infernalist").unwrap(), "de");
        let p = w["passives"].to_string();
        for id in ["AscendancyWitch1Notable7"] {
            assert!(p.contains(id), "{id}");
        }
    }

    /// For the comparison with loyd.gg's own files: `LOYD_BUILD_OUT=<dir>` writes every file
    /// (`<dir>/<lang>/<slug>.build`). Run by hand: `cargo test … write_all_build_files -- --ignored`.
    #[test]
    #[ignore]
    fn write_all_build_files() {
        let Some(dir) = std::env::var_os("LOYD_BUILD_OUT") else { return };
        for b in &all().builds {
            for lang in ["de", "en", "fr"] {
                let p = std::path::Path::new(&dir).join(lang);
                std::fs::create_dir_all(&p).unwrap();
                std::fs::write(p.join(format!("{}.build", b.slug)), serde_json::to_string_pretty(&build_json(b, lang)).unwrap()).unwrap();
            }
        }
    }

    #[test]
    fn writes_only_our_own_file() {
        // A sample to look at (scratch only, when asked): LOYD_BUILDFILE_SAMPLE=<path>.
        if let Some(p) = std::env::var_os("LOYD_BUILDFILE_SAMPLE") {
            let b = all().get("minion-army-infernalist").unwrap().clone();
            std::fs::write(p, serde_json::to_string_pretty(&build_json(&b, "de")).unwrap()).unwrap();
        }
        let b = all().get("minion-army-infernalist").unwrap().clone();
        let root = std::env::temp_dir().join(format!("loyd-buildfile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let game = root.join("Path of Exile 2");
        assert_eq!(write(&game, &b, "de"), Err("noGame"), "no game folder: nothing made");
        assert!(!root.exists());
        std::fs::create_dir_all(&game).unwrap();
        let p = write(&game, &b, "de").unwrap();
        assert_eq!(p, game.join("BuildPlanner").join("loydgg-minion-army-infernalist.build"));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!((v["author"].as_str(), v["ascendancy"].as_str()), (Some("loyd.gg"), Some("Witch1")));
        assert!(write(&game, &b, "en").is_ok(), "ours again");
        std::fs::write(&p, r#"{"name":"Mein eigener","author":"Loyd"}"#).unwrap();
        assert_eq!(write(&game, &b, "de"), Err("notOurs"));
        assert!(std::fs::read_to_string(&p).unwrap().contains("Mein eigener"), "untouched");
        std::fs::write(game.join("BuildPlanner").join("fremd.build"), "x").unwrap();
        assert_eq!(std::fs::read_dir(game.join("BuildPlanner")).unwrap().count(), 2, "nothing else written");
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(file_name("A b/c"), "loydgg-a-b-c.build");
        // 2.1.39 (TEST-38): short names the game's tab shows whole (Loyd's example), one per build
        // in every language; without our own name: the skill or its first word.
        assert_eq!(short_name(&b, "de"), "loyd Skelett");
        for lang in ["de", "en", "fr"] {
            let mut seen = std::collections::HashSet::new();
            for x in &all().builds {
                let n = short_name(x, lang);
                assert!(n.starts_with(NAME_PREFIX) && n.chars().count() <= NAME_MAX, "{}: {n}", x.slug);
                assert_eq!(x.short.0.get(lang), Some(&n), "{}: our own name", x.slug);
                assert!(seen.insert(n.clone()), "{lang}: {n} twice");
            }
        }
        let mut new = all().get("volcano-oracle").unwrap().clone();
        new.short = Default::default();
        assert_eq!(short_name(&new, "de"), "loyd Vulkan");
        new.title = crate::loyd::poe2::route::Text::from(Some(&serde_json::json!({ "de": "Giftexplosionspfeil · Pfadfinderin" })));
        assert_eq!(short_name(&new, "de"), "loyd Druide", "the class when nothing else fits");
        assert_eq!(FORMAT, "1 (Experimental)");
        // 2.1.39 (TEST-38): the golden card and the "done" note say the tab in the game's
        // Gemmenschneiden window, by the name the game shows (DE/EN/FR).
        let bs = all();
        let card = builds::card_json(&bs, bs.get("minion-army-infernalist").unwrap(), &Default::default(), 6, 1, "de");
        assert_eq!(card["gameName"], "loyd Skelett");
        let page = include_str!("page.html");
        assert_eq!(page.matches("bfCut: \"").count(), 3, "DE/EN/FR");
        assert!(page.contains("Auch beim Gemmenschneiden: oben der Reiter „{n}“"));
        assert!(page.contains("<div class=\"bfhide\">✂️ ${esc(t.bfCut.replace(\"{n}\", n))}</div>"), "the done note the first time (Umbau 3: the news card is one short line)");
        // 2.1.40 (PoE2 1.0): the way and "Im Spiel anzeigen" stay, with the note on top (DE/EN/FR),
        // in the build box and in the passive tree window.
        assert_eq!(page.matches("bPatch: \"").count(), 3);
        assert!(page.contains("head + pNote() + bfCard() + bfDone()") && page.contains("s.buildNote ?"));
        let tree = include_str!("tree.html");
        // 2.3.1: one line says what is lit and what comes later, in three languages.
        for k in ["now: \"", "next: \"", "later: \"", "small: \""] {
            assert_eq!(tree.matches(k).count(), 3, "{k}");
        }
        assert!(tree.contains("legend(ok ? s.url : \"\", t);"));
        assert_eq!(tree.matches("patch: \"").count(), 3);
        assert!(tree.contains("$(\"pn\").hidden = !s.buildNote"));
        assert!(page.contains("Path of Exile 2 1.0 ist da – der Passivbaum wurde überarbeitet. Der Weg wird gerade auf 1.0 aktualisiert und kann bis dahin abweichen."));
        assert!(page.contains("Blaues Symbol oben links → „{n}“ wählen") && page.matches("<li>${bfName(x)}</li>").count() == 1 && page.contains("bfShort: \"Im Spiel: P → blaues Symbol oben links → „{n}“\""), "the name to pick, as in the game");
    }
}

#[cfg(test)]
mod sketch_tests {
    use super::*;

    /// Umbau 2 (Loyd, 19.12.: „im Aszendenz-Kreis leuchtet kein Weg – eine kleine Skizze: genommene Punkte hell, nächster
    /// orange, Weg dorthin markiert“). Loyd's case: Zauberschaden, Kreaturenleben and the hound taken; next Kreaturenschaden
    /// (Small7, right at the start) – its way from the start is marked.
    #[test]
    fn the_circle_sketch_for_loyds_case() {
        let fields: super::super::builds::Fields = serde_json::from_str(super::super::builds::BUILT_IN_FIELDS).unwrap();
        let bs = super::super::builds::Builds::parse(super::super::builds::BUILT_IN, &fields).unwrap();
        let b = bs.builds.iter().find(|b| b.slug == "minion-army-infernalist").unwrap();
        let on: std::collections::BTreeSet<String> = ["AscendancyWitch1Small5", "AscendancyWitch1Small10", "AscendancyWitch1Notable10"].iter().map(|s| s.to_string()).collect();
        let k = asc_sketch(b, &on, "AscendancyWitch1Small7", "de").expect("a sketch");
        assert!(k["w"].as_f64().unwrap() <= SKETCH + 1.0 && k["h"].as_f64().unwrap() <= SKETCH + 1.0);
        let dots = k["dots"].as_array().unwrap();
        assert_eq!(dots.len(), 23, "every point of the Infernalist's circle");
        let count = |kind: &str| dots.iter().filter(|d| d["k"] == kind).count();
        assert_eq!(count("next"), 1);
        assert_eq!(count("on"), 4, "the start and the three taken");
        assert!(count("plan") >= 4, "the build's later points outlined");
        let lines = k["links"].as_array().unwrap().len();
        assert!(lines >= 22, "the circle's links");
        let way: Vec<&Value> = k["links"].as_array().unwrap().iter().filter(|l| l[4] == "way").collect();
        assert_eq!(way.len(), 1, "Small7 hangs right on the start: one step");
        // Next the vassal (Small7 taken): one step, from Small7.
        let mut on2 = on.clone();
        on2.insert("AscendancyWitch1Small7".into());
        let k2 = asc_sketch(b, &on2, "AscendancyWitch1Notable7", "de").unwrap();
        assert_eq!(k2["links"].as_array().unwrap().iter().filter(|l| l[4] == "way").count(), 1);
        // Verändertes Fleisch from the start: via Small4 – two steps.
        let k3 = asc_sketch(b, &on2, "AscendancyWitch1Notable4", "de").unwrap();
        assert_eq!(k3["links"].as_array().unwrap().iter().filter(|l| l[4] == "way").count(), 2);
        let k4 = asc_sketch(b, &on, "AscendancyNope", "de");
        assert!(k4.is_none(), "an unknown point: no sketch");
        let page = include_str!("page.html");
        assert!(page.contains("ascSketchHtml(a.sketch, t)") && page.contains("Sobald du nach der nächsten Prüfung neue Punkte hast"));
    }
}
