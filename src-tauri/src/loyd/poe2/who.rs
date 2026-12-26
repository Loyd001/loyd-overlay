//! 2.3.1 (report #45, 2.3.0: „Bei ‚Wer spielt gerade‘ zeigt es am Anfang den falschen Char, wenn ich den wechsle, bleibt
//! es hängen und steht Pause permanent“): who plays, when the log does not say it. The log names nobody at the login;
//! only a level up or a death does. So:
//! - A character picked by hand is the one playing: its clock runs at once in a fight area, else from the next one on
//!   (before, only its next level up let it run – hours at a high level).
//! - Until the log names somebody, everything counted is only a `Claim`: the run as it was before. Another own
//!   character's level up or death (or another pick, without a login in between) takes it back – the time and the ticks
//!   go to the one who really played. So no time of another character ever stays on a clock (TEST-29).
//! - Two characters that may both be the one logged in: asked („Wer spielt gerade?“), never silently the old one.
//! - A character whose clock was paused by hand: „Pausiert – weiter?“, never paused unnoticed.
//!
//! Part of loyd-overlay. Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{Poe2, is_town_id, parser::Event, run::Run};

/// In a fight area the questions show only this long after entering it; in town and in the hideout until answered.
pub const ASK_MS: i64 = 20_000;
/// Names on one page of the question (with „▸“ for the next ones).
pub const PAGE: usize = 2;

/// Nobody said in the log yet that this character plays: its run, its way and its ticks from before.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Claim {
    /// Since when (the log's time).
    pub at: i64,
    pub run: Run,
    pub furthest: Option<usize>,
    pub ticks: BTreeSet<String>,
}

/// The two questions over the game.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Who {
    /// „Wer spielt gerade?“: the log leaves it open.
    pub ask: bool,
    /// × on it: quiet until the next login (the name stays marked as open).
    pub closed: bool,
    /// The page of names shown.
    pub page: usize,
    /// „Pausiert – weiter?“
    pub paused: bool,
}

/// What was kept before the log was read back at the start.
#[derive(Debug, Clone, Default)]
pub struct Before {
    who: Option<String>,
    said_at: Option<i64>,
    claim: Option<Box<Claim>>,
}

pub fn fits(r: &Run, area: &str) -> bool {
    r.area_id.as_deref() == Some(area) || r.town.as_deref() == Some(area)
}

/// Does the first area after the login leave open who plays? (Asked before `who_logged_in` switches.)
pub fn unsure(now: &Run, others: &BTreeMap<String, Run>, area: &str) -> bool {
    let there = others.values().filter(|r| fits(r, area)).count();
    if now.area_id.is_none() && now.town.is_none() {
        return !others.is_empty();
    }
    if fits(now, area) { there > 0 } else { there != 1 }
}

fn t3<'a>(lang: &str, de: &'a str, en: &'a str, fr: &'a str) -> &'a str {
    match lang {
        "en" => en,
        "fr" => fr,
        _ => de,
    }
}

pub fn ask_words(lang: &str) -> (&'static str, &'static str) {
    (t3(lang, "Wer spielt gerade?", "Who is playing now?", "Qui joue maintenant ?"), t3(lang, "+ Neuer", "+ New", "+ Nouveau"))
}

pub fn paused_words(lang: &str, who: &str) -> (String, [&'static str; 2]) {
    let who = if who.is_empty() { String::new() } else { format!("{who}: ") };
    (
        format!("⏸ {who}{}", t3(lang, "Zeit pausiert – weiter?", "time paused – go on?", "temps en pause – reprendre ?")),
        [t3(lang, "Weiter", "Go on", "Reprendre"), t3(lang, "Pausiert lassen", "Keep paused", "Laisser en pause")],
    )
}

impl Poe2 {
    fn save_others(&self) {
        if let Ok(text) = serde_json::to_string_pretty(&self.x.others) {
            let _ = crate::atomic_file::write(&self.file(super::OTHERS), text.as_bytes());
        }
    }

    /// From here on nothing is certain: how the character shown stands now is kept.
    pub fn claim_start(&mut self, at: i64) {
        if self.run.claim.is_some() {
            return;
        }
        let who = self.run.character.clone().unwrap_or_default();
        let run = self.run.clone();
        self.run.claim = Some(Box::new(Claim { at, run, furthest: self.x.furthest.get(&who).copied(), ticks: self.progress.0.get(&who).cloned().unwrap_or_default() }));
    }

    /// Another character plays and nobody logged in since the claim: it did all along. The one shown gets back its run,
    /// its way and its ticks as they were; the time and the ticks since then are the other one's.
    pub fn change_to(&mut self, to: Option<&str>, at: i64) {
        let old = self.run.character.clone();
        let claim = self.run.claim.take();
        let (mut ms, mut ticks) = (0, BTreeSet::new());
        if let Some(c) = claim.as_ref() {
            if !self.x.unconfirmed {
                self.run.touch(at);
            }
            ms = (self.run.active_ms - c.run.active_ms).max(0);
            // Without a name the ticks go over in `switch_to`.
            if let Some(name) = &old {
                if let Some(now) = self.progress.0.get_mut(name) {
                    ticks = now.difference(&c.ticks).cloned().collect();
                    now.retain(|t| !ticks.contains(t));
                }
                match c.furthest {
                    Some(f) => self.x.furthest.insert(name.clone(), f),
                    None => self.x.furthest.remove(name),
                };
            }
        }
        // Where the other one stood last: `switch_to` gives it the place now – taken back, it stands there again.
        let place = |r: &Run| (r.area_id.clone(), r.area_name.clone(), r.area_level, r.area_at);
        let stood = to.and_then(|n| self.x.others.get(n)).map(place);
        self.switch_to(to);
        if let (Some(c), Some(name)) = (claim, old) {
            let mut r = c.run;
            r.idle();
            self.x.others.insert(name, r);
            self.save_others();
            crate::loyd::diag::line(&format!("poe2: {} s and {} ticks given to the one who played", ms / 1000, ticks.len()));
        }
        self.claim_start(at);
        if let (Some(c), Some(p)) = (self.run.claim.as_mut(), stood) {
            (c.run.area_id, c.run.area_name, c.run.area_level, c.run.area_at) = p;
        }
        if ms > 0 {
            self.run.auto_start(at);
            if self.run.running() {
                self.run.active_ms += ms;
            }
        }
        if !ticks.is_empty() {
            self.progress.0.entry(to.unwrap_or("").to_string()).or_default().extend(ticks);
            self.save_progress();
        }
    }

    /// The log named the character shown: certain.
    pub fn who_known(&mut self) {
        self.x.unconfirmed = false;
        self.run.claim = None;
        self.x.who = Who { paused: self.x.who.paused, ..Who::default() };
    }

    /// Logged in: whether it is certain who (`open`: not), and a clock paused by hand.
    pub fn who_login(&mut self, open: bool, at: i64, live: bool) {
        self.x.unconfirmed = false;
        self.x.who = Who { ask: open, paused: self.run.paused_at.is_some(), ..Who::default() };
        if live {
            self.claim_start(at);
        }
    }

    /// Picked by hand („Wer spielt gerade?“; None: a new character): it plays.
    pub fn pick_char(&mut self, to: Option<&str>, now: i64) {
        if to.is_some_and(|n| !self.own_characters().iter().any(|c| c == n)) {
            return;
        }
        if to.is_none() || self.run.character.as_deref() != to {
            self.change_to(to, now);
            self.x.unconfirmed = true;
        }
        self.run.said_at = Some(now);
        // The next area is no login to guess about any more.
        self.x.after_select = false;
        self.x.who = Who { paused: self.run.paused_at.is_some(), ..Who::default() };
        // In a fight area already: at once.
        if !self.x.in_menu && self.run.area_id.as_deref().is_some_and(|a| !is_town_id(a)) {
            self.x.unconfirmed = false;
            self.run.auto_start(now);
            self.run.touch(now);
        }
        self.dirty = true;
    }

    /// „Weiter“: the clock paused by hand runs again.
    pub fn who_go_on(&mut self, now: i64) {
        if self.run.paused_at.is_some() {
            self.run.start_or_pause(now);
            // It counts from the moment it plays (`touch`), like after every switch.
            if self.x.unconfirmed {
                self.run.idle();
            }
        }
        self.x.who.paused = false;
        self.dirty = true;
    }

    /// Before the log is read back at the start of the app.
    pub fn who_before(&mut self) -> Before {
        Before { who: self.run.character.clone(), said_at: self.run.said_at, claim: self.run.claim.take() }
    }

    /// After it: what the player said still holds when nobody logged in since and the log names nobody else; and the
    /// question again when it is still open. `events`: the log read back, each with its time (0: unknown).
    pub fn who_after(&mut self, before: Before, events: &[(i64, Event)], now: i64) {
        let login = events.iter().rev().find(|(_, e)| matches!(e, Event::CharSelect)).map_or(0, |(t, _)| *t);
        let own: Vec<String> = self.own_characters().into_iter().filter(|c| !self.x.joined.contains(c)).collect();
        let named_since = |from: i64| {
            events.iter().rev().take_while(|(t, _)| *t == 0 || *t > from).find_map(|(t, e)| match e {
                Event::LevelUp { name, .. } | Event::Death { name } if *t > from && own.contains(name) => Some(name.clone()),
                _ => None,
            })
        };
        if let Some(at) = before.said_at.filter(|at| *at >= login && named_since(*at).is_none()) {
            if self.run.character != before.who {
                self.switch_to(before.who.as_deref());
            }
            self.run.said_at = Some(at);
            self.x.who.ask = false;
        }
        if let Some(c) = before.claim.filter(|c| c.at >= login) {
            match named_since(c.at) {
                // Another one played: its time since then was never this one's.
                Some(n) if Some(&n) != before.who.as_ref() => {
                    if let Some(old) = before.who.as_ref() {
                        let mut r = c.run;
                        r.idle();
                        self.x.others.insert(old.clone(), r);
                        self.save_others();
                    }
                }
                Some(_) => {}
                None if self.run.character == before.who => self.run.claim = Some(c),
                None => {}
            }
        }
        if self.x.who.ask {
            self.claim_start(now);
        }
        self.x.who.paused = self.run.paused_at.is_some();
        self.dirty = true;
    }

    /// The names to choose from: those that may stand here first, then the one entered last.
    pub fn who_names(&self) -> Vec<(String, u32)> {
        let area = self.run.area_id.clone().unwrap_or_default();
        let mut v: Vec<(bool, i64, String, u32)> = self
            .own_characters()
            .into_iter()
            .map(|n| {
                let r = if self.run.character.as_deref() == Some(n.as_str()) { Some(&self.run) } else { self.x.others.get(&n) };
                (!r.is_some_and(|r| fits(r, &area)), -r.and_then(|r| r.area_at).unwrap_or(0), n, r.map_or(0, |r| r.level))
            })
            .collect();
        v.sort();
        v.into_iter().map(|(_, _, n, l)| (n, l)).collect()
    }

    /// Which question shows over the game now: "who" or "paused".
    pub fn who_note(&self, now: i64) -> Option<&'static str> {
        let area = self.run.area_id.as_deref()?;
        if self.x.in_menu || !(is_town_id(area) || self.run.area_at.is_some_and(|t| now - t < ASK_MS)) {
            return None;
        }
        if self.x.who.ask && !self.x.who.closed {
            return Some("who");
        }
        // In the endgame the campaign's clock is no question any more.
        let endgame = self.x.maps.any(self.run.character.as_deref().unwrap_or(""));
        (self.x.who.paused && self.run.paused_at.is_some() && !endgame).then_some("paused")
    }

    /// „Wer spielt gerade?“ with the names of this page.
    pub fn who_json(&self, lang: &str) -> serde_json::Value {
        let (text, new) = ask_words(lang);
        let mut all: Vec<serde_json::Value> = self.who_names().into_iter().map(|(n, l)| json!({ "t": if l > 0 { format!("{n} · {l}") } else { n.clone() }, "op": "pick", "n": n })).collect();
        all.push(json!({ "t": new, "op": "new" }));
        if all.len() > PAGE + 1 {
            let pages = all.len().div_ceil(PAGE);
            let p = self.x.who.page % pages;
            all = all.into_iter().skip(p * PAGE).take(PAGE).collect();
            all.push(json!({ "t": "▸", "op": "more" }));
        }
        json!({ "text": text, "left": ASK_MS, "kind": "who", "x": true, "buttons": all, "page": self.x.who.page })
    }

    pub fn paused_json(&self, lang: &str) -> serde_json::Value {
        let (text, b) = paused_words(lang, self.run.character.as_deref().unwrap_or(""));
        json!({ "text": text, "left": ASK_MS, "kind": "paused", "buttons": [{ "t": b[0], "op": "goon" }, { "t": b[1], "op": "keep" }] })
    }

    /// A press on one of the two questions.
    pub fn who_do(&mut self, op: &str, name: &str, now: i64) {
        match op {
            "pick" => self.pick_char(Some(name), now),
            "new" => self.pick_char(None, now),
            "more" => self.x.who.page += 1,
            "goon" => self.who_go_on(now),
            "keep" => self.x.who.paused = false,
            _ => self.x.who.closed = true,
        }
        self.changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;

    fn lv(name: &str, level: u32) -> Event {
        Event::LevelUp { name: name.into(), class: "Hexe".into(), level }
    }
    fn area(id: &str, level: u32) -> Event {
        Event::Area { id: id.into(), level }
    }

    /// „Alte“ (act 4) and „Neue“ (act 1), both known; „Neue“ named by the log and playing in act 1.
    fn two(dir: &str) -> Poe2 {
        let mut p = Poe2::for_test();
        p.dir = std::env::temp_dir().join(format!("loyd-who-{dir}-{}", std::process::id()));
        std::fs::create_dir_all(&p.dir).unwrap();
        p.apply_event(&lv("Alte", 60), 1_000, true);
        p.apply_event(&area("G4_town", 50), 2_000, true);
        p.apply_event(&area("G4_3", 50), 3_000, true);
        p.apply_event(&area("G4_3", 50), 3_000 + 5 * MIN, true);
        p.apply_event(&Event::CharSelect, 3_000 + 5 * MIN, true);
        p.apply_event(&area("G1_1", 1), 10 * MIN, true);
        p.apply_event(&lv("Neue", 2), 11 * MIN, true);
        p.apply_event(&area("G1_town", 15), 12 * MIN, true);
        assert_eq!(p.run.character.as_deref(), Some("Neue"));
        assert!(p.run.claim.is_none() && !p.x.who.ask);
        p
    }

    #[test]
    fn picked_by_hand_it_plays_from_the_next_fight_area() {
        let mut p = two("pick");
        let t = 20 * MIN;
        p.pick_char(Some("Alte"), t);
        assert_eq!(p.run.character.as_deref(), Some("Alte"));
        let had = p.run.elapsed(t);
        assert!(had >= 5 * MIN);
        assert_eq!(p.state_json(t)["waiting"], true, "in town: from the next area");
        // Town lines count nothing; the next fight area does – no level up needed (at level 60 that takes hours).
        let pats = p.patterns.clone();
        p.take_line(&pats, "irgendeine Zeile", t + 30_000);
        assert_eq!(p.run.elapsed(t + 30_000), had);
        p.apply_event(&area("G4_5", 52), t + MIN, true);
        assert_eq!(p.state_json(t + MIN)["waiting"], false);
        assert_eq!(p.run.elapsed(t + 4 * MIN), had + 3 * MIN, "the clock runs");
        // Its own level up: certain.
        p.apply_event(&lv("Alte", 61), t + 5 * MIN, true);
        assert!(p.run.claim.is_none());
        assert_eq!(p.run.elapsed(t + 5 * MIN), had + 4 * MIN);
        // Picked in the middle of a fight: at once.
        p.apply_event(&area("G4_6", 52), t + 6 * MIN, true);
        p.pick_char(Some("Neue"), t + 7 * MIN);
        assert!(!p.x.unconfirmed && p.run.running());
        assert_eq!(p.run.elapsed(t + 8 * MIN) - p.run.elapsed(t + 7 * MIN), MIN);
    }

    /// TEST-29: no time of another character ever stays on a clock.
    #[test]
    fn a_wrong_pick_is_taken_back_when_the_log_names_the_other() {
        let mut p = two("wrong");
        p.pick_char(Some("Alte"), 20 * MIN);
        let (alte, neue) = (p.run.elapsed(20 * MIN), p.x.others["Neue"].active_ms);
        let ticks = p.progress.0.get("Alte").cloned().unwrap_or_default();
        // „Neue“ plays on: act 1, twenty minutes long.
        p.apply_event(&area("G1_5", 5), 21 * MIN, true);
        p.apply_event(&area("G1_6", 6), 29 * MIN, true);
        p.progress.set("Alte", "G1_5-s1", true);
        assert_eq!(p.run.elapsed(29 * MIN), alte + 8 * MIN);
        p.apply_event(&lv("Neue", 3), 30 * MIN, true);
        assert_eq!(p.run.character.as_deref(), Some("Neue"));
        let old = &p.x.others["Alte"];
        assert_eq!((old.active_ms, old.area_id.as_deref(), old.last_at), (alte, Some("G4_3"), None), "as before the pick");
        assert_eq!(p.progress.0.get("Alte").cloned().unwrap_or_default(), ticks, "and its ticks");
        assert!(p.progress.done("Neue", "G1_5-s1"), "the tick is the other one's");
        assert_eq!(p.run.elapsed(30 * MIN), neue + 9 * MIN, "nothing is lost");
        assert!(!p.x.unconfirmed && p.run.claim.is_none());
        // Its splits and act stay too.
        assert_eq!(p.x.others["Alte"].act, 4);
    }

    #[test]
    fn a_second_pick_without_a_login_takes_the_first_one_back() {
        let mut p = two("again");
        p.pick_char(Some("Alte"), 20 * MIN);
        let alte = p.run.active_ms;
        let neue = p.x.others["Neue"].active_ms;
        p.apply_event(&area("G1_5", 5), 21 * MIN, true);
        p.pick_char(Some("Neue"), 26 * MIN);
        assert_eq!((p.x.others["Alte"].active_ms, p.run.elapsed(26 * MIN)), (alte, neue + 5 * MIN));
        // After a login what was counted stays: it was said, and nobody spoke against it.
        p.apply_event(&Event::CharSelect, 27 * MIN, true);
        assert!(p.run.claim.is_none());
        // A name never seen: nothing happens.
        p.pick_char(Some("Fremde"), 28 * MIN);
        assert_eq!(p.run.character.as_deref(), Some("Neue"));
    }

    #[test]
    fn an_open_login_is_asked_and_a_clear_one_is_not() {
        let mut p = two("open");
        // Clear: only „Alte“ stands in act 4's town.
        p.apply_event(&Event::CharSelect, 20 * MIN, true);
        p.apply_event(&area("G4_town", 50), 21 * MIN, true);
        assert_eq!(p.run.character.as_deref(), Some("Alte"));
        assert!(!p.x.who.ask && p.who_note(21 * MIN).is_none());
        // Both in the same hideout: it was silently the one before.
        p.apply_event(&area("HideoutFelled", 65), 22 * MIN, true);
        p.x.others.get_mut("Neue").unwrap().town = Some("HideoutFelled".into());
        p.apply_event(&Event::CharSelect, 23 * MIN, true);
        p.apply_event(&area("HideoutFelled", 65), 24 * MIN, true);
        assert!(p.x.who.ask);
        assert_eq!(p.who_note(24 * MIN), Some("who"));
        assert_eq!(p.note_kind_now(24 * MIN), Some("who"));
        let v = p.callout_json(24 * MIN);
        assert_eq!(v["text"], "Wer spielt gerade?");
        assert_eq!(v["buttons"].as_array().unwrap().len(), 3, "both names and a new one: {v}");
        assert_eq!(p.state_json(24 * MIN)["whoAsk"], true);
        // Answered with a name: gone; its clock runs from the next fight area on.
        p.who_do("pick", "Neue", 25 * MIN);
        assert_eq!(p.run.character.as_deref(), Some("Neue"));
        assert!(p.who_note(25 * MIN).is_none() && p.state_json(25 * MIN)["whoAsk"] == false);
        // Closed with ×: quiet until the next login, the name still marked.
        p.apply_event(&Event::CharSelect, 26 * MIN, true);
        p.apply_event(&area("HideoutFelled", 65), 27 * MIN, true);
        p.who_do("close", "", 27 * MIN);
        assert!(p.who_note(27 * MIN).is_none() && p.state_json(27 * MIN)["whoAsk"] == true);
        // The level up tells: certain.
        p.apply_event(&lv("Alte", 61), 28 * MIN, true);
        assert!(!p.x.who.ask && p.run.character.as_deref() == Some("Alte"));
        // Nobody known was there: asked, not „Neuer Charakter“ as if it were certain.
        p.apply_event(&Event::CharSelect, 29 * MIN, true);
        p.apply_event(&area("G3_town", 40), 30 * MIN, true);
        assert!(p.run.character.is_none() && p.x.who.ask);
        // A really new one (the first area at level 1): no question.
        p.apply_event(&Event::CharSelect, 31 * MIN, true);
        p.apply_event(&area("G1_1", 1), 32 * MIN, true);
        assert!(p.run.character.is_none() && !p.x.who.ask);
        // One character only: never asked where it stands.
        let mut q = Poe2::for_test();
        q.apply_event(&lv("Eine", 20), 1_000, true);
        q.apply_event(&area("G2_town", 20), 2_000, true);
        q.apply_event(&Event::CharSelect, 3_000, true);
        q.apply_event(&area("G2_town", 20), 4_000, true);
        assert!(!q.x.who.ask);
    }

    #[test]
    fn many_names_come_in_pages() {
        let mut p = two("many");
        for i in 0..4 {
            p.x.others.insert(format!("Char{i}"), Run { character: Some(format!("Char{i}")), level: 10 + i, ..Run::default() });
        }
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..4 {
            let v = p.who_json("de");
            let b = v["buttons"].as_array().unwrap().clone();
            assert!(b.len() <= PAGE + 1 && b.last().unwrap()["op"] == "more");
            seen.extend(b.iter().filter(|x| x["op"] != "more").map(|x| x["n"].as_str().unwrap_or("+").to_string()));
            p.who_do("more", "", 0);
        }
        assert_eq!(seen.len(), 7, "all six and „+ Neuer“: {seen:?}");
        for l in ["de", "en", "fr"] {
            assert!(!ask_words(l).0.is_empty() && paused_words(l, "Abcdefghijklmnopqrstuvw").0.chars().count() <= 62);
        }
    }

    /// A pick followed by a login the app sorts out by itself: the clock was held for good before.
    #[test]
    fn a_login_after_a_pick_never_holds_the_clock() {
        let mut p = two("held");
        p.pick_char(Some("Alte"), 20 * MIN);
        assert!(p.x.unconfirmed);
        p.apply_event(&Event::CharSelect, 21 * MIN, true);
        p.apply_event(&area("G1_town", 15), 22 * MIN, true);
        assert!(!p.x.unconfirmed && p.state_json(22 * MIN)["waiting"] == false);
        // Both stood there by now: asked.
        assert_eq!(p.who_note(22 * MIN), Some("who"));
        // Picked at the character selection: the first area is no reason to guess again.
        p.apply_event(&Event::CharSelect, 23 * MIN, true);
        p.pick_char(Some("Alte"), 24 * MIN);
        p.apply_event(&area("G1_town", 15), 25 * MIN, true);
        assert_eq!(p.run.character.as_deref(), Some("Alte"), "what the player said counts");
    }

    #[test]
    fn a_paused_clock_is_never_unnoticed() {
        let mut p = two("paused");
        p.x.others.get_mut("Alte").unwrap().paused_at = Some(5 * MIN);
        p.pick_char(Some("Alte"), 20 * MIN);
        p.apply_event(&area("G4_5", 52), 21 * MIN, true);
        let had = p.run.elapsed(21 * MIN);
        assert_eq!(p.run.elapsed(25 * MIN), had, "paused by hand stays paused …");
        assert_eq!(p.note_kind_now(21 * MIN), Some("paused"), "… but it is said");
        let v = p.callout_json(21 * MIN);
        assert!(v["text"].as_str().unwrap().contains("Alte") && v["text"].as_str().unwrap().contains("weiter?"));
        assert!(v["buttons"][0]["op"] == "goon" && v["buttons"][1]["op"] == "keep");
        p.who_do("goon", "", 25 * MIN);
        assert!(p.run.running() && p.note_kind_now(25 * MIN) != Some("paused"));
        assert_eq!(p.run.elapsed(27 * MIN), had + 2 * MIN);
        // Paused by hand while playing: known – no question; at the next login it is asked.
        p.run.start_or_pause(28 * MIN);
        assert!(p.who_note(28 * MIN).is_none());
        p.apply_event(&Event::CharSelect, 29 * MIN, true);
        p.apply_event(&area("G4_5", 52), 30 * MIN, true);
        assert_eq!(p.who_note(30 * MIN), Some("paused"));
        p.who_do("keep", "", 30 * MIN);
        assert!(p.who_note(30 * MIN).is_none() && p.run.paused_at.is_some());
        // The line says it all the time, and a click goes on.
        let page = include_str!("page.html");
        assert_eq!(page.matches("goOn: \"").count(), 3);
        assert!(page.contains("const held = run.startedAt && !s.running;"));
    }

    #[test]
    fn what_was_said_holds_after_a_restart() {
        let mut p = two("restart");
        p.x.others.get_mut("Alte").unwrap().town = Some("G1_town".into());
        p.pick_char(Some("Alte"), 20 * MIN);
        p.apply_event(&area("G1_5", 5), 21 * MIN, true);
        p.apply_event(&area("G1_5", 5), 25 * MIN, true);
        // The run goes through the file and back.
        let mut run: Run = serde_json::from_str(&serde_json::to_string(&p.run).unwrap()).unwrap();
        assert_eq!(run, p.run);
        run.idle();
        let start = |login: i64, then: Vec<(i64, Event)>| {
            let mut q = two(&format!("restart{login}{}", then.len()));
            q.run = run.clone();
            q.x.others.remove("Alte");
            q.x.others.insert("Neue".into(), Run { character: Some("Neue".into()), town: Some("G1_town".into()), started_at: Some(1), active_ms: MIN, ..Run::default() });
            let mut ev = vec![(login, Event::CharSelect), (login, area("G1_town", 15))];
            ev.extend(then);
            let before = q.who_before();
            for (_, e) in &ev {
                q.apply_event(e, 40 * MIN, false);
            }
            q.who_after(before, &ev, 40 * MIN);
            q
        };
        // The same session: still the one picked, not asked again.
        let q = start(19 * MIN, vec![(21 * MIN, area("G1_5", 5))]);
        assert!(q.run.character.as_deref() == Some("Alte") && !q.x.who.ask && q.run.claim.is_some());
        // A login since then: open again.
        let q = start(30 * MIN, vec![]);
        assert!(q.x.who.ask);
        // Meanwhile the log named the other one: it played, and the picked one's clock is as before the pick.
        let q = start(19 * MIN, vec![(26 * MIN, lv("Neue", 4))]);
        assert_eq!(q.run.character.as_deref(), Some("Neue"));
        assert_eq!(q.x.others["Alte"].active_ms, p.run.claim.as_ref().unwrap().run.active_ms);
    }
}
