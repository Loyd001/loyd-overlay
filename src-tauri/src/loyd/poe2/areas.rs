//! The area collector (launch day): every area the game generates, as
//! Client.txt tells it, kept in the app's folder (`poe2-areas.json`) and
//! written as a file for the loyd.gg project to `Documents\loyd.gg\
//! gebiete-gesammelt.json`: the game's area id, the name the client writes
//! (`[SCENE] Set Source`, newer clients), the area level, the act, the order
//! and when first seen. Then each placeholder of loyd.gg's route (`x1_…`) is
//! matched to a real id: by the name (sure), else by act and level (marked
//! "unsicher").
//!
//! Only area lines are read: no chat, no names of characters or players.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::route::Route;

/// One area seen. Field names in German, for the loyd.gg project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen {
    pub id: String,
    #[serde(rename = "stufe")]
    pub level: u32,
    /// The names the client wrote for it (its language).
    #[serde(rename = "namen")]
    pub names: BTreeSet<String>,
    #[serde(rename = "akt")]
    pub act: Option<u32>,
    #[serde(rename = "grausam")]
    pub cruel: bool,
    /// 1 for the first area seen, and on.
    #[serde(rename = "reihenfolge")]
    pub order: usize,
    /// First seen, local time "2026-12-11 18:02:11".
    #[serde(rename = "zuerst")]
    pub first: String,
    #[serde(rename = "anzahl")]
    pub times: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Collector {
    pub areas: Vec<Seen>,
    /// The area the last name belongs to.
    #[serde(skip)]
    last: Option<usize>,
}

impl Collector {
    /// An area was generated. True when something new was learned.
    pub fn note_area(&mut self, id: &str, level: u32, act: Option<(u32, bool)>, at_ms: i64) -> bool {
        if let Some(i) = self.areas.iter().position(|a| a.id == id && a.level == level) {
            self.areas[i].times += 1;
            self.last = Some(i);
            return false;
        }
        let first = chrono::DateTime::from_timestamp_millis(at_ms)
            .map(|t| t.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_default();
        self.areas.push(Seen {
            id: id.to_string(),
            level,
            names: BTreeSet::new(),
            act: act.map(|a| a.0),
            cruel: act.is_some_and(|a| a.1),
            order: self.areas.len() + 1,
            first,
            times: 1,
        });
        self.last = Some(self.areas.len() - 1);
        true
    }

    /// The name the client wrote for the area just generated.
    pub fn note_name(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        match self.last.and_then(|i| self.areas.get_mut(i)) {
            Some(a) => a.names.insert(name.to_string()),
            None => false,
        }
    }

    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join("poe2-areas.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = crate::atomic_file::write(&dir.join("poe2-areas.json"), text.as_bytes());
        }
    }
}

/// One placeholder of the route matched to the game's area.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Match {
    /// The route's id (placeholder or sure).
    pub route: String,
    #[serde(rename = "routeName")]
    pub route_name: Value,
    /// The game's id.
    pub id: String,
    /// The names the client wrote (in its language, German on launch day).
    #[serde(rename = "namen")]
    pub names: Vec<String>,
    #[serde(rename = "stufe")]
    pub level: u32,
    #[serde(rename = "akt")]
    pub act: Option<u32>,
    #[serde(rename = "sicher")]
    pub sure: bool,
    /// How: "Name", "Kennung" (the route's id is the game's), "Akt+Stufe",
    /// "Akt+Stufe, mehrdeutig".
    #[serde(rename = "grund")]
    pub how: String,
}

/// Match the route's areas to the areas seen.
pub fn matches(c: &Collector, route: &Route) -> (Vec<Match>, Vec<String>) {
    let mut taken: BTreeSet<usize> = BTreeSet::new();
    let mut out = Vec::new();
    let mut open = Vec::new();
    let lower = |s: &str| s.trim().to_lowercase();
    for r in &route.areas {
        let route_names: BTreeSet<String> = r.name.0.values().chain(r.client_names.iter()).map(|n| lower(n)).collect();
        let mut found: Option<(usize, bool, &str)> = None;
        // The route's id is the game's.
        if r.id_sure {
            found = c.areas.iter().position(|a| a.id == r.id).map(|i| (i, true, "Kennung"));
        }
        // The name the client wrote is one the route knows.
        if found.is_none() {
            found = c
                .areas
                .iter()
                .enumerate()
                .find(|(i, a)| !taken.contains(i) && a.names.iter().any(|n| route_names.contains(&lower(n))))
                .map(|(i, _)| (i, true, "Name"));
        }
        // Same act and level, in order: not sure.
        if found.is_none() && !r.town {
            if let Some(level) = r.level {
                let same: Vec<usize> = c
                    .areas
                    .iter()
                    .enumerate()
                    .filter(|(i, a)| !taken.contains(i) && a.act == Some(r.act) && !a.cruel && a.level == level && !a.id.contains("town"))
                    .map(|(i, _)| i)
                    .collect();
                if let Some(&i) = same.first() {
                    found = Some((i, false, if same.len() == 1 { "Akt+Stufe" } else { "Akt+Stufe, mehrdeutig" }));
                }
            }
        }
        match found {
            Some((i, sure, how)) => {
                taken.insert(i);
                let a = &c.areas[i];
                out.push(Match {
                    route: r.id.clone(),
                    route_name: serde_json::to_value(&r.name).unwrap_or_default(),
                    id: a.id.clone(),
                    names: a.names.iter().cloned().collect(),
                    level: a.level,
                    act: a.act,
                    sure,
                    how: how.to_string(),
                });
            }
            None => open.push(r.id.clone()),
        }
    }
    (out, open)
}

/// The file for the loyd.gg project.
pub fn export(c: &Collector, route: &Route, version: &str) -> Value {
    let (m, open) = matches(c, route);
    json!({
        "format": "loyd-poe2-gebiete",
        "version": 1,
        "erstellt": chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        "quelle": format!("loyd.gg Overlay {version}, aus Client.txt (nur Gebietszeilen)"),
        "hinweis": "zuordnung: Platzhalter der Route (route) → echte Kennung (id) und Name aus dem Spiel (namen, in der Spielsprache). sicher=false: nur über Akt und Gebietsstufe zugeordnet, bitte prüfen. gebiete: alle Gebiete in der Reihenfolge des ersten Betretens (reihenfolge, zuerst, anzahl).",
        "zuordnung": m,
        "offen": open,
        "gebiete": c.areas,
    })
}

/// Documents\loyd.gg (where Windows has the Documents folder).
pub fn export_dir() -> Option<PathBuf> {
    documents().map(|d| d.join("loyd.gg"))
}

pub const EXPORT_FILE: &str = "gebiete-gesammelt.json";

pub fn write_export(c: &Collector, route: &Route, version: &str) -> Result<PathBuf, String> {
    let dir = export_dir().ok_or("no Documents folder")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(EXPORT_FILE);
    let text = serde_json::to_string_pretty(&export(c, route, version)).map_err(|e| e.to_string())?;
    crate::atomic_file::write(&path, text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(windows)]
fn documents() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Documents, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Documents, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

#[cfg(not(windows))]
fn documents() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Documents"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loyd::poe2::route::{Fields, Route};

    fn route() -> Route {
        let f: Fields = serde_json::from_str(crate::loyd::poe2::route::BUILT_IN_FIELDS).unwrap();
        Route::from_json(
            r#"{ "acts": [ { "nr": 1, "areas": [
              { "id": "G1_1", "idSicher": true, "name": { "en": "The Riverbank" }, "level": 1 },
              { "id": "G1_town", "idSicher": true, "town": true, "name": { "en": "Clearfell Encampment" } },
              { "id": "x1_clearfell", "idSicher": false, "name": { "en": "Clearfell" }, "clientNames": { "de": ["Lichtung"] }, "level": 2 },
              { "id": "x1_mud_burrow", "idSicher": false, "name": { "en": "Mud Burrow" }, "level": 3 },
              { "id": "x1_grelwood", "idSicher": false, "name": { "en": "The Grelwood" }, "level": 4 } ] } ] }"#,
            &f,
        )
        .unwrap()
    }

    #[test]
    fn collects_areas_and_names_in_order() {
        let mut c = Collector::default();
        assert!(c.note_area("G1_1", 1, Some((1, false)), 0));
        assert!(c.note_name("Das Flussufer"));
        assert!(c.note_area("G1_town", 15, Some((1, false)), 1000));
        assert!(!c.note_area("G1_1", 1, Some((1, false)), 2000), "again: nothing new");
        assert_eq!(c.areas[0].times, 2);
        assert_eq!(c.areas.iter().map(|a| a.order).collect::<Vec<_>>(), [1, 2]);
        assert!(c.areas[0].names.contains("Das Flussufer"));
        assert!(!c.note_name(""));
    }

    #[test]
    fn placeholders_matched_by_name_else_by_act_and_level() {
        let mut c = Collector::default();
        c.note_area("G1_1", 1, Some((1, false)), 0);
        c.note_area("G1_town", 15, Some((1, false)), 0);
        c.note_area("G1_2", 2, Some((1, false)), 0);
        c.note_name("Lichtung");
        c.note_area("G1_3", 3, Some((1, false)), 0);
        let (m, open) = matches(&c, &route());
        let by = |r: &str| m.iter().find(|x| x.route == r).cloned().unwrap();
        assert_eq!((by("G1_1").id.as_str(), by("G1_1").sure, by("G1_1").how.as_str()), ("G1_1", true, "Kennung"));
        let clearfell = by("x1_clearfell");
        assert_eq!((clearfell.id.as_str(), clearfell.sure, clearfell.how.as_str()), ("G1_2", true, "Name"));
        assert_eq!(clearfell.names, vec!["Lichtung".to_string()]);
        let mud = by("x1_mud_burrow");
        assert_eq!((mud.id.as_str(), mud.sure), ("G1_3", false), "only by act and level: marked");
        assert_eq!(open, vec!["x1_grelwood".to_string()], "not reached yet");
    }

    #[test]
    fn the_file_has_no_chat_and_no_player_names() {
        let mut c = Collector::default();
        c.note_area("G1_1", 1, Some((1, false)), 0);
        let text = serde_json::to_string(&export(&c, &route(), "2.1.15")).unwrap();
        assert!(text.contains("\"zuordnung\"") && text.contains("G1_1"));
        // Only what note_area/note_name take: ids, levels, area names.
        for field in ["character", "player", "chat", "whisper"] {
            assert!(!text.to_lowercase().contains(field), "{field}");
        }
    }

    /// Your Client.txt (private, never in the repo): `A2_POE2_CLIENT_TXT=<copy>
    /// A2_POE2_ROUTE=<route.json> cargo test … collector_on_a_real_client_txt -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn collector_on_a_real_client_txt() {
        use crate::loyd::poe2::parser::{self, Event, Patterns};
        let (Ok(log), Ok(r)) = (std::env::var("A2_POE2_CLIENT_TXT"), std::env::var("A2_POE2_ROUTE")) else { return };
        let text = String::from_utf8_lossy(&std::fs::read(log).unwrap()).into_owned();
        let f: Fields = serde_json::from_str(crate::loyd::poe2::route::BUILT_IN_FIELDS).unwrap();
        let route = Route::from_json(&std::fs::read_to_string(r).unwrap(), &f).unwrap();
        let p = Patterns::default_set();
        let mut c = Collector::default();
        for line in text.lines() {
            let at = parser::line_time(line).unwrap_or(0);
            match parser::parse_line(&p, line) {
                Some(Event::Area { id, level }) => {
                    c.note_area(&id, level, p.act_of(&id), at);
                }
                Some(Event::AreaName(n)) => {
                    c.note_name(&n);
                }
                _ => {}
            }
        }
        let (m, open) = matches(&c, &route);
        println!("areas seen {}, matched {} ({} sure), open {}", c.areas.len(), m.len(), m.iter().filter(|x| x.sure).count(), open.len());
        for x in m.iter().take(25) {
            println!("  {:<22} -> {:<10} level {:>2} {} {:?}", x.route, x.id, x.level, x.how, x.names);
        }
        assert!(c.areas.len() > 10);
    }
}
