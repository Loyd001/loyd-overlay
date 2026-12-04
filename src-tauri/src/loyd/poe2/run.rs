//! A campaign run, as the log tells it: the act you are in, the time you split
//! each act at, your level and how often you died. Kept on disk, so a restart
//! of the overlay mid-run loses nothing.
//!
//! Splits: an act is done when you first enter an area of a later act
//! (going back to an earlier town is no split). The timer starts by itself
//! when a new character enters the first area (`start` in the patterns), or
//! by hotkey; pause, manual split and reset are hotkeys too.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::parser::{Event, Patterns};

/// A cruel act's number in `Run::act` and the splits: its act plus this, so
/// it comes after every normal act.
pub const CRUEL: u32 = 10;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Split {
    pub act: u32,
    /// Run time at the split, ms.
    pub at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Run {
    pub character: Option<String>,
    pub class: Option<String>,
    pub level: u32,
    pub act: u32,
    pub cruel: bool,
    pub area_id: Option<String>,
    pub area_name: Option<String>,
    pub area_level: u32,
    pub deaths: u32,
    /// Wall clock (unix ms) the run started; None before the start.
    pub started_at: Option<i64>,
    /// Wall clock the pause began, while paused.
    pub paused_at: Option<i64>,
    /// Time spent paused so far, ms.
    pub paused_total: i64,
    pub splits: Vec<Split>,
    /// A new character's first area was just generated: the next level up
    /// of another name is the new character, not a party member.
    #[serde(skip)]
    pub fresh_at: Option<i64>,
}

impl Run {
    /// Run time at `now`, ms (0 before the start; stands still while paused).
    pub fn elapsed(&self, now: i64) -> i64 {
        let Some(start) = self.started_at else { return 0 };
        let until = self.paused_at.unwrap_or(now);
        (until - start - self.paused_total).max(0)
    }

    pub fn running(&self) -> bool {
        self.started_at.is_some() && self.paused_at.is_none()
    }

    pub fn start_or_pause(&mut self, now: i64) {
        match (self.started_at, self.paused_at) {
            (None, _) => self.started_at = Some(now),
            (Some(_), None) => self.paused_at = Some(now),
            (Some(_), Some(p)) => {
                self.paused_total += now - p;
                self.paused_at = None;
            }
        }
    }

    /// The hotkey: the current act is done now.
    pub fn split_now(&mut self, now: i64) {
        if self.started_at.is_none() {
            return;
        }
        let act = self.act.max(self.splits.last().map_or(0, |s| s.act) + 1).max(1);
        if !self.splits.iter().any(|s| s.act == act) {
            self.splits.push(Split { act, at: self.elapsed(now) });
        }
    }

    /// A new run for the same character: timer, splits and deaths from zero.
    pub fn reset(&mut self) {
        self.started_at = None;
        self.paused_at = None;
        self.paused_total = 0;
        self.splits.clear();
        self.deaths = 0;
    }

    /// One event from the log. `live` is false while the overlay catches up
    /// on the log written before it started: then it only learns who and
    /// where you are, it counts nothing. Returns whether anything changed.
    pub fn apply(&mut self, patterns: &Patterns, event: &Event, now: i64, live: bool) -> bool {
        let before = self.clone();
        match event {
            Event::Area { id, level } => {
                self.area_id = Some(id.clone());
                self.area_level = *level;
                self.area_name = None;
                let fresh = id == &patterns.start.area && *level == patterns.start.area_level;
                if fresh {
                    self.fresh_at = Some(now);
                }
                if live && fresh && (self.started_at.is_none() || self.level <= 1) {
                    // A new character's first area: a new run starts.
                    self.reset();
                    self.level = 1;
                    self.act = 1;
                    self.started_at = Some(now);
                }
                if let Some((act, cruel)) = patterns.act_of(id) {
                    // Cruel acts count on after the normal ones (`CRUEL`).
                    let n = if cruel { act + CRUEL } else { act };
                    if n > self.act {
                        let done = self.act;
                        if live && done > 0 && self.running() && !self.splits.iter().any(|s| s.act == done) {
                            self.splits.push(Split { act: done, at: self.elapsed(now) });
                        }
                        self.act = n;
                        self.cruel = cruel;
                    }
                }
            }
            Event::AreaName(name) => self.area_name = Some(name.clone()),
            Event::LevelUp { name, class, level } => {
                // Party members' level ups are in the log too (the player's
                // Client.txt, Dec 2024). Another name is a new character of
                // yours only right after a new character's first area.
                match self.character.as_deref() {
                    Some(c) if c == name => {}
                    None => self.character = Some(name.clone()),
                    Some(_) if self.fresh_at.is_some() && *level <= 3 => {
                        // The last character's run ends; the new one started
                        // when it entered its first area.
                        if live && self.level > 1 {
                            self.reset();
                            self.act = 1;
                            self.started_at = self.fresh_at;
                        }
                        self.character = Some(name.clone());
                    }
                    Some(_) => return false,
                }
                self.fresh_at = None;
                self.class = Some(class.clone());
                self.level = *level;
            }
            Event::Death { name } => {
                if live && self.character.as_deref() == Some(name.as_str()) {
                    self.deaths += 1;
                }
            }
        }
        *self != before
    }
}

/// The best time at each act's split, over every run of every character.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Best {
    pub splits: BTreeMap<u32, i64>,
}

impl Best {
    /// Keep a run's splits where they beat the best so far.
    pub fn note(&mut self, run: &Run) -> bool {
        let mut changed = false;
        for s in &run.splits {
            let best = self.splits.entry(s.act).or_insert(i64::MAX);
            if s.at < *best {
                *best = s.at;
                changed = true;
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(id: &str, level: u32) -> Event {
        Event::Area { id: id.into(), level }
    }

    #[test]
    fn a_new_character_starts_the_run_and_acts_split_once() {
        let p = Patterns::default_set();
        let mut r = Run::default();
        r.apply(&p, &area("G1_1", 1), 1_000, true);
        assert_eq!(r.started_at, Some(1_000));
        r.apply(&p, &Event::LevelUp { name: "Testheld".into(), class: "Hexe".into(), level: 2 }, 2_000, true);
        r.apply(&p, &area("G1_town", 15), 600_000, true);
        r.apply(&p, &area("G2_1", 16), 1_801_000, true);
        assert_eq!(r.splits, vec![Split { act: 1, at: 1_800_000 }]);
        // Back to act 1's town: no new split, still act 2.
        r.apply(&p, &area("G1_town", 15), 1_900_000, true);
        r.apply(&p, &area("G2_town", 20), 2_000_000, true);
        assert_eq!(r.splits.len(), 1);
        assert_eq!(r.act, 2);
    }

    #[test]
    fn only_your_own_deaths_count_and_only_live() {
        let p = Patterns::default_set();
        let mut r = Run::default();
        r.apply(&p, &Event::LevelUp { name: "Testheld".into(), class: "Hexe".into(), level: 5 }, 0, false);
        r.apply(&p, &Event::Death { name: "Testheld".into() }, 0, false);
        assert_eq!(r.deaths, 0, "catching up on the old log counts nothing");
        r.apply(&p, &Event::Death { name: "Testheld".into() }, 0, true);
        r.apply(&p, &Event::Death { name: "Mitspieler".into() }, 0, true);
        assert_eq!(r.deaths, 1);
    }

    #[test]
    fn a_party_members_level_up_changes_nothing_and_a_new_character_takes_over() {
        let p = Patterns::default_set();
        let mut r = Run::default();
        let lvl = |n: &str, l: u32| Event::LevelUp { name: n.into(), class: "Hexe".into(), level: l };
        r.apply(&p, &lvl("Testheld", 10), 0, false);
        r.apply(&p, &area("G2_1", 16), 0, false);
        r.start_or_pause(1_000);
        r.apply(&p, &lvl("Mitspieler", 3), 5_000, true);
        assert_eq!(r.character.as_deref(), Some("Testheld"), "a party member levels: still you");
        assert_eq!(r.level, 10);
        // You make a new character: its first area, then its level 2.
        r.apply(&p, &area("G1_1", 1), 60_000, true);
        r.apply(&p, &lvl("Neuling", 2), 120_000, true);
        assert_eq!(r.character.as_deref(), Some("Neuling"));
        assert_eq!(r.started_at, Some(60_000), "the new run started at its first area");
        assert_eq!(r.act, 1);
        assert!(r.splits.is_empty());
    }

    #[test]
    fn pause_stops_the_clock_and_reset_starts_over() {
        let mut r = Run::default();
        r.start_or_pause(1_000);
        r.start_or_pause(11_000); // pause at 10 s
        assert_eq!(r.elapsed(50_000), 10_000);
        r.start_or_pause(60_000); // resume
        assert_eq!(r.elapsed(65_000), 15_000);
        r.act = 1;
        r.split_now(65_000);
        assert_eq!(r.splits, vec![Split { act: 1, at: 15_000 }]);
        r.reset();
        assert_eq!(r.elapsed(70_000), 0);
        assert!(r.splits.is_empty());
    }

    /// A real Client.txt replayed as if live (private, never in the repo):
    /// `A2_POE2_CLIENT_TXT=<copy> cargo test --features desktop --lib
    /// replay_a_real_client_txt -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn replay_a_real_client_txt() {
        let Ok(path) = std::env::var("A2_POE2_CLIENT_TXT") else { return };
        let text = String::from_utf8_lossy(&std::fs::read(path).unwrap()).into_owned();
        let p = Patterns::default_set();
        let mut r = Run::default();
        let (mut areas, mut levels, mut deaths_all) = (0, 0, 0);
        for (i, line) in text.lines().enumerate() {
            let Some(e) = super::super::parser::parse_line(&p, line) else { continue };
            match &e {
                Event::Area { .. } => areas += 1,
                Event::LevelUp { .. } => levels += 1,
                Event::Death { .. } => deaths_all += 1,
                _ => {}
            }
            // One second a line, as a clock for the splits.
            r.apply(&p, &e, i as i64 * 1_000, true);
        }
        println!(
            "areas {areas}, level ups {levels}, deaths (everyone) {deaths_all}; run: {:?} {:?} level {} act {} deaths {} splits {:?}",
            r.character, r.class, r.level, r.act, r.deaths, r.splits
        );
        assert!(areas > 0 && levels > 0);
    }

    #[test]
    fn the_best_split_is_kept() {
        let mut best = Best::default();
        let mut r = Run::default();
        r.splits = vec![Split { act: 1, at: 1_800_000 }];
        assert!(best.note(&r));
        r.splits = vec![Split { act: 1, at: 2_000_000 }];
        assert!(!best.note(&r));
        assert_eq!(best.splits[&1], 1_800_000);
    }
}
