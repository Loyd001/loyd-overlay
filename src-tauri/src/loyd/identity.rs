//! Who you are, and which target is a training dummy, when the meter started
//! after the login.
//!
//! **Why this is needed.** A meter started after the login learns *which
//! entity* is you from your own stat records, but not your name: the game
//! states it only on a zone load (`33 36`). A2Tools keeps a remembered name
//! off that entity on purpose (it could be another character's). And a dummy
//! whose spawn came before the meter started has no NPC code, so no name and
//! no dummy rules; A2Tools knows it only once its HP hits 1 and comes back,
//! which a dummy with much HP may not do in a minute (TEST-2c: named in the
//! first test, not in the second and third).
//!
//! **What this keeps** (`loyd-memory.json`, in the app's folder):
//! - every character the *game* has named (self record): name, class, server
//!   and its stats then. Entity ids are never kept: they change with every
//!   login and zone;
//! - every training dummy whose spawn the meter saw: its map and entity id
//!   with its NPC code. Fixed NPCs keep their id (the same dummy was 22939 in
//!   TEST-2 and TEST-2b).
//!
//! **Your name**, when the game has not said it: the remembered character of
//! your class (and server, where known); several of one class → the one your
//! stats match beyond doubt; otherwise no name ("change zone once"). Until
//! the game has named any character, the name the app remembers
//! (`dpsMeter.userName`) stands in. The game's own self record always wins.
//!
//! **Dummies**: a target with no NPC code is a dummy when the memory knows
//! its id (on this map, or any map while the map is unknown), or when its HP
//! behaved as a dummy's.
//!
//! Every decision goes to `loyd-diagnose.log` (`diag`).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::diag;
use crate::combat::data_storage::DataStorage;
use crate::i18n::lookup::NpcLookup;

/// The Training Scarecrow's NPC code ("Trainingspuppe" / "Mannequin").
pub const TRAINING_SCARECROW: i32 = 2300229;

const MIN_SHARED_STATS: usize = 3;
const MIN_AGREEMENT: f64 = 0.5;
const MIN_LEAD: f64 = 0.25;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct KnownCharacter {
    pub name: String,
    /// `JobClass` as `{:?}`.
    pub class: Option<String>,
    /// 0 when unknown.
    pub server: u16,
    pub stats: BTreeMap<u16, i32>,
    pub seen_at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct KnownDummy {
    pub map: Option<i32>,
    pub entity: i32,
    pub code: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Memory {
    pub characters: Vec<KnownCharacter>,
    pub dummies: Vec<KnownDummy>,
}

impl Memory {
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = crate::atomic_file::write(path, text.as_bytes());
        }
    }

    /// The game named `c`: keep it (replacing what was known of it).
    pub fn note_character(&mut self, c: KnownCharacter) -> bool {
        match self.characters.iter_mut().find(|k| k.name == c.name && (k.server == c.server || k.server == 0 || c.server == 0)) {
            Some(k) => {
                let merged = KnownCharacter {
                    name: c.name.clone(),
                    class: c.class.clone().or(k.class.clone()),
                    server: if c.server != 0 { c.server } else { k.server },
                    stats: if c.stats.is_empty() { k.stats.clone() } else { c.stats.clone() },
                    seen_at: c.seen_at,
                };
                let changed = merged.class != k.class || merged.server != k.server || merged.stats != k.stats;
                *k = merged;
                changed
            }
            None => {
                self.characters.push(c);
                true
            }
        }
    }

    pub fn note_dummy(&mut self, d: KnownDummy) -> bool {
        if self.dummies.iter().any(|k| k.entity == d.entity && k.map == d.map) {
            return false;
        }
        self.dummies.push(d);
        true
    }

    /// The dummy code the memory has for `entity` on `map`.
    pub fn dummy(&self, map: Option<i32>, entity: i32) -> Option<i32> {
        self.dummies
            .iter()
            .find(|d| d.entity == entity && (map.is_none() || d.map.is_none() || d.map == map))
            .map(|d| d.code)
    }
}

fn agreement(own: &BTreeMap<u16, i32>, theirs: &BTreeMap<u16, i32>) -> Option<f64> {
    let shared: Vec<&u16> = own.keys().filter(|k| theirs.contains_key(k)).collect();
    if shared.len() < MIN_SHARED_STATS {
        return None;
    }
    let equal = shared.iter().filter(|k| own.get(k) == theirs.get(k)).count();
    Some(equal as f64 / shared.len() as f64)
}

/// The name for an unnamed you, with why (for the log). `class`/`server`
/// unknown: None / 0.
pub fn pick_name(
    known: &[KnownCharacter],
    server: u16,
    class: Option<&str>,
    own: &BTreeMap<u16, i32>,
    remembered: Option<&str>,
) -> Result<String, String> {
    if known.is_empty() {
        // Nothing the game has confirmed yet: the name the app remembers.
        return remembered
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_string)
            .ok_or_else(|| "no character known yet and no remembered name: change zone once".into());
    }
    let Some(class) = class else { return Err("your class is not known yet (use a skill)".into()) };
    let candidates: Vec<&KnownCharacter> = known
        .iter()
        .filter(|k| server == 0 || k.server == 0 || k.server == server)
        .filter(|k| k.class.as_deref().is_none_or(|c| c == class))
        .collect();
    match candidates.as_slice() {
        [] => Err(format!("no known character of class {class}")),
        [one] => Ok(one.name.clone()),
        several => {
            let mut scored: Vec<(f64, &KnownCharacter)> =
                several.iter().filter_map(|k| agreement(own, &k.stats).map(|a| (a, *k))).collect();
            scored.sort_by(|a, b| b.0.total_cmp(&a.0));
            let names: Vec<&str> = several.iter().map(|k| k.name.as_str()).collect();
            match scored.as_slice() {
                [(best, k), rest @ ..]
                    if *best >= MIN_AGREEMENT
                        && rest.first().is_none_or(|(next, _)| best - next >= MIN_LEAD)
                        && scored.len() == several.len() =>
                {
                    Ok(k.name.clone())
                }
                _ => Err(format!("{} characters of class {class} ({}), stats do not decide", several.len(), names.join(", "))),
            }
        }
    }
}

/// The identity side, kept between the module's ticks.
pub struct Identity {
    path: PathBuf,
    settings: PathBuf,
    pub memory: Memory,
    last_local: Option<i64>,
    last_reason: String,
    targets_logged: HashSet<i32>,
}

impl Identity {
    pub fn new(dir: &Path) -> Self {
        let path = dir.join("loyd-memory.json");
        let memory = Memory::load(&path);
        diag::line(&format!(
            "memory: {} character(s), {} dummy/dummies known",
            memory.characters.len(),
            memory.dummies.len()
        ));
        Self { path, settings: dir.join("settings.json"), memory, last_local: None, last_reason: String::new(), targets_logged: HashSet::new() }
    }

    fn remembered_name(&self) -> Option<String> {
        std::fs::read_to_string(&self.settings)
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v.get("dpsMeter.userName").and_then(|x| x.as_str()).map(str::to_string))
            .filter(|n| !n.trim().is_empty())
    }

    /// One tick: learn, then name you and the dummies.
    pub fn tick(&mut self, storage: &DataStorage, npcs: &NpcLookup) {
        let mut dirty = self.learn(storage, npcs);
        self.name_yourself(storage);
        dirty |= self.name_dummies(storage, npcs);
        if dirty {
            self.memory.save(&self.path);
        }
    }

    /// Characters the game named, dummies whose spawn was seen.
    fn learn(&mut self, storage: &DataStorage, npcs: &NpcLookup) -> bool {
        let mut dirty = false;
        if storage.local_identity_from_self_record() {
            let profile = storage.local_profile();
            if let Some(name) = profile.name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
                let id = storage.local_player_id().and_then(|v| i32::try_from(v).ok());
                let stats = storage
                    .own_stats_since(0)
                    .map(|(_, s)| s)
                    .filter(|s| s.entity.is_some() && s.entity == id)
                    .map(|s| s.values)
                    .unwrap_or_default();
                let c = KnownCharacter {
                    name: name.to_string(),
                    class: profile.class.map(|j| format!("{j:?}")),
                    server: profile.server_id,
                    stats,
                    seen_at: crate::clock::now_ms(),
                };
                let (class, server) = (c.class.clone(), c.server);
                if self.memory.note_character(c) {
                    diag::line(&format!("game named you: '{name}' (class {class:?}, server {server}) — remembered"));
                    dirty = true;
                }
            }
        }
        let map = storage.current_map_id();
        for (entity, code) in storage.get_mob_data() {
            if npcs.is_training_dummy(code) && self.memory.note_dummy(KnownDummy { map, entity, code }) {
                diag::line(&format!("dummy seen: entity {entity} on map {map:?}, NPC code {code} — remembered"));
                dirty = true;
            }
        }
        dirty
    }

    fn name_yourself(&mut self, storage: &DataStorage) {
        let local = storage.local_player_id();
        if local != self.last_local {
            diag::line(&format!(
                "local player id: {local:?} (from the game's self record: {})",
                storage.local_identity_from_self_record()
            ));
            self.last_local = local;
            self.last_reason.clear();
        }
        let Some(id) = local.and_then(|v| i32::try_from(v).ok()) else { return };
        if storage.local_identity_from_self_record() || storage.get_nickname(id).is_some() {
            return;
        }
        let profile = storage.local_profile();
        let class = profile.class.map(|j| format!("{j:?}")).or_else(|| {
            storage
                .get_combat_snapshot_light()
                .values()
                .find_map(|t| t.actors.get(&id).and_then(|a| a.job))
                .map(|j| format!("{j:?}"))
        });
        let own = storage
            .own_stats_since(0)
            .map(|(_, s)| s)
            .filter(|s| s.entity == Some(id))
            .map(|s| s.values)
            .unwrap_or_default();
        match pick_name(&self.memory.characters, profile.server_id, class.as_deref(), &own, self.remembered_name().as_deref()) {
            Ok(name) => {
                diag::line(&format!("you (entity {id}) named '{name}' (class {class:?}, server {})", profile.server_id));
                storage.set_local_character_name(Some(name.clone()));
                storage.set_permanent_nickname(id, &name);
            }
            Err(reason) => {
                if reason != self.last_reason {
                    diag::line(&format!("you (entity {id}) not named: {reason}"));
                    self.last_reason = reason;
                }
            }
        }
    }

    fn name_dummies(&mut self, storage: &DataStorage, npcs: &NpcLookup) -> bool {
        let map = storage.current_map_id();
        let local = storage.local_player_id().and_then(|v| i32::try_from(v).ok());
        for (id, target) in storage.get_combat_snapshot_light() {
            if storage.mob_code(id).is_some() || storage.is_known_player(id) {
                continue;
            }
            let remembered = self.memory.dummy(map, id);
            let by_hp = storage.is_hp_reset_dummy(id);
            let code = remembered.or(by_hp.then_some(TRAINING_SCARECROW)).filter(|&c| npcs.is_training_dummy(c));
            if let Some(code) = code {
                diag::line(&format!(
                    "target {id} named as a dummy (code {code}; {})",
                    if remembered.is_some() { "remembered id" } else { "its HP went to 1 and back" }
                ));
                storage.append_mob(id, code);
                storage.register_training_dummy(id);
                continue;
            }
            // Once per target: an unknown one you hit, with what is known of it.
            if local.is_some_and(|me| target.actors.contains_key(&me)) && self.targets_logged.insert(id) {
                diag::line(&format!(
                    "target {id} unknown (spawn missed; map {map:?}; HP now {:?}, max seen {:?}; boss: {})",
                    storage.get_mob_current_hp(id),
                    storage.get_mob_hp(id),
                    storage.is_boss(id)
                ));
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(name: &str, class: &str, stats: &[(u16, i32)]) -> KnownCharacter {
        KnownCharacter { name: name.into(), class: Some(class.into()), server: 1304, stats: stats.iter().copied().collect(), seen_at: 0 }
    }

    fn own(stats: &[(u16, i32)]) -> BTreeMap<u16, i32> {
        stats.iter().copied().collect()
    }

    #[test]
    fn before_the_game_named_anyone_the_remembered_name_stands_in() {
        assert_eq!(pick_name(&[], 0, None, &own(&[]), Some("Loyd")).as_deref(), Ok("Loyd"));
        assert!(pick_name(&[], 0, None, &own(&[]), None).is_err());
    }

    #[test]
    fn one_known_character_of_your_class_is_you() {
        let k = [known("Loyd", "Gladiator", &[]), known("Alt", "Cleric", &[])];
        assert_eq!(pick_name(&k, 1304, Some("Gladiator"), &own(&[]), None).as_deref(), Ok("Loyd"));
        assert_eq!(pick_name(&k, 1304, Some("Cleric"), &own(&[]), Some("Loyd")).as_deref(), Ok("Alt"));
        assert!(pick_name(&k, 1304, None, &own(&[]), None).is_err(), "class not known yet");
        assert!(pick_name(&k, 1304, Some("Ranger"), &own(&[]), None).is_err());
    }

    #[test]
    fn two_of_one_class_need_the_stats_to_decide() {
        let k = [
            known("Loyd", "Gladiator", &[(1, 52_000), (2, 3_100), (3, 1_800), (4, 900)]),
            known("Zweit", "Gladiator", &[(1, 41_000), (2, 2_400), (3, 1_500), (4, 700)]),
        ];
        let mine = own(&[(1, 52_000), (2, 3_100), (3, 1_800), (4, 950)]);
        assert_eq!(pick_name(&k, 1304, Some("Gladiator"), &mine, None).as_deref(), Ok("Loyd"));
        assert!(pick_name(&k, 1304, Some("Gladiator"), &own(&[]), None).is_err(), "no stats: no guess");
    }

    #[test]
    fn a_dummy_is_remembered_by_map_and_id() {
        let mut m = Memory::default();
        assert!(m.note_dummy(KnownDummy { map: Some(10), entity: 22939, code: TRAINING_SCARECROW }));
        assert!(!m.note_dummy(KnownDummy { map: Some(10), entity: 22939, code: TRAINING_SCARECROW }));
        assert_eq!(m.dummy(Some(10), 22939), Some(TRAINING_SCARECROW));
        assert_eq!(m.dummy(None, 22939), Some(TRAINING_SCARECROW), "map not known yet");
        assert_eq!(m.dummy(Some(11), 22939), None, "another map");
    }

    #[test]
    fn a_remembered_dummy_is_named_when_its_spawn_was_missed() {
        let storage = DataStorage::new();
        let npcs = NpcLookup::new();
        let dir = std::env::temp_dir().join(format!("loyd-identity-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut id = Identity::new(&dir);
        id.memory.note_dummy(KnownDummy { map: None, entity: 22939, code: TRAINING_SCARECROW });
        storage.append_damage({
            let mut p = crate::entity::damage_packet::ParsedDamagePacket::new();
            p.set_actor_id(1454);
            p.set_target_id(22939);
            p.set_damage(100);
            p.set_skill_code(11_390_008);
            p
        });
        id.tick(&storage, &npcs);
        assert_eq!(storage.mob_code(22939), Some(TRAINING_SCARECROW));
        assert!(storage.is_dummy(22939));
        std::fs::remove_dir_all(&dir).ok();
    }
}
