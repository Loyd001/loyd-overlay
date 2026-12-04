//! Who you are, and which target is a training dummy, when the meter started
//! after the login (TEST-2b, 2026-12-04: "#6030" and "Mob #22939" for a whole
//! fight).
//!
//! **Your name.** A meter started after the login learns *which entity* is you
//! from your own stat records (`DataStorage::note_self_stats`) but not your
//! name: the game states it only on a zone load (`33 36`). A2Tools then keeps
//! the remembered name off that entity on purpose, since after a character
//! switch it could be another character's. Here the characters this meter has
//! seen before (`character_sheets`, kept on disk) decide: the one of your
//! class you played last, or, before your class shows, the one you played
//! last. Only when the game has not named you, and the game's own self record
//! replaces it whenever it comes. Entity ids are never kept: they change with
//! every login and zone.
//!
//! **Dummies.** A dummy whose spawn came before the meter started has no NPC
//! code, so no name; A2Tools knows it by its HP (down to 1, back to full,
//! `DataStorage::is_hp_reset_dummy`). Such a target gets the Training
//! Scarecrow's code, so it is named ("Trainingspuppe", "Mannequin") and held
//! to the dummy rules.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use crate::character_sheets::Sheet;
use crate::combat::data_storage::DataStorage;
use crate::i18n::lookup::NpcLookup;

/// The Training Scarecrow's NPC code (A2Tools' `TRAINING_DUMMY_CODES`,
/// "Trainingspuppe" / "Mannequin" in the NPC table).
pub const TRAINING_SCARECROW: i32 = 2300229;

/// The name to give an unnamed you, from the characters seen before: of
/// `class` (as `JobClass`'s `{:?}`) when known and any match, else the one
/// played last. `remembered` (the UI's name) wins when it is one of them and
/// its class fits.
pub fn pick_name(sheets: &[Sheet], class: Option<&str>, remembered: Option<&str>) -> Option<String> {
    let fits = |s: &Sheet| match (class, s.class.as_deref()) {
        (Some(c), Some(sc)) => c == sc,
        _ => true,
    };
    if let Some(name) = remembered.map(str::trim).filter(|n| !n.is_empty()) {
        if sheets.iter().any(|s| s.name.trim() == name && fits(s)) {
            return Some(name.to_string());
        }
    }
    let of_class = sheets.iter().filter(|s| fits(s)).max_by_key(|s| s.seen_at);
    let any = sheets.iter().max_by_key(|s| s.seen_at);
    let pick = if class.is_some() { of_class } else { any };
    pick.map(|s| s.name.trim().to_string()).filter(|n| !n.is_empty())
}

/// Name the local player if the game has not.
pub fn name_yourself(storage: &DataStorage, sheets: &[Sheet]) {
    let Some(id) = storage.local_player_id().and_then(|v| i32::try_from(v).ok()) else { return };
    if storage.local_identity_from_self_record() || storage.get_nickname(id).is_some() {
        return;
    }
    let class = storage
        .get_combat_snapshot_light()
        .values()
        .find_map(|t| t.actors.get(&id).and_then(|a| a.job))
        .map(|j| format!("{j:?}"));
    let remembered = storage.local_character_name();
    let Some(name) = pick_name(sheets, class.as_deref(), remembered.as_deref()) else { return };
    tracing::info!("loyd: unnamed local player {id} named '{name}' (class {class:?}, from the characters seen before)");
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

    fn sheet(name: &str, class: &str, seen_at: i64) -> Sheet {
        serde_json::from_value(serde_json::json!({
            "name": name, "serverId": 1304, "class": class, "seenAt": seen_at,
        }))
        .unwrap()
    }

    #[test]
    fn the_character_of_your_class_you_played_last() {
        let sheets = [sheet("Loyd", "Gladiator", 300), sheet("Alt", "Cleric", 500), sheet("Old", "Gladiator", 100)];
        assert_eq!(pick_name(&sheets, Some("Gladiator"), None).as_deref(), Some("Loyd"));
        assert_eq!(pick_name(&sheets, Some("Cleric"), None).as_deref(), Some("Alt"));
        assert_eq!(pick_name(&sheets, None, None).as_deref(), Some("Alt"), "class unknown: played last");
        assert_eq!(pick_name(&sheets, Some("Ranger"), None), None, "no character of that class");
    }

    #[test]
    fn the_remembered_name_when_its_class_fits() {
        let sheets = [sheet("Loyd", "Gladiator", 300), sheet("Alt", "Cleric", 500)];
        assert_eq!(pick_name(&sheets, None, Some("Loyd")).as_deref(), Some("Loyd"));
        assert_eq!(pick_name(&sheets, Some("Cleric"), Some("Loyd")).as_deref(), Some("Alt"), "wrong class: not it");
        assert_eq!(pick_name(&[], None, Some("Loyd")), None, "never seen: no guess");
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
