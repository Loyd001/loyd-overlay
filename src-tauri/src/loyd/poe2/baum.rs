//! 2.1.38 Passivbaum: the game's passive tree as data (src/data/poe2/passivbaum.json,
//! made from Path of Building PoE2's export of the game files, 0.5.5, with the
//! game's German and French names), so the build guide can
//! - name every point by its id as the game does for the class (TEST: the guide
//!   said "Raw Power" – for a witch that node is "Raw Destruction"; loyd.gg's
//!   builds.json is loaded anew at run time, so the names are fixed here, not
//!   only in the file), and drop points the game does not have,
//! - list EVERY point on the way, the small ones too, in the order they are
//!   taken (the shortest way from what is taken to the build's next big point),
//! - draw that way numbered, with one sentence where it goes and why.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::OnceLock;

use serde_json::{Value, json};

use super::builds::Node;
use super::route::Text;

pub const BUILT_IN: &str = include_str!("../../../../src/data/poe2/passivbaum.json");
/// 2.1.41: points the new tree moved (src/loyd/datenimport/umzug.cjs): old id → new id.
pub const UMZUG: &str = include_str!("../../../../src/data/poe2/baum-umzug.json");
/// 2.1.43: loyd.gg's German names for class variants without an official one (the same list as the site).
pub const INOFFIZIELL: &str = include_str!("../../../../src/data/poe2/namen-varianten-inoffiziell.json");

/// The German name loyd.gg gives a node the game has no German name for yet (English → German).
pub fn unofficial_de(en: &str) -> Option<&'static str> {
    static U: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    let u = U.get_or_init(|| {
        let v: serde_json::Value = serde_json::from_str(INOFFIZIELL).unwrap_or_default();
        v["namen"].as_object().map(|m| m.iter().filter_map(|(k, x)| Some((k.clone(), x.as_str()?.to_string()))).collect()).unwrap_or_default()
    });
    u.get(en).map(String::as_str)
}

/// A build's point id after the tree changed (1.0): its new id when it moved, else itself.
pub fn moved(id: &str) -> String {
    static U: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    let u = U.get_or_init(|| {
        let v: serde_json::Value = serde_json::from_str(UMZUG).unwrap_or_default();
        v["ids"].as_object().map(|m| m.iter().filter_map(|(k, x)| Some((k.clone(), x.as_str()?.to_string()))).collect()).unwrap_or_default()
    });
    u.get(id).cloned().unwrap_or_else(|| id.to_string())
}
pub const FORMAT: &str = "loyd-poe2-baum";

/// A node of the main tree: its place, kind (0 small, 1 notable, 2 keystone,
/// 3 attribute, 4 jewel socket, 5 class start) and English name.
#[derive(Debug, Clone)]
pub struct Knoten {
    pub x: f64,
    pub y: f64,
    pub art: u8,
    pub name: String,
}

#[derive(Debug, Default)]
pub struct Baum {
    pub knoten: HashMap<u32, Knoten>,
    adj: HashMap<u32, Vec<u32>>,
    starts: HashMap<String, u32>,
    optionen: HashMap<u32, HashMap<String, String>>,
    aszendenz: HashMap<u32, (String, String)>,
    namen: HashMap<String, (String, String)>,
    warum: HashMap<String, Text>,
    /// 2.1.42: a class variant's own picture (id → class → picture name as loyd.gg keeps it).
    varianten: HashMap<u32, HashMap<String, String>>,
    /// 2.1.42: an Ascendancy built on another's points, some changed (Abyssal Lich → Lich): its base and names.
    asc_varianten: HashMap<String, (String, HashMap<u32, String>)>,
    /// 2.1.43: what you choose at a point (Lessons in War: a skill; Traditions of Combat: a point):
    /// id → [(effect, option point, English name)].
    wahl: HashMap<u32, Vec<(Option<u64>, Option<u64>, String)>>,
    /// 2.4.0 (tree 1.0.1): the campaign's rewards, in the tree since then: free, nothing to choose, never a point set.
    quest: HashSet<u32>,
    /// 2.4.0: the names a point at the same place had before (27417 was "Prospero's Pact" until 1.0.1).
    frueher: HashMap<u32, Vec<String>>,
    pub stand: String,
}

/// The tree built in (read once).
pub fn get() -> &'static Baum {
    static B: OnceLock<Baum> = OnceLock::new();
    B.get_or_init(|| Baum::parse(BUILT_IN).unwrap_or_default())
}

/// The game's class name for builds.json's ("witch" → "Witch").
pub fn class_of(cls: &str) -> &'static str {
    match cls {
        "warrior" => "Warrior",
        "ranger" => "Ranger",
        "huntress" => "Huntress",
        "mercenary" => "Mercenary",
        "monk" => "Monk",
        "witch" => "Witch",
        "sorceress" => "Sorceress",
        "druid" => "Druid",
        // 2.1.40 (1.0): in the tree from the 1.0 data on.
        "duelist" => "Duelist",
        "shadow" => "Shadow",
        _ => "",
    }
}

fn text3(de: &str, en: &str, fr: &str) -> Text {
    Text(BTreeMap::from([("de".to_string(), de.to_string()), ("en".to_string(), en.to_string()), ("fr".to_string(), fr.to_string())]))
}

/// An attribute's official name ("int" → Intelligenz / Intelligence / Intelligence).
fn attribute_text(a: &str) -> Option<Text> {
    Some(match a {
        "str" => text3("Stärke", "Strength", "Force"),
        "dex" => text3("Geschick", "Dexterity", "Dextérité"),
        "int" => text3("Intelligenz", "Intelligence", "Intelligence"),
        _ => return None,
    })
}

impl Baum {
    pub fn parse(text: &str) -> Option<Baum> {
        let v: Value = serde_json::from_str(text).ok()?;
        if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return None;
        }
        let mut b = Baum { stand: v.get("stand").and_then(Value::as_str).unwrap_or("").to_string(), ..Default::default() };
        for (id, k) in v.get("knoten")?.as_object()? {
            let (Ok(id), Some(k)) = (id.parse::<u32>(), k.as_array()) else { continue };
            let (Some(x), Some(y), Some(art), Some(name)) = (k.first().and_then(Value::as_f64), k.get(1).and_then(Value::as_f64), k.get(2).and_then(Value::as_u64), k.get(3).and_then(Value::as_str)) else { continue };
            b.knoten.insert(id, Knoten { x, y, art: art as u8, name: name.to_string() });
            for to in k.get(4).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64) {
                b.adj.entry(id).or_default().push(to as u32);
                b.adj.entry(to as u32).or_default().push(id);
            }
        }
        for (c, id) in v.get("starts").and_then(Value::as_object).into_iter().flatten() {
            if let Some(id) = id.as_u64() {
                b.starts.insert(c.clone(), id as u32);
            }
        }
        for (id, m) in v.get("optionen").and_then(Value::as_object).into_iter().flatten() {
            let Ok(id) = id.parse::<u32>() else { continue };
            let m: HashMap<String, String> = m.as_object().into_iter().flatten().filter_map(|(c, n)| Some((c.clone(), n.as_str()?.to_string()))).collect();
            b.optionen.insert(id, m);
        }
        for (id, a) in v.get("aszendenz").and_then(Value::as_object).into_iter().flatten() {
            if let (Ok(id), Some(asc), Some(name)) = (id.parse::<u32>(), a.get(0).and_then(Value::as_str), a.get(1).and_then(Value::as_str)) {
                b.aszendenz.insert(id, (asc.to_string(), name.to_string()));
            }
        }
        for (en, n) in v.get("namen").and_then(Value::as_object).into_iter().flatten() {
            if let (Some(de), Some(fr)) = (n.get(0).and_then(Value::as_str), n.get(1).and_then(Value::as_str)) {
                b.namen.insert(en.clone(), (de.to_string(), fr.to_string()));
            }
        }
        for (k, t) in v.get("warum").and_then(Value::as_object).into_iter().flatten() {
            b.warum.insert(k.clone(), Text::from(Some(t)));
        }
        for (id, m) in v.get("varianten").and_then(Value::as_object).into_iter().flatten() {
            let Ok(id) = id.parse::<u32>() else { continue };
            b.varianten.insert(id, m.as_object().into_iter().flatten().filter_map(|(c, i)| Some((c.clone(), i.as_str()?.to_string()))).collect());
        }
        for (id, list) in v.get("wahl").and_then(Value::as_object).into_iter().flatten() {
            let Ok(id) = id.parse::<u32>() else { continue };
            let l = list.as_array().into_iter().flatten().filter_map(|c| Some((c.get("effect").and_then(Value::as_u64), c.get("id").and_then(Value::as_u64), c.get("en")?.as_str()?.to_string()))).collect();
            b.wahl.insert(id, l);
        }
        b.quest = v.get("quest").and_then(Value::as_object).into_iter().flatten().filter_map(|(id, _)| id.parse().ok()).collect();
        for (id, l) in v.get("frueher").and_then(Value::as_object).into_iter().flatten() {
            let Ok(id) = id.parse::<u32>() else { continue };
            b.frueher.insert(id, l.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect());
        }
        for (asc, x) in v.get("aszendenzVarianten").and_then(Value::as_object).into_iter().flatten() {
            let Some(basis) = x.get("basis").and_then(Value::as_str) else { continue };
            let namen = x.get("namen").and_then(Value::as_object).into_iter().flatten().filter_map(|(id, n)| Some((id.parse::<u32>().ok()?, n.as_str()?.to_string()))).collect();
            b.asc_varianten.insert(asc.clone(), (basis.to_string(), namen));
        }
        (!b.knoten.is_empty() && !b.starts.is_empty()).then_some(b)
    }

    /// 2.1.41: the tree is GGG's 1.0 (or later): our 1.0 replacements apply (builds.rs, build-1-0.json).
    pub fn is_1_0(&self) -> bool {
        self.stand.split(|c: char| !c.is_ascii_digit()).next().and_then(|m| m.parse::<u32>().ok()).is_some_and(|m| m >= 1)
    }

    /// The data read (else everything stays as builds.json says).
    pub fn ready(&self) -> bool {
        !self.knoten.is_empty()
    }

    /// A node's English name as the game shows it to `class` (switchable nodes differ).
    pub fn name_en(&self, id: u32, class: &str) -> Option<&str> {
        let k = self.knoten.get(&id)?;
        Some(self.optionen.get(&id).and_then(|o| o.get(class)).map_or(k.name.as_str(), String::as_str))
    }

    /// 2.1.41: `en` is a name of node `id` – its own or one of its class names. GGG's 1.0 export
    /// gave some old ids to OTHER points ("Distracting Presence" → "Momentum"): a build's point is
    /// only this node when the names agree (umzug.cjs checks the same).
    /// 2.4.0: a name it had at this place before counts too – a builds.json from before the game's patch means this point.
    pub fn known_as(&self, id: u32, en: &str) -> bool {
        self.knoten.get(&id).is_some_and(|k| k.name == en || self.optionen.get(&id).is_some_and(|o| o.values().any(|n| n == en)))
            || self.frueher.get(&id).is_some_and(|l| l.iter().any(|n| n == en))
    }

    /// 2.4.0: a free reward from the campaign (Path of Building may list it among the points).
    pub fn is_quest(&self, id: u32) -> bool {
        self.quest.contains(&id)
    }

    /// The official name in DE/EN/FR; None for German/French when we do not have them.
    pub fn official(&self, en: &str) -> Option<Text> {
        self.namen.get(en).map(|(de, fr)| text3(de, en, fr))
    }

    /// 2.1.43: no official German name, loyd.gg's own one shown ("Unberührbar (Untouchable)",
    /// marked "inoffizielle Übersetzung") – like the site; the official one always wins.
    pub fn is_unofficial(&self, en: &str) -> bool {
        self.official(en).is_none() && unofficial_de(en).is_some()
    }

    /// A node's name: the official one, else (no German/French here) loyd.gg's German one with the
    /// English (2.1.43), else the build's when its English is the game's, else English for all.
    fn name_text(&self, en: &str, build: Option<&Text>) -> Text {
        if let Some(t) = self.official(en) {
            return t;
        }
        if let Some(de) = unofficial_de(en) {
            return text3(&format!("{de} ({en})"), en, en);
        }
        match build.filter(|t| t.get("en") == Some(en)) {
            Some(t) => t.clone(),
            None => text3(en, en, en),
        }
    }

    /// 2.1.43: the game's name of a choice at point `id` (by its effect, its option point, or its name).
    pub fn choice(&self, id: u32, effect: Option<u64>, option: Option<u64>, en: Option<&str>) -> Option<&str> {
        let list = self.wahl.get(&id)?;
        let hit: Vec<&(Option<u64>, Option<u64>, String)> = list
            .iter()
            .filter(|(e, o, n)| (effect.is_some() && *e == effect) || (option.is_some() && *o == option) || (effect.is_none() && option.is_none() && Some(n.as_str()) == en))
            .collect();
        (hit.len() == 1).then(|| hit[0].2.as_str())
    }

    /// 2.1.42: the class variant's picture of a node ("/img/poe2/knoten/lethalassault.webp"), when it has one.
    pub fn variant_icon(&self, id: u32, class: &str) -> Option<String> {
        self.varianten.get(&id).and_then(|m| m.get(class)).filter(|i| !i.is_empty()).map(|i| format!("/img/poe2/knoten/{i}.webp"))
    }

    /// An Ascendancy node of `asc` by its id (when given) or English name.
    pub fn asc_node(&self, asc: &str, id: Option<u32>, en: &str) -> Option<&str> {
        // 2.1.51: „Master-at-Arms“ (official, loyd.gg's new builds) is the tree's „Master at Arms“.
        let canon = self.aszendenz.values().map(|(a, _)| a).find(|a| same_asc(a, asc)).cloned().unwrap_or_else(|| asc.to_string());
        let asc = canon.as_str();
        // 2.1.42: an Ascendancy on another's points (Abyssal Lich on the Lich's): their nodes, some named anew.
        if let Some((basis, namen)) = self.asc_varianten.get(asc) {
            if let Some((_, n)) = id.and_then(|i| self.aszendenz.get(&i).filter(|(a, _)| a == basis).map(|x| (i, &x.1))) {
                let v = namen.get(&id.unwrap_or_default()).unwrap_or(n);
                if en.is_empty() || v == en {
                    return Some(v.as_str());
                }
            }
            return self.aszendenz.iter().filter(|(_, (a, _))| a == basis).map(|(i, (_, n))| namen.get(i).unwrap_or(n)).find(|v| *v == en).map(String::as_str);
        }
        // 2.1.41: by id only when the name agrees too (1.0 reused ids: Gore Spike's is Sanguine Tides now).
        if let Some((a, n)) = id.and_then(|i| self.aszendenz.get(&i)) {
            if a == asc && (en.is_empty() || n == en) {
                return Some(n.as_str());
            }
        }
        self.aszendenz.values().find(|(a, n)| a == asc && n == en).map(|(_, n)| n.as_str())
    }

    /// The Ascendancy node's official name in DE/EN/FR (the build's words when
    /// its English is the game's and we have no translation).
    pub fn asc_text(&self, en: &str, build: &Text) -> Text {
        self.name_text(en, Some(build))
    }

    /// The shortest way from what is taken to `target` (its nodes in order,
    /// the target last); never through another class's start.
    fn way(&self, have: &HashSet<u32>, target: u32) -> Option<Vec<u32>> {
        let starts: HashSet<u32> = self.starts.values().copied().collect();
        let mut prev: HashMap<u32, Option<u32>> = HashMap::new();
        let mut q: VecDeque<u32> = VecDeque::new();
        let mut from: Vec<u32> = have.iter().copied().collect();
        from.sort_unstable();
        for f in from {
            prev.insert(f, None);
            q.push_back(f);
        }
        while let Some(x) = q.pop_front() {
            if x == target {
                break;
            }
            let mut next: Vec<u32> = self.adj.get(&x).cloned().unwrap_or_default();
            next.sort_unstable();
            for y in next {
                if prev.contains_key(&y) || (starts.contains(&y) && y != target) {
                    continue;
                }
                prev.insert(y, Some(x));
                q.push_back(y);
            }
        }
        prev.get(&target)?;
        let mut out = Vec::new();
        let mut x = target;
        while !have.contains(&x) {
            out.push(x);
            x = (*prev.get(&x)?)?;
        }
        out.reverse();
        Some(out)
    }

    /// 2.4.0 (own builds, ownbuild.rs): the points next to one, by number.
    pub fn links(&self, id: u32) -> Vec<u32> {
        let mut l = self.adj.get(&id).cloned().unwrap_or_default();
        l.sort_unstable();
        l
    }

    /// 2.4.0: a class's start.
    pub fn start_of(&self, cls: &str) -> Option<u32> {
        self.starts.get(class_of(cls)).copied()
    }

    /// 2.4.0: a notable, a keystone or a jewel socket.
    pub fn is_big(&self, id: u32) -> bool {
        self.knoten.get(&id).is_some_and(|k| matches!(k.art, 1 | 2 | 4))
    }

    /// 2.4.0: an own build's way as the app shows it: each point named as the game does for the class, a small one
    /// with the big one it leads to. Points the tree does not have are left out.
    pub fn own_nodes(&self, cls: &str, way: &[u32]) -> Vec<Node> {
        let class = class_of(cls);
        let known: Vec<(u32, &Knoten)> = way.iter().filter_map(|x| Some((*x, self.knoten.get(x)?))).collect();
        let mut goal: Option<Text> = None;
        let mut out: Vec<Node> = known
            .iter()
            .enumerate()
            .rev()
            .map(|(i, (x, k))| {
                let en = self.name_en(*x, class).unwrap_or(&k.name);
                let name = self.name_text(en, None);
                let small = !self.is_big(*x);
                if !small {
                    goal = Some(name.clone());
                }
                let to = |l: &str| goal.as_ref().and_then(|g| g.get(l)).unwrap_or("").to_string();
                let why = if small && goal.is_some() { text3(&format!("Auf dem Weg zu „{}“", to("de")), &format!("On the way to “{}”", to("en")), &format!("En route vers « {} »", to("fr"))) } else { Text::default() };
                Node { id: x.to_string(), name, point: i as u32 + 1, keystone: k.art == 2, why, icon: self.variant_icon(*x, class).unwrap_or_default(), small, unofficial: k.art != 3 && self.is_unofficial(en), attr: (k.art == 3).then(String::new), set: 0 }
            })
            .collect();
        out.reverse();
        out
    }

    /// 2.4.0: a class start: every character has it, it costs no point.
    pub fn is_start(&self, id: u32) -> bool {
        self.knoten.get(&id).is_some_and(|k| k.art == 5)
    }

    /// 2.4.0: the classes whose start one of these points touches (two classes share a start).
    pub fn classes_at(&self, points: &[u32]) -> Vec<&'static str> {
        const ALL: [&str; 10] = ["warrior", "ranger", "huntress", "witch", "sorceress", "mercenary", "monk", "druid", "duelist", "shadow"];
        ALL.into_iter().filter(|c| self.starts.get(class_of(c)).is_some_and(|s| points.contains(s) || self.adj.get(s).is_some_and(|a| a.iter().any(|x| points.contains(x))))).collect()
    }

    /// 2.4.0: the Ascendancy circle a point is in (a variant's points are its base's: "Lich").
    pub fn asc_of(&self, id: u32) -> Option<&str> {
        self.aszendenz.get(&id).map(|(a, _)| a.as_str())
    }

    /// 2.4.0: the Ascendancy whose points `asc` uses (Abyssal Lich → Lich, else itself).
    pub fn asc_basis<'a>(&'a self, asc: &'a str) -> &'a str {
        self.asc_varianten.get(asc).map_or(asc, |(b, _)| b.as_str())
    }

    /// 2.4.0: the point an option belongs to ("Traditions of Combat": the option is a point of its own).
    pub fn choice_of(&self, option: u32) -> Option<(u32, &str)> {
        self.wahl.iter().find_map(|(id, l)| l.iter().find(|(_, o, _)| *o == Some(option as u64)).map(|(_, _, n)| (*id, n.as_str())))
    }

    /// 2.3.1: the points of a way that hang on none before them (nor on the class's start) – none in a right way.
    #[cfg(test)]
    pub fn loose(&self, cls: &str, way: &[u32]) -> Vec<u32> {
        let mut have: HashSet<u32> = self.starts.get(class_of(cls)).copied().into_iter().collect();
        way.iter().copied().filter(|x| { let ok = self.adj.get(x).is_some_and(|a| a.iter().any(|y| have.contains(y))); have.insert(*x); !ok }).collect()
    }

    /// The build's big points (loyd.gg) → every point on the way, in order,
    /// numbered 1, 2, 3 … (point N ≈ after level N+1). Names as the game shows
    /// them to the class; a big point the game does not have, or cannot be
    /// reached, is dropped. `attr`: the attribute the build raises (attribute
    /// nodes: which one to pick). A class we do not know: unchanged.
    pub fn expand(&self, cls: &str, nodes: Vec<Node>, attr: Option<&str>) -> Vec<Node> {
        let class = class_of(cls);
        let Some(&start) = self.starts.get(class) else { return nodes };
        let mut nodes = nodes;
        nodes.sort_by_key(|n| n.point);
        let mut have: HashSet<u32> = HashSet::from([start]);
        let mut out: Vec<Node> = Vec::new();
        for n in nodes {
            let Some(id) = n.id.parse::<u32>().ok() else { continue };
            let Some(en) = self.name_en(id, class) else { continue };
            // 2.1.41: not another point that now has the old id (1.0) – the build's name must be this node's.
            if n.name.get("en").is_some_and(|b| !b.is_empty() && !self.known_as(id, b)) {
                continue;
            }
            let renamed = n.name.get("en") != Some(en);
            let name = self.name_text(en, Some(&n.name));
            let why = if renamed { self.warum.get(&format!("{class}:{id}")).cloned().unwrap_or_default() } else { n.why.clone() };
            if have.contains(&id) {
                continue;
            }
            let Some(way) = self.way(&have, id) else { continue };
            for x in way {
                have.insert(x);
                if x == id {
                    // 2.1.42: the class variant's own picture (1.0 export), else the build's.
                    let icon = match (renamed || n.icon.is_empty(), self.variant_icon(id, class)) {
                        (true, Some(v)) => v,
                        (true, None) if renamed => String::new(),
                        _ => n.icon.clone(),
                    };
                    out.push(Node { id: id.to_string(), name: name.clone(), point: 0, keystone: n.keystone, why: why.clone(), icon, small: false, unofficial: self.is_unofficial(en), attr: None, set: 0 });
                    continue;
                }
                let k = &self.knoten[&x];
                let (to_de, to_en, to_fr) = (name.get("de").unwrap_or(en), name.get("en").unwrap_or(en), name.get("fr").unwrap_or(en));
                let (small_name, small_why) = match (k.art, attr.and_then(attribute_text)) {
                    (3, Some(a)) => (
                        text3(&format!("Attribut: {}", a.get("de").unwrap_or("")), &format!("Attribute: {}", a.get("en").unwrap_or("")), &format!("Attribut : {}", a.get("fr").unwrap_or(""))),
                        text3(&format!("+5 {} wählen – auf dem Weg zu „{to_de}“", a.get("de").unwrap_or("")), &format!("Pick +5 {} – on the way to “{to_en}”", a.get("en").unwrap_or("")), &format!("Choisis +5 {} – en route vers « {to_fr} »", a.get("fr").unwrap_or(""))),
                    ),
                    _ => (
                        self.name_text(self.name_en(x, class).unwrap_or(&k.name), None),
                        text3(&format!("Auf dem Weg zu „{to_de}“"), &format!("On the way to “{to_en}”"), &format!("En route vers « {to_fr} »")),
                    ),
                };
                let unofficial = k.art != 3 && self.is_unofficial(self.name_en(x, class).unwrap_or(&k.name));
                out.push(Node { id: x.to_string(), name: small_name, point: 0, keystone: k.art == 2, why: small_why, icon: String::new(), small: true, unofficial, attr: (k.art == 3).then(String::new), set: 0 });
            }
        }
        for (i, n) in out.iter_mut().enumerate() {
            n.point = i as u32 + 1;
        }
        out
    }

    /// The way drawn around the next point (`next`: its number), in a 280×170
    /// box: the tree's nodes and links there (grey), the build's way as one
    /// line with numbers, and one sentence where it goes and why.
    pub fn drawing(&self, cls: &str, path: &[Node], next: Option<&Node>, lang: &str) -> Value {
        let class = class_of(cls);
        let Some(&start) = self.starts.get(class) else { return Value::Null };
        let ids: Vec<(u32, &Node)> = path.iter().filter_map(|n| Some((n.id.parse::<u32>().ok()?, n))).filter(|(id, _)| self.knoten.contains_key(id)).collect();
        if ids.is_empty() {
            return Value::Null;
        }
        let at = next.and_then(|x| ids.iter().position(|(_, n)| n.id == x.id).or_else(|| ids.iter().position(|(_, n)| n.point >= x.point))).unwrap_or(ids.len() - 1);
        let next = ids[at].0;
        // The next big point (the goal of this stretch).
        let goal = ids[at..].iter().find(|(_, n)| !n.small).or(ids.last()).map(|(id, n)| (*id, *n));
        let goal_at = goal.and_then(|(g, _)| ids.iter().position(|(id, _)| *id == g)).unwrap_or(at);
        let from = at.saturating_sub(6);
        let to = (goal_at + 4).min(ids.len() - 1).max(at);
        let shown: Vec<(u32, &Node)> = ids[from..=to].to_vec();
        // Where the stretch starts: the point before it, or the class start.
        let before = if from == 0 { start } else { ids[from - 1].0 };
        // A fixed scale (points next to each other ~20–30 px apart, the numbers
        // readable): around the stretch from the last point taken to the goal when
        // it fits, else around the next point; the rest of the way runs off the edge.
        let (bw, bh) = (280.0, 170.0);
        let s = 0.2;
        let (vw, vh) = (bw / s, bh / s);
        let xy = |id: u32| self.knoten.get(&id).map(|k| (k.x, k.y)).unwrap_or_default();
        let taken = if at == 0 { start } else { ids[at - 1].0 };
        let (a, g, nx) = (xy(taken), xy(goal.map_or(ids[at].0, |(g, _)| g)), xy(ids[at].0));
        let (cx, cy) = if (a.0 - g.0).abs() < vw * 0.8 && (a.1 - g.1).abs() < vh * 0.8 { ((a.0 + g.0) / 2.0, (a.1 + g.1) / 2.0) } else { nx };
        let (x0, y0, x1, y1) = (cx - vw / 2.0, cy - vh / 2.0, cx + vw / 2.0, cy + vh / 2.0);
        let px = |x: f64, y: f64| [((x - x0) * s).round(), ((y - y0) * s).round()];
        let inside = |k: &Knoten| k.x >= x0 && k.x <= x1 && k.y >= y0 && k.y <= y1;
        let mut near: Vec<(u32, &Knoten)> = self.knoten.iter().filter(|(_, k)| inside(k)).map(|(id, k)| (*id, k)).collect();
        near.sort_by_key(|(id, _)| *id);
        let links: Vec<[f64; 4]> = near
            .iter()
            .flat_map(|(id, k)| self.adj.get(id).into_iter().flatten().filter(move |o| **o > *id).filter_map(move |o| self.knoten.get(o).filter(|ko| inside(ko)).map(|ko| (k, ko))))
            .map(|(a, b)| {
                let (p, q) = (px(a.x, a.y), px(b.x, b.y));
                [p[0], p[1], q[0], q[1]]
            })
            .collect();
        let dots: Vec<Value> = near.iter().map(|(_, k)| { let p = px(k.x, k.y); json!([p[0], p[1], k.art]) }).collect();
        // Numbers where they do not cover each other: the next point first, then the
        // big ones, then the rest by nearness to the next; only inside the box.
        let mut order: Vec<(u32, &Node)> = shown.clone();
        let np = px(nx.0, nx.1);
        order.sort_by(|(ia, na), (ib, nb)| {
            let d = |id: u32| { let p = xy(id); let q = px(p.0, p.1); (q[0] - np[0]).hypot(q[1] - np[1]) };
            ((*ia != next), na.small, d(*ia) as i64).cmp(&((*ib != next), nb.small, d(*ib) as i64))
        });
        let mut labelled: Vec<(u32, [f64; 2])> = Vec::new();
        for (id, _) in &order {
            let p = xy(*id);
            let q = px(p.0, p.1);
            let room = (8.0..=bw - 8.0).contains(&q[0]) && (8.0..=bh - 8.0).contains(&q[1]);
            if room && labelled.iter().all(|(_, o)| (o[0] - q[0]).hypot(o[1] - q[1]) >= 19.0) {
                labelled.push((*id, q));
            }
        }
        let way: Vec<Value> = std::iter::once((before, None))
            .chain(shown.iter().map(|(id, n)| (*id, Some(*n))))
            .filter_map(|(id, n)| {
                let k = self.knoten.get(&id)?;
                let p = px(k.x, k.y);
                let nr = n.filter(|_| labelled.iter().any(|(l, _)| *l == id)).map(|n| n.point);
                Some(json!({ "x": p[0], "y": p[1], "nr": nr, "big": n.is_some_and(|n| !n.small), "next": n.is_some() && id == next }))
            })
            .collect();
        // The sentence: from the last point taken towards the goal, left or right and why.
        let say = goal.map(|(g, gn)| {
            let here = self.knoten.get(&before).map(|k| (k.x, k.y)).unwrap_or_default();
            let there = self.knoten.get(&g).map(|k| (k.x, k.y)).unwrap_or_default();
            let (dx, dy) = (there.0 - here.0, there.1 - here.1);
            let side = if dx.abs() < 120.0 { "" } else if dx < 0.0 { "l" } else { "r" };
            let up = if dy.abs() < 120.0 || dy.abs() < dx.abs() / 2.0 { "" } else if dy < 0.0 { "u" } else { "d" };
            let dir = |l: &str| -> String {
                let h = match (side, l) { ("l", "de") => "links", ("r", "de") => "rechts", ("l", "fr") => "à gauche", ("r", "fr") => "à droite", ("l", _) => "left", ("r", _) => "right", _ => "" };
                let v = match (up, l) { ("u", "de") => "oben", ("d", "de") => "unten", ("u", "fr") => "vers le haut", ("d", "fr") => "vers le bas", ("u", _) => "up", ("d", _) => "down", _ => "" };
                [h, v].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" ")
            };
            let left = ids[at..=goal_at].len();
            let name = gn.name.get(lang).unwrap_or("").to_string();
            let why = gn.why.get(lang).unwrap_or("").trim_end_matches('.').to_string();
            let d = dir(lang);
            match lang {
                "de" => format!("{} zu „{name}“ ({left} {}, kürzester Weg){}", if d.is_empty() { "Weiter".to_string() } else { format!("Nach {d}") }, if left == 1 { "Punkt" } else { "Punkte" }, if why.is_empty() { String::new() } else { format!(": {why}.") }),
                "fr" => format!("{} vers « {name} » ({left} {}, le plus court){}", if d.is_empty() { "Continue".to_string() } else { format!("Va {d}") }, if left == 1 { "point" } else { "points" }, if why.is_empty() { String::new() } else { format!(" : {why}.") }),
                _ => format!("{} to “{name}” ({left} {}, shortest way){}", if d.is_empty() { "Go on".to_string() } else { format!("Go {d}") }, if left == 1 { "point" } else { "points" }, if why.is_empty() { String::new() } else { format!(": {why}.") }),
            }
        });
        // The way's own links: each point to the one it hangs on (the one before it
        // when they touch, else an earlier one or the class start) – the way can fork.
        let all_ids: Vec<u32> = ids.iter().map(|(id, _)| *id).collect();
        let segs: Vec<[f64; 4]> = shown
            .iter()
            .filter_map(|(id, _)| {
                let i = all_ids.iter().position(|x| x == id)?;
                let near = |o: &u32| self.adj.get(id).is_some_and(|a| a.contains(o));
                let parent = all_ids[..i].iter().rev().find(|o| near(o)).copied().or_else(|| near(&start).then_some(start))?;
                let (a, b) = (xy(parent), xy(*id));
                let (p, q) = (px(a.0, a.1), px(b.0, b.1));
                Some([p[0], p[1], q[0], q[1]])
            })
            .collect();
        json!({ "w": bw, "h": bh, "links": links, "dots": dots, "way": way, "segs": segs, "say": say })
    }
}

#[cfg(test)]
mod moved_tests {
    use super::*;

    /// 2.1.41: the table of moved points (datenimport/umzug.cjs) is of our format, between our
    /// tree versions, and every new id is a point of our tree; an id not in it stays.
    #[test]
    fn moved_points_lead_into_the_tree() {
        let u: serde_json::Value = serde_json::from_str(UMZUG).unwrap();
        assert_eq!(u["format"], "loyd-poe2-baum-umzug");
        let tree: serde_json::Value = serde_json::from_str(BUILT_IN).unwrap();
        assert_eq!(u["nach"], tree["stand"], "made for this tree");
        for (old, new) in u["ids"].as_object().unwrap() {
            assert!(tree["knoten"][new.as_str().unwrap()].is_array(), "{old} → {new}");
            assert_eq!(moved(old), new.as_str().unwrap());
        }
        assert_eq!(moved("51184"), "51184");
        assert_eq!(moved("nichts"), "nichts");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: u32, en: &str, point: u32) -> Node {
        Node { id: id.to_string(), name: text3(en, en, en), point, why: text3("w", "w", "w"), ..Default::default() }
    }

    #[test]
    fn the_built_in_tree_reads() {
        let b = get();
        assert!(b.knoten.len() > 4000, "the whole main tree");
        assert_eq!(b.starts.get("Witch"), Some(&54447));
        assert_eq!(b.starts.get("Sorceress"), Some(&54447), "witch and sorceress share a start");
    }

    /// 2.4.0, the tree of 1.0.1: „Prosperos Pakt“ is 9609 now, 27417 is „Sprengstoffexperte“ – a builds.json from
    /// before (the old name at 27417) and one from after both lead there; another name does not.
    #[test]
    fn a_renamed_point_is_found_by_both_names() {
        let b = get();
        assert_eq!(b.name_en(9609, "Shadow"), Some("Prospero's Pact"));
        assert_eq!(b.name_en(27417, "Shadow"), Some("Explosives Expert"));
        assert!(b.known_as(27417, "Explosives Expert") && b.known_as(27417, "Prospero's Pact") && !b.known_as(27417, "Volatile Grenades"));
        assert!(!b.known_as(9609, "Explosives Expert"));
        assert_eq!(moved("27417"), "27417", "the place stays, only its name is another");
        for old in ["Prospero's Pact", "Explosives Expert"] {
            let way = b.expand("shadow", vec![node(27417, old, 5)], None);
            assert_eq!(way.last().map(|n| (n.id.as_str(), n.name.get("de").unwrap_or_default().to_string())), Some(("27417", "Sprengstoffexperte".to_string())), "{old}");
        }
    }

    /// 2.4.0: the campaign's 19 free rewards are in the tree now – no way leads through one, none counts as a point.
    #[test]
    fn the_campaigns_rewards_are_no_points() {
        let b = get();
        assert_eq!(b.quest.len(), 19);
        for id in &b.quest {
            assert!(b.is_quest(*id) && !b.adj.contains_key(id), "{id}: no way to it");
        }
        let bs = super::super::builds::Builds::parse(super::super::builds::BUILT_IN, &serde_json::from_str(super::super::builds::BUILT_IN_FIELDS).unwrap()).unwrap();
        for x in &bs.builds {
            assert!(x.nodes.iter().all(|n| !b.is_quest(n.id.parse().unwrap())), "{}", x.slug);
        }
    }

    /// TEST: "Raw Power" – for a witch the game shows "Raw Destruction".
    #[test]
    fn switchable_points_are_named_for_the_class() {
        let b = get();
        assert_eq!(b.name_en(51184, "Witch"), Some("Raw Destruction"));
        assert_eq!(b.name_en(51184, "Sorceress"), Some("Raw Power"));
        let out = b.expand("witch", vec![node(51184, "Raw Power", 5)], Some("int"));
        let last = out.last().unwrap();
        assert_eq!(last.name.get("en"), Some("Raw Destruction"));
        assert_eq!(last.name.get("de"), Some("Rohe Zerstörung"), "the game's German name");
        assert!(last.why.get("de").unwrap().contains("Diener"), "the reason fits the real point");
        // 2.1.42: the variant's own picture (GGG's 1.0 export), carried by the app – not the other point's.
        assert_eq!(last.icon, "/img/poe2/knoten/increasedmanacostnotable.webp");
        assert!(super::super::img::has(&last.icon));
    }

    /// 2.1.43: the German names: official ones first (game texts), loyd.gg's own ones only where none
    /// is official – "Unberührbar (Untouchable)", marked; the same list as the site.
    #[test]
    fn unofficial_german_names_like_the_site() {
        let b = get();
        assert_eq!(unofficial_de("Untouchable"), Some("Unberührbar"));
        assert!(b.is_unofficial("Untouchable") && !b.is_unofficial("Raw Destruction"), "official first");
        let out = b.expand("duelist", vec![node(56910, "Untouchable", 1)], None);
        if b.is_1_0() {
            let p = out.iter().find(|n| n.id == "56910").unwrap();
            assert_eq!((p.name.get("de"), p.name.get("en"), p.unofficial), (Some("Unberührbar (Untouchable)"), Some("Untouchable"), true));
        }
        // Where the game has its German name, that one – not the list's ("Pirschen und Anspringen").
        assert_eq!(b.official("Stalk and Leap").and_then(|t| t.get("de").map(str::to_string)).as_deref(), Some("Pirschen und Anspringen"));
    }

    /// 2.1.42: class variants (GGG's 1.0 export: one id, another name, values and picture per class):
    /// for the class its variant, for others the base; the Abyssal Lich on the Lich's points.
    #[test]
    fn class_variants_and_the_abyssal_lich() {
        let b = get();
        if !b.is_1_0() {
            return;
        }
        for (id, class, variant, other, base, pic) in [
            (28992, "Huntress", "Primal Instinct", "Ranger", "Honed Instincts", "lethalassault"),
            (42781, "Huntress", "Stalk and Leap", "Ranger", "Clean Shot", "greenattacksmallpassive"),
            (6898, "Druid", "Guardian of the Wilds", "Warrior", "Relentless Vindicator", "stormborn"),
            (56910, "Duelist", "Untouchable", "Mercenary", "Battle-hardened", "fending"),
        ] {
            assert_eq!((b.name_en(id, class), b.name_en(id, other)), (Some(variant), Some(base)), "{id}");
            let out = b.expand(&class.to_lowercase(), vec![node(id, base, 1)], None);
            let p = out.iter().find(|n| n.id == id.to_string()).expect("on the way");
            assert_eq!(p.name.get("en"), Some(variant));
            assert_eq!(p.icon, format!("/img/poe2/knoten/{pic}.webp"));
            assert!(super::super::img::has(&p.icon), "{pic} carried by the app");
        }
        // The reasons as in 1.0 (Harbinger of Disaster lost its critical damage).
        assert!(!b.warum["Druid:64299"].get("de").unwrap().contains("kritisch"));
        // The Abyssal Lich: the Lich's points, 13 of them named anew.
        assert_eq!(b.asc_node("Abyssal Lich", Some(26085), "Umbral Well"), Some("Umbral Well"));
        assert_eq!(b.asc_node("Abyssal Lich", None, "Steward of Kulemak"), Some("Steward of Kulemak"));
        assert_eq!(b.asc_node("Lich", Some(26085), "Umbral Well"), None, "not the Lich's");
        let lich = b.aszendenz.iter().find(|(i, (a, _))| a == "Lich" && !b.asc_varianten["Abyssal Lich"].1.contains_key(i)).map(|(i, (_, n))| (*i, n.clone())).unwrap();
        assert_eq!(b.asc_node("Abyssal Lich", Some(lich.0), &lich.1), Some(lich.1.as_str()), "an unchanged Lich point");
        assert_eq!(b.asc_varianten["Abyssal Lich"].1.len(), 13);
    }

    /// Every point on the way, numbered in order; the big ones where the build has them.
    #[test]
    fn every_point_on_the_way_in_order() {
        let b = get();
        let out = b.expand("witch", vec![node(51184, "Raw Power", 5), node(3823, "Elemental Force", 8)], Some("int"));
        assert!(out.len() >= 3, "small points before the big ones: {}", out.len());
        assert!(out.iter().enumerate().all(|(i, n)| n.point == i as u32 + 1), "numbered 1, 2, 3 …");
        assert_eq!(out.iter().filter(|n| !n.small).count(), 2);
        // Each point touches one taken before it (a way, no jumps).
        let mut have: HashSet<u32> = HashSet::from([54447]);
        for n in &out {
            let id: u32 = n.id.parse().unwrap();
            assert!(b.adj[&id].iter().any(|o| have.contains(o)), "point {} is linked to the way", n.point);
            have.insert(id);
        }
        // A point the game does not have is dropped.
        let out2 = b.expand("witch", vec![node(999_999_999, "Nothing", 1), node(51184, "Raw Power", 5)], None);
        assert!(out2.iter().all(|n| n.id != "999999999"));
    }

    #[test]
    fn the_way_is_drawn_with_numbers_and_a_sentence() {
        let b = get();
        let out = b.expand("witch", vec![node(51184, "Raw Power", 5), node(3823, "Elemental Force", 8)], Some("int"));
        let d = b.drawing("witch", &out, out.first(), "de");
        let way = d["way"].as_array().unwrap();
        assert!(way.len() >= 2 && way[1]["nr"] == 1 && way[1]["next"] == true, "{d}");
        let nx = way.iter().find(|p| p["next"] == true).unwrap();
        assert!((0.0..=280.0).contains(&nx["x"].as_f64().unwrap()) && (0.0..=170.0).contains(&nx["y"].as_f64().unwrap()), "the next point is in the picture");
        // Numbers never cover each other.
        let nrs: Vec<(f64, f64)> = way.iter().filter(|p| !p["nr"].is_null()).map(|p| (p["x"].as_f64().unwrap(), p["y"].as_f64().unwrap())).collect();
        for (i, a) in nrs.iter().enumerate() {
            for b in &nrs[i + 1..] {
                assert!((a.0 - b.0).hypot(a.1 - b.1) >= 19.0, "{nrs:?}");
            }
        }
        let say = d["say"].as_str().unwrap();
        assert!(say.contains("Rohe Zerstörung") && say.contains("kürzester Weg"), "{say}");
        assert!(!d["dots"].as_array().unwrap().is_empty() && !d["links"].as_array().unwrap().is_empty());
    }

    /// 2.1.41: GGG's 1.0 export gave old ids to other points – by id only when the name agrees.
    #[test]
    fn reused_ids_are_not_taken_over() {
        let b = get();
        if !b.is_1_0() {
            return;
        }
        assert!(b.known_as(44765, "Momentum") && !b.known_as(44765, "Distracting Presence"));
        assert_eq!(b.asc_node("Blood Mage", Some(52703), "Gore Spike"), None, "Gore Spike's id is Sanguine Tides now");
        assert_eq!(b.asc_node("Blood Mage", Some(52703), "Sanguine Tides"), Some("Sanguine Tides"));
        let way = b.expand("mercenary", vec![node(44765, "Distracting Presence", 1)], None);
        assert!(way.is_empty(), "another point under the old id is never shown");
    }
}

/// 2.1.51: one Ascendancy, however its name is written („Master-at-Arms“, „Master at Arms“).
pub fn same_asc(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.to_lowercase().replace('-', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    norm(a) == norm(b)
}
