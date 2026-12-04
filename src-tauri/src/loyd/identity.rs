//! Who you are, and which target is a training dummy, when the meter started
//! after the login (TEST-2b, 2026-12-04: "#6030" and "Mob #22939" for a whole
//! fight).
//!
//! **Your name.** A meter started after the login learns *which entity* is you
//! from your own stat records (`DataStorage::note_self_stats`) but not your
//! name: the game states it only on a zone load (`33 36`). A2Tools then keeps
//! the remembered name off that entity on purpose, since after a character
//! switch it could be another character's. Here the characters this meter has
//! seen before (`character_sheets`, kept on disk) decide, and only when one of
//! them fits beyond doubt:
//!
//! - same server and class, where known;
//! - your stat records so far (max HP, attack, defence …, `EStat`) against each
//!   one's stats as last seen: one must agree clearly better than every other;
//! - with no stats to compare, no one is named (a new character of the same
//!   class could be playing).
//!
//! Anything less certain names no one: the meter then says "change zone once",
//! and the game's own self record names you on the next zone load. A wrong name
//! is worse than none (two characters of one class, TEST-2c review). The
//! game's self record always replaces a name given here. Entity ids are never
//! kept: they change with every login and zone.
//!
//! **Dummies.** A dummy whose spawn came before the meter started has no NPC
//! code, so no name; A2Tools knows it by its HP (down to 1, back to full,
//! `DataStorage::is_hp_reset_dummy`). Such a target gets the Training
//! Scarecrow's code, so it is named ("Trainingspuppe", "Mannequin") and held
//! to the dummy rules.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::BTreeMap;

use crate::character_sheets::Sheet;
use crate::combat::data_storage::DataStorage;
use crate::i18n::lookup::NpcLookup;

/// The Training Scarecrow's NPC code (A2Tools' `TRAINING_DUMMY_CODES`,
/// "Trainingspuppe" / "Mannequin" in the NPC table).
pub const TRAINING_SCARECROW: i32 = 2300229;

/// Stats both sides must have before they are compared at all.
const MIN_SHARED_STATS: usize = 3;
/// Share of shared stats that must agree for a character to fit (buffs move
/// a few of them for a while).
const MIN_AGREEMENT: f64 = 0.5;
/// How much better the best fit must agree than the next one.
const MIN_LEAD: f64 = 0.25;

/// How well `own` (your stat records so far) agrees with a sheet's stats:
/// the share of the stats both have that are equal. None when they share
/// too few to say.
fn agreement(own: &BTreeMap<u16, i32>, sheet: &Sheet) -> Option<f64> {
    let shared: Vec<u16> = own.keys().filter(|k| sheet.stats.contains_key(k)).copied().collect();
    if shared.len() < MIN_SHARED_STATS {
        return None;
    }
    let equal = shared.iter().filter(|k| own.get(k) == sheet.stats.get(k)).count();
    Some(equal as f64 / shared.len() as f64)
}

/// The name to give an unnamed you, or None when no character fits beyond
/// doubt. `server` 0 and `class` None mean unknown.
pub fn pick_name(sheets: &[Sheet], server: u16, class: Option<&str>, own: &BTreeMap<u16, i32>) -> Option<String> {
    let candidates: Vec<&Sheet> = sheets
        .iter()
        .filter(|s| !s.name.trim().is_empty())
        .filter(|s| server == 0 || s.server_id == server)
        .filter(|s| match (class, s.class.as_deref()) {
            (Some(c), Some(sc)) => c == sc,
            _ => true,
        })
        .collect();
    let mut scored: Vec<(f64, &Sheet)> =
        candidates.iter().filter_map(|s| agreement(own, s).map(|a| (a, *s))).collect();
    if !scored.is_empty() {
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        let (best, sheet) = scored[0];
        let next = scored.get(1).map_or(0.0, |s| s.0);
        // A candidate with no stats to compare could be the one as well.
        let unscored = candidates.len() > scored.len();
        if best >= MIN_AGREEMENT && best - next >= MIN_LEAD && !unscored {
            return Some(sheet.name.trim().to_string());
        }
        return None;
    }
    // Nothing to compare: even a single character left could be a new one of
    // the same class, never seen by this meter. No name.
    None
}

/// Name the local player if the game has not.
pub fn name_yourself(storage: &DataStorage, sheets: &[Sheet]) {
    let Some(id) = storage.local_player_id().and_then(|v| i32::try_from(v).ok()) else { return };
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
        .map(|(_, sheet)| sheet)
        .filter(|s| s.entity == Some(id))
        .map(|s| s.values)
        .unwrap_or_default();
    let Some(name) = pick_name(sheets, profile.server_id, class.as_deref(), &own) else { return };
    tracing::info!(
        "loyd: unnamed local player {id} named '{name}' (server {}, class {class:?}, {} own stats compared)",
        profile.server_id,
        own.len()
    );
    storage.set_local_character_name(Some(name.clone()));
    storage.set_permanent_nickname(id, &name);
}

/// Give a dummy known only by its HP the Training Scarecrow's code.
pub fn name_missed_dummies(storage: &DataStorage, npcs: &NpcLookup) {
    if !npcs.is_training_dummy(TRAINING_SCARECROW) {
        return;
    }
    for id in storage.get_combat_snapshot_light().keys().copied() {
        if storage.mob_code(id).is_none() && storage.is_hp_reset_dummy(id) {
            tracing::info!("loyd: target {id} behaves as a dummy (HP), named as a Training Scarecrow");
            storage.append_mob(id, TRAINING_SCARECROW);
            storage.register_training_dummy(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(name: &str, class: &str, seen_at: i64, stats: &[(u16, i32)]) -> Sheet {
        let mut s: Sheet = serde_json::from_value(serde_json::json!({
            "name": name, "serverId": 1304, "class": class, "seenAt": seen_at,
        }))
        .unwrap();
        s.stats = stats.iter().copied().collect();
        s
    }

    fn own(stats: &[(u16, i32)]) -> BTreeMap<u16, i32> {
        stats.iter().copied().collect()
    }

    #[test]
    fn two_of_one_class_are_told_apart_by_their_stats() {
        let sheets = [
            sheet("Loyd", "Gladiator", 300, &[(1, 52_000), (2, 3_100), (3, 1_800), (4, 900)]),
            sheet("Zweit", "Gladiator", 500, &[(1, 41_000), (2, 2_400), (3, 1_500), (4, 700)]),
        ];
        let mine = own(&[(1, 52_000), (2, 3_100), (3, 1_800), (4, 950)]); // one buffed
        assert_eq!(pick_name(&sheets, 1304, Some("Gladiator"), &mine).as_deref(), Some("Loyd"));
    }

    #[test]
    fn two_of_one_class_without_stats_name_no_one() {
        let sheets = [sheet("Loyd", "Gladiator", 300, &[]), sheet("Zweit", "Gladiator", 500, &[])];
        assert_eq!(pick_name(&sheets, 1304, Some("Gladiator"), &own(&[])), None);
        assert_eq!(pick_name(&sheets, 1304, None, &own(&[])), None, "class unknown: no guess either");
    }

    #[test]
    fn a_single_character_is_named_only_when_its_stats_agree() {
        let sheets = [sheet("Loyd", "Gladiator", 300, &[(1, 52_000), (2, 3_100), (3, 1_800)]), sheet("Alt", "Cleric", 500, &[])];
        assert_eq!(pick_name(&sheets, 1304, Some("Gladiator"), &own(&[])), None, "only one Gladiator, but no stats yet");
        let mine = own(&[(1, 52_000), (2, 3_100), (3, 1_800)]);
        assert_eq!(pick_name(&sheets, 1304, Some("Gladiator"), &mine).as_deref(), Some("Loyd"), "its stats agree");
        let stranger = own(&[(1, 30_000), (2, 1_000), (3, 900)]);
        assert_eq!(pick_name(&sheets, 1304, Some("Gladiator"), &stranger), None, "a new Gladiator, not seen before");
        assert_eq!(pick_name(&sheets, 1304, Some("Ranger"), &own(&[])), None, "no character of that class");
        assert_eq!(pick_name(&sheets, 2001, Some("Gladiator"), &own(&[])), None, "another server");
    }

    #[test]
    fn a_close_second_names_no_one() {
        let sheets = [
            sheet("Loyd", "Gladiator", 300, &[(1, 50_000), (2, 3_000), (3, 1_800), (4, 900)]),
            sheet("Zweit", "Gladiator", 500, &[(1, 50_000), (2, 3_000), (3, 1_800), (4, 700)]),
        ];
        let mine = own(&[(1, 50_000), (2, 3_000), (3, 1_800), (4, 950)]);
        assert_eq!(pick_name(&sheets, 1304, Some("Gladiator"), &mine), None);
    }

    #[test]
    fn a_dummy_known_by_its_hp_gets_the_scarecrows_code_and_name() {
        let storage = DataStorage::new();
        let npcs = NpcLookup::new();
        storage.append_damage({
            let mut p = crate::entity::damage_packet::ParsedDamagePacket::new();
            p.set_actor_id(1454);
            p.set_target_id(22939);
            p.set_damage(100);
            p.set_skill_code(11_390_008);
            p
        });
        for hp in [50_000, 1, 60_000] {
            storage.set_mob_current_hp(22939, hp);
        }
        assert!(storage.is_hp_reset_dummy(22939), "down to 1 and back up");
        name_missed_dummies(&storage, &npcs);
        assert_eq!(storage.mob_code(22939), Some(TRAINING_SCARECROW));
        assert!(storage.is_dummy(22939));
    }
}
