//! 2.1.54 (TEST-54, Loyd: „alles soll von selbst gehen“): the AION 2 meter without switching by hand.
//!
//! - A new fight after a pause without damage the player sets (5–60 s, default 10 s; A2Tools had 30 s fixed).
//!   A boss keeps at least 30 s, so a phase without damage does not split its fight
//!   (`combat::data_storage::set_idle_reset_ms`).
//! - The mode picks itself from what you hit: a training dummy → TRAIN, a boss → BOSS (and stays while the boss fight
//!   goes on, also when you hit its adds), else TARGET (the enemy you hit last). The meter page follows the event
//!   `loyd-meter-mode` (public/src/js/loydMeter.js). Off: the mode as chosen by hand, as before.
//!
//! Only data the A2Tools core reads already (your hits, its dummy and boss lists). Nothing is sent to the game.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::combat::data_storage::DataStorage;

/// On unless "false".
pub const AUTO_KEY: &str = "loyd.meter.autoMode";
/// Seconds without damage until a new fight begins (5–60).
pub const PAUSE_KEY: &str = "loyd.meter.newFightS";
pub const PAUSE_DEFAULT_S: i64 = 10;
pub const PAUSE_CHOICES: [i64; 7] = [5, 10, 15, 20, 30, 45, 60];
/// A boss fight holds the mode at least this long after your last hit on it.
pub const BOSS_HOLD_MS: i64 = 30_000;

pub fn auto_on(v: Option<&str>) -> bool {
    v != Some("false")
}

/// The pause in ms from the setting (any whole number of seconds, kept within 5–60).
pub fn pause_ms(v: Option<&str>) -> i64 {
    v.and_then(|s| s.trim().parse::<i64>().ok()).unwrap_or(PAUSE_DEFAULT_S).clamp(5, 60) * 1000
}

/// One target you hit: its id, your last hit on it, a dummy, a boss.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub target: i32,
    pub last: i64,
    pub dummy: bool,
    pub boss: bool,
}

/// The mode for what you hit: a boss you hit within the hold → "bossTargets"; else the latest target: a dummy →
/// "trainTargets", anything else → "lastHitByMe". Nothing hit yet: None (the mode stays).
pub fn pick(hits: &[Hit], now: i64, pause_ms: i64) -> Option<&'static str> {
    let hold = pause_ms.max(BOSS_HOLD_MS);
    if hits.iter().any(|h| h.boss && now - h.last <= hold) {
        return Some("bossTargets");
    }
    let latest = hits.iter().max_by_key(|h| h.last)?;
    Some(if latest.dummy { "trainTargets" } else { "lastHitByMe" })
}

/// Your hits from the core's aggregates (you and your summons).
pub fn hits_of(storage: &DataStorage) -> Vec<Hit> {
    let Some(me) = storage.local_player_id().and_then(|id| i32::try_from(id).ok()) else { return Vec::new() };
    let summons: HashMap<i32, i32> = storage.get_summon_data();
    let mut mine: HashSet<i32> = HashSet::from([me]);
    for &s in summons.keys() {
        if crate::entity::summon_resolver::resolve(s, &summons) == me {
            mine.insert(s);
        }
    }
    storage
        .get_combat_snapshot_light()
        .into_iter()
        .filter_map(|(target, t)| {
            let last = t.actors.iter().filter(|(a, _)| mine.contains(a)).map(|(_, d)| d.last_damage_time).max()?;
            Some(Hit { target, last, dummy: storage.is_dummy(target), boss: storage.is_boss(target) })
        })
        .collect()
}

/// What the loyd thread keeps between its rounds.
#[derive(Debug, Default)]
pub struct Auto {
    pause: i64,
    mode: Option<&'static str>,
    rounds: u32,
}

impl Auto {
    /// One round (each second): the pause into the core, and the mode the meter should show – Some when it is new
    /// or every 5 rounds again (the page may have set its own after a reload).
    pub fn tick(&mut self, dir: &Path, storage: &DataStorage, now: i64) -> Option<&'static str> {
        let setting = |k: &str| crate::loyd::poe2::setting(dir, k);
        let pause = pause_ms(setting(PAUSE_KEY).as_deref());
        let auto = auto_on(setting(AUTO_KEY).as_deref());
        if pause != self.pause {
            self.pause = pause;
            crate::combat::data_storage::set_idle_reset_ms(pause);
            // TRAIN: your hit on a dummy after this pause starts a new fight too.
            if auto {
                storage.set_train_auto_reset_ms(pause);
            }
        }
        if !auto {
            self.mode = None;
            return None;
        }
        self.rounds = self.rounds.wrapping_add(1);
        let want = pick(&hits_of(storage), now, pause)?;
        let new = self.mode != Some(want);
        self.mode = Some(want);
        (new || self.rounds % 5 == 0).then_some(want)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: i64 = 1000;

    #[test]
    fn the_mode_follows_what_you_hit() {
        let dummy = Hit { target: 1, last: 100 * S, dummy: true, boss: false };
        let mob = Hit { target: 2, last: 120 * S, dummy: false, boss: false };
        let boss = Hit { target: 3, last: 130 * S, dummy: false, boss: true };
        assert_eq!(pick(&[], 0, 10 * S), None, "nothing hit: the mode stays");
        assert_eq!(pick(&[dummy], 101 * S, 10 * S), Some("trainTargets"), "the training dummy");
        assert_eq!(pick(&[dummy, mob], 121 * S, 10 * S), Some("lastHitByMe"), "then a mob: the target");
        assert_eq!(pick(&[dummy, mob, boss], 131 * S, 10 * S), Some("bossTargets"), "a boss");
        // Its adds during the boss fight: the boss stays (30 s at least, whatever the pause).
        let add = Hit { target: 4, last: 150 * S, dummy: false, boss: false };
        assert_eq!(pick(&[boss, add], 155 * S, 10 * S), Some("bossTargets"));
        assert_eq!(pick(&[boss, add], 161 * S, 10 * S), Some("lastHitByMe"), "boss fight over after 30 s without a hit on it");
        assert_eq!(pick(&[boss, add], 175 * S, 60 * S), Some("bossTargets"), "a longer pause holds longer");
        // Back to the dummy after the boss.
        let dummy2 = Hit { last: 200 * S, ..dummy };
        assert_eq!(pick(&[boss, add, dummy2], 201 * S, 10 * S), Some("trainTargets"));
    }

    #[test]
    fn the_pause_is_5_to_60_seconds() {
        assert_eq!(pause_ms(None), 10_000, "default 10 s");
        assert_eq!(pause_ms(Some("30")), 30_000);
        assert_eq!((pause_ms(Some("1")), pause_ms(Some("600")), pause_ms(Some("x"))), (5_000, 60_000, 10_000));
        assert!(PAUSE_CHOICES.iter().all(|s| (5..=60).contains(s)) && PAUSE_CHOICES.contains(&PAUSE_DEFAULT_S));
        assert!(auto_on(None) && auto_on(Some("true")) && !auto_on(Some("false")), "on unless turned off");
    }
}
