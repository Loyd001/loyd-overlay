//! A campaign run, as the log tells it: the act you are in, the time you split
//! each act at, your level and how often you died. Kept on disk, so a restart
//! of the overlay mid-run loses nothing.
//!
//! Time is play time: it runs only while the run is not paused, the game
//! runs and the log moves. A gap of more than `AFK_MS` between two log
//! lines (away from the keyboard) or the game closed counts nothing
//! (`touch`, `idle`). The times come from the log's own timestamps.
//!
//! Splits: an act is done when you first enter an area of a later act
//! (going back to an earlier town is no split). The timer starts by itself
//! when a new character enters the first area (`start` in the patterns), or
//! by hotkey; pause, manual split and reset are hotkeys too.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::parser::{Event, Patterns};

/// A cruel act's number in `Run::act` and the splits: its act plus this, so
/// it comes after every normal act.
pub const CRUEL: u32 = 10;

/// Longer than this without a log line: away, the time stands.
pub const AFK_MS: i64 = 10 * 60_000;

/// 2.1.51b (TEST-51: the clock ran on in town after a short trip): a town visit counts at most this long
/// (buying and selling are part of the run, a long stay – a test, a chat, away – is not); the hideout not at all.
pub const TOWN_MS: i64 = 3 * 60_000;

/// No act of the campaign is done faster than this: a shorter time is a
/// measuring error, never a best time (TEST-4: "Bestzeit 0:04").
pub const MIN_ACT_MS: i64 = 5 * 60_000;

/// The best times' format; older ones (measured with the old clock) are
/// dropped once.
pub const BEST_VERSION: u32 = 2;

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
    /// 2.1.51: the last town or hideout – the game logs you in there (who plays, after a character switch).
    pub town: Option<String>,
    pub deaths: u32,
    /// Wall clock (unix ms) the run started; None before the start.
    pub started_at: Option<i64>,
    /// Wall clock the pause began, while paused.
    pub paused_at: Option<i64>,
    /// Time spent paused so far, ms.
    pub paused_total: i64,
    pub splits: Vec<Split>,
    /// Play time counted so far, ms (`touch`).
    pub active_ms: i64,
    /// The last moment counted (a log line); None while paused, the game
    /// closed, or before the start.
    pub last_at: Option<i64>,
    /// Per act, the play time into the act at which each area was first
    /// entered: "at this point" for the best time.
    pub act_areas: BTreeMap<u32, BTreeMap<String, i64>>,
    /// The first act measured whole with this clock (a run carried over from
    /// the old clock, or begun mid-act: the acts before do not count).
    pub measured_from: u32,
    /// When the clock started by itself for a character already under way
    /// (unix ms): the act it was in is shown "measured since …".
    pub measured_since: Option<i64>,
    /// A new character's first area was just generated: the next level up
    /// of another name is the new character, not a party member.
    #[serde(skip)]
    pub fresh_at: Option<i64>,
    /// 2.1.51b: when the area now was entered (live) – a town or hideout visit counts only so long (`TOWN_MS`).
    pub area_at: Option<i64>,
    /// 2.3.1 (#45): the log has not named this character since the login or the pick: how it stood before (who.rs).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claim: Option<Box<super::who::Claim>>,
    /// 2.3.1: when the player said that this one plays.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said_at: Option<i64>,
    /// 2.3.1: the name was typed by hand („Anderer Charakter“) and the log has not said it yet.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub typed: bool,
}

impl Run {
    /// Play time at `now`, ms: what was counted, plus the time since the
    /// last log line while that is not longer than `AFK_MS`.
    pub fn elapsed(&self, now: i64) -> i64 {
        if self.started_at.is_none() {
            return 0;
        }
        let live = match (self.running(), self.last_at) {
            (true, Some(l)) if (0..=AFK_MS).contains(&(now - l)) => (self.cap().map_or(now, |c| now.min(c)) - l).max(0),
            _ => 0,
        };
        self.active_ms + live
    }

    /// 2.1.51b: the moment after which nothing counts in this area: a town after `TOWN_MS`, a hideout at
    /// once; None elsewhere.
    pub fn cap(&self) -> Option<i64> {
        let id = self.area_id.as_deref()?.to_ascii_lowercase();
        if !super::is_town_id(&id) {
            return None;
        }
        // 2.1.51c (TEST-51b: the clock ran on for 30 minutes in the caravan): in a town with the moment
        // it was entered unknown (a run saved before 2.1.51b), nothing counts – never everything.
        let at = self.area_at.unwrap_or(i64::MIN / 2);
        if id.contains("hideout") {
            Some(at)
        } else if super::is_town_id(&id) {
            Some(at + TOWN_MS)
        } else {
            None
        }
    }

    /// Something happened at `at` (a log line): the time since the last one
    /// counts, unless it was longer than `AFK_MS`.
    pub fn touch(&mut self, at: i64) {
        if !self.running() {
            return;
        }
        if let Some(l) = self.last_at {
            let gap = at - l;
            if (0..=AFK_MS).contains(&gap) {
                self.active_ms += (self.cap().map_or(at, |c| at.min(c)) - l).max(0);
            } else if gap < 0 {
                return;
            }
        }
        self.last_at = Some(at);
    }

    /// The game closed: nothing counts until it moves again.
    pub fn idle(&mut self) {
        self.last_at = None;
    }

    /// Play time in the current act so far.
    pub fn act_elapsed(&self, now: i64) -> i64 {
        self.elapsed(now) - self.splits.last().map_or(0, |s| s.at)
    }

    /// The finished acts whose time can be a best time: measured whole, from
    /// a real act change or "Akt fertig", and not impossibly short.
    pub fn valid_act_times(&self) -> Vec<(u32, i64)> {
        self.act_times().into_iter().filter(|&(act, ms)| act >= self.measured_from && ms >= MIN_ACT_MS).collect()
    }

    /// Each finished act's own time (not the run's time at its end).
    pub fn act_times(&self) -> Vec<(u32, i64)> {
        let mut before = 0;
        self.splits
            .iter()
            .map(|s| {
                let t = s.at - before;
                before = s.at;
                (s.act, t)
            })
            .collect()
    }

    pub fn running(&self) -> bool {
        self.started_at.is_some() && self.paused_at.is_none()
    }

    pub fn start_or_pause(&mut self, now: i64) {
        match (self.started_at, self.paused_at) {
            (None, _) => {
                self.started_at = Some(now);
                self.last_at = Some(now);
            }
            (Some(_), None) => {
                self.touch(now);
                self.paused_at = Some(now);
                self.last_at = None;
            }
            (Some(_), Some(p)) => {
                self.paused_total += now - p;
                self.paused_at = None;
                self.last_at = Some(now);
            }
        }
    }

    /// The hotkey: the current act is done now.
    pub fn split_now(&mut self, now: i64) {
        if self.started_at.is_none() {
            return;
        }
        self.touch(now);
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
        self.active_ms = 0;
        self.last_at = None;
        self.act_areas.clear();
        self.measured_from = 0;
        self.measured_since = None;
        self.claim = None;
    }

    /// Playing (a live log line) with the clock not started: it starts now,
    /// for a character already under way too (TEST-4: "Bereit" and a Start
    /// click nobody understood). The act it is in was not measured whole: not
    /// a best time. A new character's first area starts it whole instead.
    pub fn auto_start(&mut self, now: i64) {
        if self.started_at.is_some() {
            return;
        }
        self.started_at = Some(now);
        self.last_at = Some(now);
        self.measured_since = Some(now);
        // The act it is in counts from the next one on; not known yet: from
        // the first act entered by an act change (`apply`).
        self.measured_from = if self.act > 0 { self.act + 1 } else { u32::MAX };
    }

    /// The act now is measured only in part (the clock started in it).
    pub fn act_partial(&self) -> bool {
        self.started_at.is_some() && self.act < self.measured_from
    }

    /// One event from the log. `live` is false while the overlay catches up
    /// on the log written before it started: then it only learns who and
    /// where you are, it counts nothing. Returns whether anything changed.
    pub fn apply(&mut self, patterns: &Patterns, event: &Event, now: i64, live: bool) -> bool {
        let before = self.clone();
        if live {
            // 2.1.51b (TEST-51: a short trip from the caravan started it): only a fight area starts the
            // clock by itself – never a town, a hideout or a line from somewhere else.
            if matches!(event, Event::Area { id, .. } if !super::is_town_id(id)) {
                self.auto_start(now);
            }
            self.touch(now);
        }
        match event {
            Event::Area { id, level } => {
                if super::is_town_id(id) {
                    self.town = Some(id.clone());
                }
                // 2.1.51c (TEST-51b): read back at the start too (`now` is the start then) – only live left
                // it empty after every start of the app, and a town counted without end.
                self.area_at = Some(now);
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
                    self.last_at = Some(now);
                }
                if let Some((act, cruel)) = patterns.act_of(id) {
                    // Cruel acts count on after the normal ones (`CRUEL`).
                    let n = if cruel { act + CRUEL } else { act };
                    if n > self.act {
                        let done = self.act;
                        if self.measured_from == u32::MAX {
                            // Started with the act unknown: the act just
                            // learned (none before) is in part, one entered by
                            // an act change is whole.
                            self.measured_from = if done == 0 { n + 1 } else { n };
                        }
                        if live && done > 0 && self.running() && !self.splits.iter().any(|s| s.act == done) {
                            self.splits.push(Split { act: done, at: self.elapsed(now) });
                        }
                        self.act = n;
                        self.cruel = cruel;
                    }
                }
                // Where in the act this area was first reached.
                if live && self.running() && self.act > 0 {
                    let into = self.act_elapsed(now);
                    self.act_areas.entry(self.act).or_default().entry(id.clone()).or_insert(into);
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
                            self.last_at = self.fresh_at;
                            self.touch(now);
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
            // 2.1.37b: at the character selection nothing counts.
            Event::CharSelect => self.idle(),
            // 2.2.0: passive points – not the clock's business (mod.rs `passive_seen`).
            Event::Passive { .. } => {}
        }
        *self != before
    }
}

/// The best times, over every run of every own character: each act's own
/// play time (with where in it each area was reached), the run's time at
/// each act's end (`splits`), and the whole campaign.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Best {
    pub version: u32,
    pub splits: BTreeMap<u32, i64>,
    pub acts: BTreeMap<u32, ActBest>,
    pub campaign: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ActBest {
    pub ms: i64,
    pub character: Option<String>,
    pub areas: BTreeMap<String, i64>,
}

/// An act just done, for the note on the card and the picture to share.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActDone {
    pub act: u32,
    pub ms: i64,
    /// The best before this one (None: the first time this act was done).
    pub best_before: Option<i64>,
    pub new_best: bool,
    /// The last act: the campaign's time too.
    pub campaign_ms: Option<i64>,
    pub campaign_new_best: bool,
}

impl Best {
    /// Keep a run's times where they beat the best so far.
    pub fn note(&mut self, run: &Run) -> bool {
        let mut changed = false;
        let whole = run.measured_from <= 1 && run.valid_act_times().len() == run.splits.len();
        for s in run.splits.iter().filter(|_| whole) {
            let best = self.splits.entry(s.act).or_insert(i64::MAX);
            if s.at < *best {
                *best = s.at;
                changed = true;
            }
        }
        for (act, ms) in run.valid_act_times() {
            let better = self.acts.get(&act).is_none_or(|b| ms < b.ms);
            if better {
                self.acts.insert(act, ActBest {
                    ms,
                    character: run.character.clone(),
                    areas: run.act_areas.get(&act).cloned().unwrap_or_default(),
                });
                changed = true;
            }
        }
        changed
    }

    /// The act `act` was just done in `run` (before `note` took it).
    pub fn done(&self, run: &Run, act: u32, last_act: u32) -> Option<ActDone> {
        let ms = run.valid_act_times().into_iter().find(|(a, _)| *a == act)?.1;
        let best_before = self.acts.get(&act).map(|b| b.ms);
        // The campaign's time only when every act was measured whole
        // (TEST-7: a part measured must never look like a whole time).
        let whole = run.measured_from <= 1 && run.valid_act_times().len() == run.splits.len();
        let campaign_ms = (act == last_act && whole).then(|| run.splits.iter().find(|s| s.act == act).map(|s| s.at)).flatten();
        Some(ActDone {
            act,
            ms,
            best_before,
            new_best: best_before.is_some_and(|b| ms < b),
            campaign_ms,
            campaign_new_best: campaign_ms.is_some_and(|c| self.campaign.is_some_and(|b| c < b)),
        })
    }

    /// The campaign done in `ms`: kept when faster.
    pub fn note_campaign(&mut self, ms: i64) -> bool {
        let better = self.campaign.is_none_or(|b| ms < b);
        if better {
            self.campaign = Some(ms);
        }
        better
    }

    /// "At this point": how far ahead (negative) or behind the best run of
    /// `act` you are, where you entered `area` (the best run passed it
    /// too); else, once past the best act's whole time, by how much.
    pub fn delta(&self, act: u32, area: Option<&str>, entered_at: Option<i64>, act_now: i64) -> Option<i64> {
        let b = self.acts.get(&act)?;
        if let (Some(area), Some(at)) = (area, entered_at) {
            if let Some(best_at) = b.areas.get(area) {
                return Some(at - best_at);
            }
        }
        (act_now > b.ms).then(|| act_now - b.ms)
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
        r.apply(&p, &area("G1_3", 15), 600_000, true);
        r.apply(&p, &area("G1_2", 16), 1_200_000, true);
        r.apply(&p, &area("G1_4", 15), 1_500_000, true);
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
        r.touch(11_000);
        r.start_or_pause(11_000); // pause at 10 s
        assert_eq!(r.elapsed(50_000), 10_000);
        r.start_or_pause(60_000); // resume
        r.touch(65_000);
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

    /// TEST-4: paused, game closed or more than 10 minutes without a log
    /// line: the clock stands.
    #[test]
    fn only_play_time_counts() {
        let p = Patterns::default_set();
        let mut r = Run::default();
        r.apply(&p, &area("G1_1", 1), 0, true);
        r.touch(5 * 60_000);
        assert_eq!(r.elapsed(6 * 60_000), 6 * 60_000, "live between lines");
        // 30 minutes away: nothing more counts.
        assert_eq!(r.elapsed(40 * 60_000), 5 * 60_000, "away: stands at the last line");
        r.touch(40 * 60_000);
        assert_eq!(r.active_ms, 5 * 60_000, "the gap is not counted");
        r.touch(41 * 60_000);
        assert_eq!(r.active_ms, 6 * 60_000);
        // The game closed for 5 minutes: not counted either.
        r.idle();
        r.touch(46 * 60_000);
        assert_eq!(r.active_ms, 6 * 60_000);
        r.touch(47 * 60_000);
        assert_eq!(r.active_ms, 7 * 60_000);
        // Paused: nothing counts until resumed.
        r.start_or_pause(47 * 60_000);
        r.touch(48 * 60_000);
        assert_eq!(r.elapsed(55 * 60_000), 7 * 60_000);
        r.start_or_pause(55 * 60_000);
        r.touch(56 * 60_000);
        assert_eq!(r.elapsed(56 * 60_000), 8 * 60_000);
    }

    /// Best per act over all own characters, compared "at this point", and
    /// what the card says when an act is done.
    #[test]
    fn best_times_per_act_and_at_this_point() {
        let p = Patterns::default_set();
        let lvl = |n: &str| Event::LevelUp { name: n.into(), class: "Hexe".into(), level: 2 };
        let mut best = Best::default();
        // First character: act 1 in 30 min, reaching G1_2 at 10 min.
        let mut a = Run::default();
        a.apply(&p, &area("G1_1", 1), 0, true);
        a.apply(&p, &lvl("Erste"), 60_000, true);
        for m in [5, 10, 15, 20, 25] {
            a.apply(&p, &area(if m == 10 { "G1_2" } else { "G1_3" }, 2), m * 60_000, true);
        }
        a.apply(&p, &area("G2_1", 16), 30 * 60_000, true);
        let d = best.done(&a, 1, 6).unwrap();
        assert_eq!((d.ms, d.best_before, d.new_best), (30 * 60_000, None, false), "first time: no best yet");
        assert!(best.note(&a));
        assert_eq!(best.acts[&1].areas["G1_2"], 10 * 60_000);
        // Second character, behind at G1_2 by 2 minutes, done 8 minutes faster.
        let mut b = Run::default();
        b.apply(&p, &area("G1_1", 1), 0, true);
        b.apply(&p, &lvl("Zweite"), 60_000, true);
        b.apply(&p, &area("G1_3", 2), 6 * 60_000, true);
        b.apply(&p, &area("G1_2", 2), 12 * 60_000, true);
        let at = b.act_areas[&1]["G1_2"];
        assert_eq!(best.delta(1, Some("G1_2"), Some(at), b.act_elapsed(12 * 60_000)), Some(2 * 60_000), "+2 min here");
        b.apply(&p, &area("G1_3", 2), 17 * 60_000, true);
        b.apply(&p, &area("G2_1", 16), 22 * 60_000, true);
        let d = best.done(&b, 1, 6).unwrap();
        assert_eq!(d.best_before, Some(30 * 60_000));
        assert!(d.new_best && d.ms == 22 * 60_000);
        best.note(&b);
        assert_eq!(best.acts[&1].character.as_deref(), Some("Zweite"), "fastest over all characters");
        assert_eq!(best.done(&b, 1, 1).unwrap().campaign_ms, Some(22 * 60_000), "the last act: the campaign's time");
    }

    /// TEST-4: "Bestzeit 0:04". Impossible times, acts not measured whole
    /// and old best times never count.
    #[test]
    fn no_impossible_best_times() {
        let mut best = Best::default();
        let mut r = Run::default();
        r.character = Some("Loydd".into());
        r.splits = vec![Split { act: 1, at: 4_166 }];
        assert!(!best.note(&r) && best.acts.is_empty(), "4 s for act 1: never a best time");
        assert!(best.done(&r, 1, 6).is_none());
        r.splits = vec![Split { act: 1, at: 20 * 60_000 }, Split { act: 2, at: 50 * 60_000 }];
        r.measured_from = 2;
        best.note(&r);
        assert!(!best.acts.contains_key(&1), "act 1 not measured whole (carried over from the old clock)");
        assert_eq!(best.acts[&2].ms, 30 * 60_000);
        assert!(best.splits.is_empty(), "a run's times at the act ends only from a whole run");
        // TEST-7: the last act done in a run measured in part: its own time
        // is whole, the campaign's is not (never large on the picture).
        let d = best.done(&r, 2, 2).unwrap();
        assert_eq!((d.ms, d.campaign_ms), (30 * 60_000, None));
    }

    /// TEST-4: a character already under way: the clock starts by itself
    /// with the next log line; the act it is in is "in part", the next whole.
    #[test]
    fn the_clock_starts_by_itself_for_a_character_under_way() {
        let p = Patterns::default_set();
        let mut r = Run::default();
        r.apply(&p, &Event::LevelUp { name: "Loydd".into(), class: "Hexe".into(), level: 16 }, 0, false);
        r.apply(&p, &area("G2_3", 18), 0, false);
        assert!(r.started_at.is_none(), "the old log starts nothing");
        r.apply(&p, &area("G2_4", 19), 60_000, true);
        assert_eq!(r.started_at, Some(60_000), "started by playing, no click");
        assert!(r.act_partial() && r.measured_since == Some(60_000));
        r.apply(&p, &area("G2_town", 19), 5 * 60_000, true);
        r.apply(&p, &area("G3_1", 30), 9 * 60_000, true);
        assert!(!r.act_partial(), "act 3 measured whole");
        assert!(r.valid_act_times().is_empty(), "act 2 (in part) is no best time");
        // Act unknown at the start: the first act learned is in part.
        let mut u = Run::default();
        u.apply(&p, &Event::LevelUp { name: "X".into(), class: "Hexe".into(), level: 20 }, 0, true);
        assert!(u.started_at.is_none(), "2.1.51b: a level up alone starts nothing");
        u.apply(&p, &area("G3_2", 30), 60_000, true);
        assert_eq!(u.measured_from, 4);
        assert!(u.act_partial());
    }

    /// 2.1.51b (TEST-51: Loyd ported from the caravan and back for a test – the clock started and ran on in
    /// town): only a fight area starts it; a town visit counts at most `TOWN_MS`, the hideout not at all.
    #[test]
    fn a_trip_to_town_does_not_spoil_the_times() {
        let p = Patterns::default_set();
        let mut r = Run::default();
        r.apply(&p, &Event::LevelUp { name: "Loydd".into(), class: "Hexe".into(), level: 28 }, 0, false);
        r.apply(&p, &area("G2_town", 28), 0, false);
        r.apply(&p, &area("HideoutFelled", 28), 60_000, true);
        r.apply(&p, &area("G2_town", 28), 120_000, true);
        assert!(r.started_at.is_none(), "town and hideout start nothing");
        r.apply(&p, &area("G2_6", 30), 200_000, true);
        assert_eq!(r.started_at, Some(200_000), "a fight area starts it");
        r.touch(260_000);
        r.apply(&p, &area("G2_town", 30), 300_000, true);
        assert_eq!(r.elapsed(300_000), 100_000);
        // Ten minutes in town (lines all the while): only three count.
        for m in 1..=9 {
            r.touch(300_000 + m * 60_000);
        }
        assert_eq!(r.elapsed(300_000 + 10 * 60_000), 100_000 + TOWN_MS, "town: at most three minutes");
        // The hideout: nothing.
        r.apply(&p, &area("HideoutFelled", 30), 900_000, true);
        r.touch(1_000_000);
        assert_eq!(r.elapsed(1_100_000), 100_000 + TOWN_MS);
        // Back in a fight area: counts again.
        r.apply(&p, &area("G2_7", 31), 1_100_000, true);
        assert_eq!(r.elapsed(1_160_000), 100_000 + TOWN_MS + 60_000);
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
