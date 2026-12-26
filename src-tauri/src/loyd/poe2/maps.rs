//! Karten-Tracker (2.1.31): each map of the endgame, from `Client.txt` only.
//! A map starts when the game generates a map area ("Map…", not a hideout);
//! going to the hideout and back through the portal is the same map; a new
//! map (or 20 minutes away) ends it. Per map: name, area level, start, time
//! inside, deaths, and the waystone's check when one was checked shortly
//! before. Kept in `poe2-maps.json` (the last 300), only on this computer.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const FILE: &str = "poe2-maps.json";
const KEEP: usize = 300;
/// Back in the same map within this: the same run (portal to the hideout).
const RESUME_MS: i64 = 20 * 60_000;
/// No log line for this long while in a map, even with PoE2 running: over.
const QUIET_MS: i64 = 3 * 60 * 60_000;
/// A waystone checked this long before the map started counts for it.
const WAYSTONE_MS: i64 = 5 * 60_000;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Map {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    pub level: u32,
    pub who: String,
    pub start: i64,
    /// Time inside so far (ms), without visits to the hideout.
    pub inside: i64,
    /// Inside since (None: away, in the hideout or a town).
    #[serde(default)]
    pub since: Option<i64>,
    /// Last seen inside (left at, or entered at).
    pub last: i64,
    pub deaths: u32,
    #[serde(default)]
    pub done: bool,
    /// The waystone's check: {verdict, keys}.
    #[serde(default)]
    pub waystone: Option<Value>,
}

impl Map {
    fn leave(&mut self, at: i64) {
        if let Some(s) = self.since.take() {
            self.inside += (at - s).max(0);
        }
        self.last = at;
    }

    /// Time inside, up to `now`.
    pub fn ms(&self, now: i64) -> i64 {
        self.inside + self.since.map_or(0, |s| (now - s).max(0))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Tracker {
    pub maps: Vec<Map>,
}

/// A map area by the game's id: "Map…", not a hideout.
pub fn is_map(id: &str) -> bool {
    let l = id.to_ascii_lowercase();
    l.starts_with("map") && !l.contains("hideout")
}

/// "MapSwampTower" → "Swamp Tower" (until the log gives the shown name).
pub fn pretty(id: &str) -> String {
    let core = id.strip_prefix("Map").unwrap_or(id).trim_start_matches('_');
    let mut out = String::new();
    let mut prev_lower = false;
    for c in core.chars() {
        if c == '_' {
            out.push(' ');
            prev_lower = false;
            continue;
        }
        if c.is_uppercase() && prev_lower {
            out.push(' ');
        }
        prev_lower = c.is_lowercase() || c.is_ascii_digit();
        out.push(c);
    }
    let t = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() { id.to_string() } else { t }
}

/// What the map keeps of a waystone's check: its verdict and the keys.
fn compact(check: &Value) -> Value {
    json!({
        "verdict": check["verdict"],
        "keys": check["mods"].as_array().map(|m| m.iter().filter_map(|x| x["key"].as_str()).collect::<Vec<_>>()).unwrap_or_default(),
    })
}

impl Tracker {
    pub fn load(dir: &std::path::Path) -> Self {
        super::read_json(&dir.join(FILE))
    }

    pub fn save(&self, dir: &std::path::Path) {
        let _ = crate::atomic_file::write(&dir.join(FILE), serde_json::to_string(self).unwrap_or_default().as_bytes());
    }

    fn open(&mut self) -> Option<&mut Map> {
        self.maps.last_mut().filter(|m| !m.done)
    }

    /// The newest time known (history read again at a start: skip what is in).
    pub fn newest(&self) -> i64 {
        self.maps.last().map_or(0, |m| m.last.max(m.since.unwrap_or(0)).max(m.start))
    }

    /// An area entered at `at`. True: something changed (to save).
    pub fn enter(&mut self, id: &str, level: u32, who: &str, at: i64, waystone: Option<&(i64, Value)>) -> bool {
        if !is_map(id) {
            return match self.open() {
                Some(m) if m.since.is_some() => {
                    m.leave(at);
                    true
                }
                _ => false,
            };
        }
        if let Some(m) = self.open() {
            if m.id == id && m.who == who && (m.since.is_some() || at - m.last < RESUME_MS) {
                if m.since.is_none() {
                    m.since = Some(at);
                }
                return true;
            }
            m.leave(at);
            m.done = true;
        }
        let ws = waystone.filter(|(t, _)| at - t < WAYSTONE_MS && *t <= at + 60_000).map(|(_, v)| compact(v));
        self.maps.push(Map { id: id.to_string(), name: None, level, who: who.to_string(), start: at, inside: 0, since: Some(at), last: at, deaths: 0, done: false, waystone: ws });
        let skip = self.maps.len().saturating_sub(KEEP);
        if skip > 0 {
            self.maps.drain(..skip);
        }
        true
    }

    /// The area's shown name (newer clients), for the map just entered.
    pub fn name(&mut self, name: &str) -> bool {
        match self.open() {
            Some(m) if m.since.is_some() && m.name.is_none() => {
                m.name = Some(name.to_string());
                true
            }
            _ => false,
        }
    }

    /// The player died: in a map, counted for it.
    pub fn death(&mut self) -> bool {
        match self.open() {
            Some(m) if m.since.is_some() => {
                m.deaths += 1;
                true
            }
            _ => false,
        }
    }

    /// Away for too long: the map is over. 2.1.32: also a map the log left
    /// open (the game closed inside it): over at the log's last line once
    /// PoE2 is not running, or after `QUIET_MS` without any line (it showed
    /// "Karte läuft 6:44:20" after a restart).
    pub fn tick(&mut self, now: i64, last_line: i64, game_running: bool) -> bool {
        match self.open() {
            Some(m) if m.since.is_none() && now - m.last >= RESUME_MS => {
                m.done = true;
                true
            }
            Some(m) if m.since.is_some_and(|s| last_line >= s) && ((!game_running && now - last_line >= 60_000) || now - last_line >= QUIET_MS) => {
                m.leave(last_line);
                m.done = true;
                true
            }
            _ => false,
        }
    }

    /// For `who`: has any map.
    /// 2.3.1: the maps kept under `from` are `to`'s. True: there were some.
    pub fn rename(&mut self, from: &str, to: &str) -> bool {
        let mut any = false;
        for m in self.maps.iter_mut().filter(|m| m.who == from) {
            m.who = to.to_string();
            any = true;
        }
        any
    }

    pub fn any(&self, who: &str) -> bool {
        self.maps.iter().any(|m| m.who == who)
    }

    /// For `who`: started since `from` (count, average, deaths).
    pub fn summary(&self, who: &str, from: i64, now: i64) -> Value {
        let list: Vec<&Map> = self.maps.iter().filter(|m| m.who == who && m.start >= from).collect();
        let done: Vec<i64> = list.iter().filter(|m| m.done).map(|m| m.ms(now)).filter(|ms| *ms > 0).collect();
        let avg = if done.is_empty() { None } else { Some(done.iter().sum::<i64>() / done.len() as i64) };
        json!({ "count": list.len(), "avgMs": avg, "deaths": list.iter().map(|m| m.deaths).sum::<u32>() })
    }

    fn map_json(m: &Map, now: i64) -> Value {
        json!({
            "name": m.name.clone().unwrap_or_else(|| pretty(&m.id)),
            "level": m.level,
            "ms": m.ms(now),
            "deaths": m.deaths,
            "inside": m.since.is_some(),
            "start": m.start,
            "verdict": m.waystone.as_ref().map(|w| w["verdict"].clone()),
        })
    }

    /// The card's block for `who`: the map now, today, the last ten. Null
    /// without any map.
    pub fn json(&self, who: &str, day_start: i64, now: i64) -> Value {
        if !self.any(who) {
            return Value::Null;
        }
        let now_map = self.maps.last().filter(|m| !m.done && m.who == who).map(|m| Self::map_json(m, now));
        let history: Vec<Value> = self.maps.iter().rev().filter(|m| m.who == who && m.done).take(10).map(|m| Self::map_json(m, now)).collect();
        json!({ "now": now_map, "today": self.summary(who, day_start, now), "history": history })
    }
}

/// Local midnight before `now` (unix ms).
pub fn day_start(now: i64) -> i64 {
    use chrono::{Local, TimeZone};
    Local
        .timestamp_millis_opt(now)
        .single()
        .and_then(|t| t.date_naive().and_hms_opt(0, 0, 0))
        .and_then(|d| Local.from_local_datetime(&d).earliest())
        .map_or(now - 86_400_000, |d| d.timestamp_millis())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2.1.54 (A1, 1.0.0c): the ten maps enabled again (Cabaret … Wharf) and the new hideouts (Estate,
    /// Farmlands, Prison) need no list: every „Map…“ area counts, every hideout is a hideout.
    #[test]
    fn maps_and_hideouts_of_1_0_0c() {
        for m in ["Cabaret", "Cloister", "Colony", "Domicile", "Ghetto", "Mausoleum", "Mezzanine", "Plaza", "Septic", "Wharf"] {
            assert!(is_map(&format!("Map{m}")), "{m}");
            assert_eq!(pretty(&format!("Map{m}")), m);
        }
        for h in ["Estate", "Farmlands", "Prison"] {
            let id = format!("MapHideout{h}");
            assert!(!is_map(&id) && crate::loyd::poe2::is_town_id(&id), "{h}");
        }
    }

    #[test]
    fn maps_counted_with_portals_and_deaths() {
        let mut t = Tracker::default();
        let min = 60_000;
        assert!(is_map("MapSwampTower") && !is_map("MapHideoutFelled") && !is_map("G1_town"));
        assert_eq!(pretty("MapSwampTower"), "Swamp Tower");
        assert_eq!(pretty("MapUberBoss_Monolith"), "Uber Boss Monolith");
        let ws = (0, json!({ "verdict": "danger", "mods": [{ "key": "recovery" }] }));
        t.enter("MapHideoutFelled", 1, "Ich", 0, None);
        t.enter("MapSwampTower", 70, "Ich", min, Some(&ws));
        assert!(t.name("Sumpfturm"));
        t.death();
        // To the hideout and back: the same map; the time away not counted.
        t.enter("MapHideoutFelled", 1, "Ich", 4 * min, None);
        assert!(!t.death(), "a death in the hideout is not the map's");
        t.enter("MapSwampTower", 70, "Ich", 6 * min, None);
        t.enter("MapBluff", 71, "Ich", 8 * min, None);
        assert_eq!(t.maps.len(), 2);
        let first = &t.maps[0];
        assert_eq!((first.done, first.deaths, first.ms(0)), (true, 1, 5 * min));
        assert_eq!(first.waystone.as_ref().unwrap()["keys"][0], "recovery");
        assert!(t.maps[1].waystone.is_none(), "the waystone was for the first map");
        let j = t.json("Ich", 0, 10 * min);
        assert_eq!((j["now"]["name"].as_str(), j["now"]["ms"].as_i64()), (Some("Bluff"), Some(2 * min)));
        assert_eq!((j["today"]["count"].as_u64(), j["today"]["deaths"].as_u64(), j["today"]["avgMs"].as_i64()), (Some(2), Some(1), Some(5 * min)));
        assert_eq!(j["history"][0]["name"], "Sumpfturm");
        assert!(t.json("Andere", 0, 0).is_null());
        // Away for 20 minutes: over.
        t.enter("MapHideoutFelled", 1, "Ich", 9 * min, None);
        assert!(t.tick(30 * min, 9 * min, true) && t.maps[1].done);
        // The same map id much later: a new map.
        t.enter("MapBluff", 71, "Ich", 60 * min, None);
        assert_eq!(t.maps.len(), 3);
        // 2.1.32: the game closed inside the map: over at the last line once
        // PoE2 is gone – never "Karte läuft 6:44:20" after a restart.
        assert!(!t.tick(62 * min, 61 * min, true), "PoE2 running, a quiet minute: still on");
        assert!(t.tick(400 * min, 61 * min, false));
        assert_eq!((t.maps[2].done, t.maps[2].ms(400 * min)), (true, min));
        assert!(t.json("Ich", 0, 400 * min)["now"].is_null());
        // PoE2 running but no line for three hours: over too.
        t.enter("MapForest", 72, "Ich", 500 * min, None);
        assert!(!t.tick(600 * min, 500 * min, true) && t.tick(700 * min, 500 * min, true));
    }
}
