//! 2.3.1 (report #45, 2.3.0: „Bei ‚Wer spielt gerade‘ zeigt es am Anfang den falschen Char, wenn ich den wechsle, bleibt
//! es hängen und steht Pause permanent“): who plays, when the log does not say it. The log names nobody at the login;
//! only a level up or a death does. So:
//! - A character picked by hand is the one playing: its clock runs at once in a fight area, else from the next one on
//!   (before, only its next level up let it run – hours at a high level).
//! - Until the log names somebody, everything counted is only a `Claim`: the run as it was before. Another own
//!   character's level up or death (or another pick, without a login in between) takes it back – the time and the ticks
//!   go to the one who really played. So no time of another character ever stays on a clock (TEST-29).
//! - After a login it is asked („Wer spielt gerade?“) as long as nothing proves the name: a level up or death since then,
//!   or the player's answer. Not asked: only one character known and it stands there. Until the answer everything is
//!   counted for nobody (Loyd's game test of 26.12.: a third, unknown one played, and the only known one that had been
//!   in this town was shown as if it were certain) – the answer or the first level up takes it along.
//! - „Anderer Charakter“: one the app has never seen, by its name, level and class.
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
    /// „Anderer Charakter“ is open: name, level, class.
    pub form: bool,
    /// Opened by hand (ms): it shows for a while in a fight area too.
    pub opened: i64,
    /// Somebody unknown levelled up although the player picked another one: it stands first in the question.
    pub heard: Option<(String, String, u32)>,
}

/// What was kept before the log was read back at the start.
#[derive(Debug, Clone, Default)]
pub struct Before {
    run: Option<Box<Run>>,
    who: Option<String>,
    said_at: Option<i64>,
    claim: Option<Box<Claim>>,
}

pub fn fits(r: &Run, area: &str) -> bool {
    r.area_id.as_deref() == Some(area) || r.town.as_deref() == Some(area)
}

/// Does the first area after the login leave open who plays? `own`: how many characters are known, `fresh`: the area is
/// a new character's first one (one that has seen a town never logs in there).
pub fn unsure(now: &Run, others: &BTreeMap<String, Run>, own: usize, area: &str, fresh: bool) -> bool {
    if fresh {
        return others.values().chain([now]).any(|r| r.character.is_some() && r.area_id.is_some() && (fits(r, area) || r.town.is_none() && r.act <= 1));
    }
    match own {
        0 => false,
        // The only one: asked when it was somewhere else (where it was is not known: never).
        1 if now.character.is_some() => !fits(now, area) && (now.area_id.is_some() || now.town.is_some()),
        _ => true,
    }
}

/// The characters' names: letters, digits, `_` – no spaces.
pub fn name_ok(name: &str) -> bool {
    (2..=30).contains(&name.chars().count()) && name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-')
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

/// „Anderer Charakter“: the button; the form's name, level, class, „Fertig“, „Zurück“.
pub fn other_words(lang: &str) -> [&'static str; 6] {
    match lang {
        "en" => ["Other character", "Name", "Level", "Class", "Done", "Back"],
        "fr" => ["Autre personnage", "Nom", "Niveau", "Classe", "OK", "Retour"],
        _ => ["Anderer Charakter", "Name", "Stufe", "Klasse", "Fertig", "Zurück"],
    }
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
        self.adopt_nobody();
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
        // Its act and its way: at least up to where it stands now.
        if let (Some(_), Some(id)) = (to, self.run.area_id.clone()) {
            let (name, when) = (self.run.area_name.clone(), self.run.area_at);
            let patterns = self.patterns.clone();
            self.run.apply(&patterns, &Event::Area { id, level: self.run.area_level }, at, false);
            (self.run.area_name, self.run.area_at) = (name, when);
        }
    }

    /// Whether the area entered after the login leaves open who plays.
    pub fn who_open(&self, area: &str, fresh: bool) -> bool {
        unsure(&self.run, &self.x.others, self.own_characters().len(), area, fresh)
    }

    /// Asked: from here on everything is counted for nobody – never for a character only guessed.
    pub fn who_nobody(&mut self) {
        self.drop_nobody();
        if self.run.character.is_some() {
            self.switch_to(None);
        }
    }

    /// What was counted for nobody and never answered: whose it was, nobody can say – it goes to no one.
    pub fn drop_nobody(&mut self) {
        if self.run.character.is_none() {
            self.run = Run { area_id: self.run.area_id.take(), area_name: self.run.area_name.take(), area_level: self.run.area_level, area_at: self.run.area_at, ..Run::default() };
            self.splits_seen = 0;
        }
        if self.progress.0.remove("").is_some_and(|t| !t.is_empty()) {
            self.save_progress();
        }
        self.x.worn.remove("");
        self.x.maps.rename("", "?");
        self.x.who.form = false;
        self.x.who.heard = None;
    }

    /// What was kept while nobody was named (the gear shown to the app, maps) is the one's who plays.
    pub fn adopt_nobody(&mut self) {
        let Some(name) = self.run.character.clone() else { return };
        if let Some(w) = self.x.worn.remove("") {
            self.x.worn.entry(name.clone()).or_default().extend(w);
            self.save_worn();
        }
        if self.x.maps.rename("", &name) {
            self.save_maps();
        }
    }

    /// Typed by hand with another spelling: the log's name counts, everything kept goes with it.
    fn rename_character(&mut self, new: &str) {
        let Some(old) = self.run.character.replace(new.to_string()) else { return };
        if let Some(t) = self.progress.0.remove(&old) {
            self.progress.0.entry(new.to_string()).or_default().extend(t);
        }
        if let Some(p) = self.picks.remove(&old) {
            self.picks.insert(new.to_string(), p);
            self.save_picks();
        }
        if let Some(w) = self.x.worn.remove(&old) {
            self.x.worn.insert(new.to_string(), w);
            self.save_worn();
        }
        if let Some(f) = self.x.furthest.remove(&old) {
            self.x.furthest.insert(new.to_string(), f);
        }
        if self.x.maps.rename(&old, new) {
            self.save_maps();
        }
        self.save_progress();
        self.dirty = true;
    }

    /// Somebody the app does not know levelled up (no party member) while nothing but the player's word says who plays:
    /// the one typed by hand with a slip of the pen – or asked once more, with the new name first.
    pub fn who_heard(&mut self, name: &str, class: &str, level: u32, now: i64) {
        let Some(me) = self.run.character.clone().filter(|m| m != name && self.run.claim.is_some()) else { return };
        // A new character's first level ups name it (`Run::apply`).
        if self.run.fresh_at.is_some() && level <= 3 || self.own_characters().iter().any(|c| c == name) || self.x.joined.contains(name) {
            return;
        }
        let same_class = self.run.class.as_deref().and_then(super::builds::class_id) == super::builds::class_id(class);
        if self.run.typed && (me.to_lowercase() == name.to_lowercase() || same_class && (self.run.level..=self.run.level + 2).contains(&level)) {
            self.rename_character(name);
            return;
        }
        self.x.who = Who { ask: true, opened: now, heard: Some((name.into(), class.into(), level)), paused: self.x.who.paused, ..Who::default() };
    }

    /// „Anderer Charakter“ → „Fertig“: known from now on, and it plays.
    pub fn who_other(&mut self, name: &str, level: u32, class: &str, now: i64) -> bool {
        let name = name.trim();
        let lang = super::language(&self.dir);
        let class = super::builds::base_classes(&lang).into_iter().find(|(id, _)| *id == class).map(|(_, n)| n);
        if !name_ok(name) || !(1..=100).contains(&level) || class.is_none() {
            return false;
        }
        self.x.joined.remove(name);
        let known = self.own_characters().into_iter().find(|c| c.to_lowercase() == name.to_lowercase());
        let name = known.unwrap_or_else(|| name.to_string());
        if self.run.character.as_deref() != Some(name.as_str()) {
            let r = self.x.others.entry(name.clone()).or_insert_with(|| Run { character: Some(name.clone()), typed: true, ..Run::default() });
            r.level = r.level.max(level);
            if r.class.is_none() {
                r.class = class;
            }
        }
        self.pick_char(Some(&name), now);
        true
    }

    /// The log named the character shown: certain.
    pub fn who_known(&mut self) {
        self.x.unconfirmed = false;
        self.run.claim = None;
        self.run.typed = false;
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
        if let Some((name, class, level)) = self.x.who.heard.take() {
            if to == Some(name.as_str()) {
                self.x.others.insert(name.clone(), Run { character: Some(name), class: Some(class), level, ..Run::default() });
            } else {
                // Not mine: never asked about again.
                self.x.joined.insert(name);
            }
        }
        if to.is_some_and(|n| !self.own_characters().iter().any(|c| c == n)) {
            return;
        }
        if to.is_none() && self.run.character.is_none() {
            // A new one: what was counted for nobody since the login is its own already.
        } else if to.is_none() || self.run.character.as_deref() != to {
            self.change_to(to, now);
            self.x.unconfirmed = true;
            // Its way so far, and the area it stands in.
            self.catch_up_furthest();
            self.note_area(false);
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
        Before { run: self.run.character.is_none().then(|| Box::new(self.run.clone())), who: self.run.character.clone(), said_at: self.run.said_at, claim: self.run.claim.take() }
    }

    /// After it: what the player said still holds when nobody logged in since and the log names nobody else; and the
    /// question again when it is still open. `events`: the log read back, each with its time (0: unknown). `running`: the
    /// game runs – else nobody plays: the one shown last stays, the next login asks.
    pub fn who_after(&mut self, before: Before, events: &[(i64, Event)], now: i64, running: bool) {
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
        if self.x.who.ask && self.run.character.is_none() {
            let last = before.who.clone().or_else(|| self.who_names().first().map(|(n, _)| n.clone()));
            if let (false, Some(last)) = (running, last) {
                self.switch_to(Some(&last));
                self.x.who.ask = false;
            } else if let Some(r) = before.run.filter(|r| r.claim.as_ref().is_some_and(|c| c.at >= login)) {
                // Asked and not answered before the app was closed: what was counted for nobody is still there.
                self.run.active_ms = r.active_ms;
                self.run.started_at = r.started_at;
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
        if self.x.in_menu || !(self.x.who.form || is_town_id(area) || self.run.area_at.is_some_and(|t| now - t < ASK_MS) || now - self.x.who.opened < ASK_MS) {
            return None;
        }
        if self.x.who.ask && !self.x.who.closed {
            return Some("who");
        }
        if self.x.who.form {
            return Some("who");
        }
        // In the endgame the campaign's clock is no question any more.
        let endgame = self.x.maps.any(self.run.character.as_deref().unwrap_or(""));
        (self.x.who.paused && self.run.paused_at.is_some() && !endgame).then_some("paused")
    }

    /// „Wer spielt gerade?“ with the names of this page.
    pub fn who_json(&self, lang: &str) -> serde_json::Value {
        let (text, new) = ask_words(lang);
        let w = other_words(lang);
        if self.x.who.form {
            return json!({ "text": w[0], "left": ASK_MS, "kind": "who", "x": true, "page": 0, "buttons": [{ "t": w[4], "op": "other", "p": true }, { "t": w[5], "op": "back" }],
                "form": { "name": w[1], "level": w[2], "cls": w[3], "classes": super::builds::base_classes(lang) } });
        }
        let mut all: Vec<serde_json::Value> = self.who_names().into_iter().map(|(n, l)| json!({ "t": if l > 0 { format!("{n} · {l}") } else { n.clone() }, "op": "pick", "n": n })).collect();
        if let Some((n, _, l)) = &self.x.who.heard {
            all.insert(0, json!({ "t": format!("{n} · {l}"), "op": "pick", "n": n }));
        }
        // The likeliest one first, and marked so.
        if let Some(v) = all.first_mut() {
            v["p"] = json!(true);
        }
        if all.len() > PAGE + 1 {
            let pages = all.len().div_ceil(PAGE);
            let p = self.x.who.page % pages;
            all = all.into_iter().skip(p * PAGE).take(PAGE).collect();
            all.push(json!({ "t": "▸", "op": "more" }));
        }
        // Below them: one the app does not know yet, and a new one.
        all.push(json!({ "t": w[0], "op": "form", "row": 2 }));
        all.push(json!({ "t": new, "op": "new", "row": 2 }));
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
            "form" => self.x.who.form = true,
            "back" => self.x.who.form = false,
            "goon" => self.who_go_on(now),
            "keep" => self.x.who.paused = false,
            _ if self.x.who.form => self.x.who.form = false,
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
        assert!(!p.x.who.ask, "a new character: no question");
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
        // Only „Alte“ stands in act 4's town: likely, not proven – asked, she stands first; one click.
        p.apply_event(&Event::CharSelect, 20 * MIN, true);
        p.apply_event(&area("G4_town", 50), 21 * MIN, true);
        assert!(p.run.character.is_none() && p.who_note(21 * MIN) == Some("who"));
        let v = p.who_json("de");
        assert!(v["buttons"][0]["n"] == "Alte" && v["buttons"][0]["p"] == true, "{v}");
        p.who_do("pick", "Alte", 21 * MIN);
        assert_eq!(p.run.character.as_deref(), Some("Alte"));
        assert!(!p.x.who.ask && p.who_note(21 * MIN).is_none());
        // Once answered it holds until the next login, whatever area comes.
        p.apply_event(&area("HideoutFelled", 65), 22 * MIN, true);
        p.apply_event(&area("G4_2", 50), 22 * MIN + 1, true);
        p.apply_event(&area("HideoutFelled", 65), 22 * MIN + 2, true);
        assert!(!p.x.who.ask && p.run.character.as_deref() == Some("Alte"));
        p.x.others.get_mut("Neue").unwrap().town = Some("HideoutFelled".into());
        p.apply_event(&Event::CharSelect, 23 * MIN, true);
        p.apply_event(&area("HideoutFelled", 65), 24 * MIN, true);
        assert!(p.x.who.ask);
        assert_eq!(p.who_note(24 * MIN), Some("who"));
        assert_eq!(p.note_kind_now(24 * MIN), Some("who"));
        let v = p.callout_json(24 * MIN);
        assert_eq!(v["text"], "Wer spielt gerade?");
        assert_eq!(v["buttons"].as_array().unwrap().iter().map(|b| b["op"].as_str().unwrap()).collect::<Vec<_>>(), ["pick", "pick", "form", "new"], "both names, another one and a new one: {v}");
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
        // The new one may be one of mine that never saw a town: asked.
        p.x.others.insert("Klein".into(), Run { character: Some("Klein".into()), level: 1, act: 1, area_id: Some("G1_2".into()), ..Run::default() });
        p.apply_event(&Event::CharSelect, 33 * MIN, true);
        p.apply_event(&area("G1_1", 1), 34 * MIN, true);
        assert!(p.x.who.ask && p.run.character.is_none());
        // One character only: never asked where it stands.
        let mut q = Poe2::for_test();
        q.apply_event(&lv("Eine", 20), 1_000, true);
        q.apply_event(&area("G2_town", 20), 2_000, true);
        q.apply_event(&Event::CharSelect, 3_000, true);
        q.apply_event(&area("G2_town", 20), 4_000, true);
        assert!(!q.x.who.ask && q.run.character.as_deref() == Some("Eine"));
        // Somewhere it never was: perhaps another one.
        q.apply_event(&Event::CharSelect, 5_000, true);
        q.apply_event(&area("G1_town", 15), 6_000, true);
        assert!(q.x.who.ask && q.run.character.is_none());
    }

    /// Loyd's Client.txt of 26.12.: 05:19:40 login in G2_town (Loydtwitchtv, 28), 05:20:13 character selection, 05:20:18
    /// G1_town with „LoydTwitch“ (witch, 16), a name that stands nowhere in the log. Known: Loydtwitchtv and loydtwitchgg
    /// (level 2, last in G1_town). The app silently showed „loydtwitchgg · Stufe 2“.
    fn loyds_evening(dir: &str) -> Poe2 {
        let mut p = Poe2::for_test();
        p.dir = std::env::temp_dir().join(format!("loyd-who-{dir}-{}", std::process::id()));
        std::fs::create_dir_all(&p.dir).unwrap();
        p.route = super::super::route::Route::from_json(super::super::route::BUILT_IN_ROUTE, &serde_json::from_str(super::super::route::BUILT_IN_FIELDS).unwrap()).unwrap();
        let known = |name: &str, class: &str, level: u32, act: u32, town: &str| Run { character: Some(name.into()), class: Some(class.into()), level, act, area_id: Some(town.into()), town: Some(town.into()), active_ms: 7 * MIN, started_at: Some(1), ..Run::default() };
        p.x.others.insert("loydtwitchgg".into(), known("loydtwitchgg", "Hexe", 2, 1, "G1_town"));
        p.run = known("Loydtwitchtv", "Infernalistin", 28, 2, "G2_town");
        p.apply_event(&Event::CharSelect, 0, true);
        p.apply_event(&area("G2_town", 32), 3_000, true);
        assert!(p.x.who.ask && p.run.character.is_none(), "not proven: asked");
        assert_eq!(p.who_names()[0], ("Loydtwitchtv".to_string(), 28), "the likeliest one first");
        p.who_do("pick", "Loydtwitchtv", 10_000);
        p.apply_event(&area("G2_2", 19), 28_000, true);
        p.apply_event(&Event::CharSelect, 35_000, true);
        assert!(p.who_note(36_000).is_none(), "nothing at the character selection");
        p.apply_event(&area("G1_town", 15), 41_000, true);
        p
    }

    /// 2.4.0: a switch, and the app closed before the loop saved: nobody is lost.
    #[test]
    fn a_switch_is_on_the_disk_at_once() {
        let mut p = Poe2::for_test();
        p.dir = std::env::temp_dir().join(format!("loyd-who-disk-{}", std::process::id()));
        std::fs::create_dir_all(&p.dir).unwrap();
        for (n, l) in [("Eins", 20), ("Zwei", 30)] {
            p.x.others.insert(n.into(), Run { character: Some(n.into()), level: l, active_ms: 7 * MIN, started_at: Some(1), ..Run::default() });
        }
        for n in ["Eins", "Zwei", "Eins"] {
            p.pick_char(Some(n), 1_000);
            let run: Run = super::super::read_json(&p.dir.join("poe2-run.json"));
            let others: std::collections::BTreeMap<String, Run> = super::super::read_json(&p.dir.join(super::super::OTHERS));
            assert_eq!((run.character.as_deref(), run.active_ms), (Some(n), 7 * MIN));
            assert!(others.keys().chain(run.character.iter()).collect::<std::collections::BTreeSet<_>>().len() == 2, "{n}: {others:?}");
        }
        let _ = std::fs::remove_dir_all(&p.dir);
    }

    #[test]
    fn a_name_that_stands_nowhere_is_never_guessed() {
        let mut p = loyds_evening("evening");
        let kept = |p: &Poe2| ["Loydtwitchtv", "loydtwitchgg"].map(|n| (p.x.others[n].active_ms, p.x.others[n].level, p.x.others[n].splits.len(), p.progress.0.get(n).cloned().unwrap_or_default()));
        let before = kept(&p);
        let v = p.state_json(42_000);
        assert!(v["whoAsk"] == true && v["run"]["character"].is_null() && v["run"]["level"] == 0 && v["build"].is_null(), "nobody is shown as if certain");
        // The build window forgets the build of the one before (it kept it on the second question).
        let page = include_str!("page.html");
        assert!(page.contains("lastBuild = html; box._h = null; box.innerHTML = html;") && page.contains("lastBuild = \"\"; // the next build is drawn anew"));
        assert_eq!(p.note_kind_now(42_000), Some("who"));
        let q = p.callout_json(42_000);
        assert_eq!((q["text"].as_str(), q["buttons"][0]["n"].as_str()), (Some("Wer spielt gerade?"), Some("loydtwitchgg")), "{q}");
        // Played on without an answer: time and a tick, for nobody.
        p.apply_event(&area("G1_5", 5), 95_000, true);
        p.check("G1_5-test", true);
        p.apply_event(&area("G1_4", 4), 145_000, true);
        assert_eq!(kept(&p), before, "nothing lands with a character only guessed");
        assert_eq!(p.who_note(150_000), Some("who"), "in a fight area for a moment …");
        assert!(p.who_note(145_000 + ASK_MS).is_none(), "… and not in the way");
        // „Anderer Charakter“.
        p.who_do("form", "", 150_000);
        let f = p.callout_json(150_000);
        assert!(f["form"]["classes"].as_array().unwrap().len() >= 10 && f["buttons"][0]["op"] == "other", "{f}");
        assert_eq!(p.who_note(900_000), Some("who"), "the form stays while typing");
        for (n, l, c) in [("", 16, "witch"), ("Loyd Twitch", 16, "witch"), ("LoydTwitch", 0, "witch"), ("LoydTwitch", 101, "witch"), ("LoydTwitch", 16, "")] {
            assert!(!p.who_other(n, l, c, 150_000), "{n} {l} {c}");
        }
        assert!(p.who_other("LoydTwitch", 16, "witch", 155_000));
        assert_eq!((p.run.character.as_deref(), p.run.level, p.run.class.as_deref(), p.run.act), (Some("LoydTwitch"), 16, Some("Hexe"), 1));
        assert!(p.progress.done("LoydTwitch", "G1_5-test") && !p.progress.0.contains_key(""), "what happened meanwhile is its own");
        assert_eq!(p.run.elapsed(155_000), 114_000, "from the login on");
        assert_eq!(kept(&p), before);
        assert!(!p.x.who.ask && !p.x.who.form && p.who_note(156_000).is_none());
        // Its level up: certain.
        p.apply_event(&lv("LoydTwitch", 17), 200_000, true);
        assert!(p.run.claim.is_none() && !p.run.typed && p.run.level == 17);
        assert_eq!(kept(&p), before);
    }

    #[test]
    fn the_first_level_up_answers_by_itself() {
        // An unknown one, never answered.
        let mut p = loyds_evening("levelup");
        p.apply_event(&area("G1_5", 5), 95_000, true);
        p.check("G1_5-test", true);
        p.apply_event(&lv("LoydTwitch", 17), 145_000, true);
        assert_eq!((p.run.character.as_deref(), p.run.level), (Some("LoydTwitch"), 17));
        assert!(!p.x.who.ask && p.progress.done("LoydTwitch", "G1_5-test"));
        assert_eq!(p.run.elapsed(145_000), 104_000);
        // The wrong one answered, then the real one levels: back, with time and tick.
        let mut p = loyds_evening("wronganswer");
        p.who_do("pick", "loydtwitchgg", 50_000);
        let had = p.x.others["Loydtwitchtv"].active_ms;
        p.apply_event(&area("G1_5", 5), 95_000, true);
        p.check("G1_5-test", true);
        p.apply_event(&lv("Loydtwitchtv", 29), 145_000, true);
        assert_eq!(p.run.character.as_deref(), Some("Loydtwitchtv"));
        assert_eq!((p.x.others["loydtwitchgg"].active_ms, p.x.others["loydtwitchgg"].level), (7 * MIN, 2), "as before the answer");
        assert!(p.progress.done("Loydtwitchtv", "G1_5-test") && !p.progress.done("loydtwitchgg", "G1_5-test"));
        assert!(p.run.elapsed(145_000) > had);
        // The wrong one answered and somebody unknown levels: asked once more, the new name first.
        let mut p = loyds_evening("heard");
        p.who_do("pick", "loydtwitchgg", 50_000);
        p.apply_event(&area("G1_5", 5), 95_000, true);
        p.apply_event(&lv("LoydTwitch", 17), 145_000, true);
        assert_eq!(p.who_note(146_000), Some("who"));
        assert_eq!(p.who_json("de")["buttons"][0]["n"], "LoydTwitch");
        let mut q = loyds_evening("friend");
        q.who_do("pick", "loydtwitchgg", 50_000);
        p.who_do("pick", "LoydTwitch", 146_000);
        assert_eq!((p.run.character.as_deref(), p.run.level, p.x.others["loydtwitchgg"].active_ms), (Some("LoydTwitch"), 17, 7 * MIN));
        // A friend of the party: never asked, never mine.
        q.x.joined.insert("Freundin".into());
        q.apply_event(&lv("Freundin", 17), 145_000, true);
        assert!(!q.x.who.ask && q.run.character.as_deref() == Some("loydtwitchgg"));
        q.apply_event(&lv("Fremder", 40), 146_000, true);
        assert!(q.x.who.ask);
        q.who_do("pick", "loydtwitchgg", 147_000);
        q.apply_event(&lv("Fremder", 41), 148_000, true);
        assert!(!q.x.who.ask && !q.own_characters().contains(&"Fremder".to_string()), "answered: never again");
    }

    #[test]
    fn a_slip_in_the_typed_name_is_put_right() {
        let mut p = loyds_evening("typo");
        assert!(p.who_other("LoydTwich", 16, "witch", 50_000));
        p.apply_event(&area("G1_5", 5), 95_000, true);
        p.check("G1_5-test", true);
        p.apply_event(&lv("LoydTwitch", 17), 145_000, true);
        assert_eq!((p.run.character.as_deref(), p.run.level, p.x.who.ask), (Some("LoydTwitch"), 17, false));
        assert!(p.progress.done("LoydTwitch", "G1_5-test") && !p.own_characters().contains(&"LoydTwich".to_string()));
        // Known already, in other letters: that one.
        let mut p = loyds_evening("known");
        assert!(p.who_other("LOYDTWITCHGG", 2, "witch", 50_000));
        assert_eq!(p.run.character.as_deref(), Some("loydtwitchgg"));
    }

    /// Never answered and off to the selection: whose it was, nobody can say – it goes to no one.
    #[test]
    fn never_answered_it_goes_to_no_one() {
        let mut p = loyds_evening("never");
        p.apply_event(&area("G1_5", 5), 95_000, true);
        p.check("G1_5-test", true);
        p.x.worn.entry(String::new()).or_default().insert("ring".into(), "x".into());
        p.who_do("close", "", 96_000);
        assert!(p.who_note(97_000).is_none() && p.state_json(97_000)["whoAsk"] == true, "× is no answer: the name stays open");
        p.apply_event(&Event::CharSelect, 100_000, true);
        p.apply_event(&area("G1_town", 15), 105_000, true);
        assert_eq!(p.who_note(105_000), Some("who"), "the next login asks again");
        p.who_do("pick", "loydtwitchgg", 106_000);
        assert!(!p.progress.done("loydtwitchgg", "G1_5-test") && !p.x.worn.contains_key("loydtwitchgg"));
        assert_eq!(p.x.others.get("Loydtwitchtv").unwrap().level, 28);
        assert_eq!(p.run.elapsed(106_000), 7 * MIN + 1_000);
    }

    /// Three of mine stood in the same town: the one last there first, all of them to choose.
    #[test]
    fn several_in_the_same_town() {
        let mut p = loyds_evening("several");
        for (i, n) in ["Eins", "Zwei", "Drei"].iter().enumerate() {
            p.x.others.insert(n.to_string(), Run { character: Some(n.to_string()), level: 9, act: 1, area_id: Some("G1_town".into()), town: Some("G1_town".into()), area_at: Some(1_000 + i as i64), ..Run::default() });
        }
        p.apply_event(&Event::CharSelect, 100_000, true);
        p.apply_event(&area("G1_town", 15), 105_000, true);
        let names: Vec<String> = p.who_names().into_iter().map(|(n, _)| n).collect();
        assert_eq!(names[0], "Drei");
        assert_eq!((names.len(), names.last().map(String::as_str)), (5, Some("Loydtwitchtv")), "the one in act 2 last: {names:?}");
        p.who_do("pick", "Zwei", 106_000);
        assert_eq!(p.run.character.as_deref(), Some("Zwei"));
        // „+ Neuer“ after a login: its time and ticks go on, named by its first level up.
        p.apply_event(&Event::CharSelect, 200_000, true);
        p.apply_event(&area("G1_town", 15), 205_000, true);
        p.check("G1_2-test", true);
        p.who_do("new", "", 206_000);
        assert!(p.run.character.is_none() && !p.x.who.ask);
        p.apply_event(&lv("Ganzneu", 4), 230_000, true);
        assert!(p.run.character.as_deref() == Some("Ganzneu") && p.progress.done("Ganzneu", "G1_2-test"));
    }

    /// Punkt 2 (Loyd's picture 1): the hint „Bald Aufstiegs-Prüfung: Akt 2“ of the level-28 one stood over the next one.
    #[test]
    fn the_notes_of_the_one_before_go_with_it() {
        let mut p = loyds_evening("notes");
        let now = crate::clock::now_ms();
        p.apply_event(&Event::CharSelect, 200_000, true);
        p.apply_event(&area("G2_town", 32), 201_000, true);
        p.who_do("pick", "Loydtwitchtv", 202_000);
        p.builds = super::super::builds::Builds::parse(super::super::builds::BUILT_IN, &p.build_fields).unwrap();
        // One showing, the trial's still waiting, and one that is nobody's.
        p.push_note("⬆️ Update".into(), "update", 5_000, now);
        p.beginner_notes(now);
        assert!(p.notes.iter().any(|n| n.0.contains("Aufstiegs-Prüfung")), "{:?}", p.notes);
        p.push_note("Nächster Punkt".into(), "build", 5_000, now);
        p.miss_warning = Some(json!({ "area": "x" }));
        p.apply_event(&Event::CharSelect, 210_000, true);
        p.apply_event(&area("G1_town", 15), 215_000, true);
        assert_eq!(p.notes.iter().map(|n| n.1).collect::<Vec<_>>(), ["update"], "only what is no character's");
        assert!(p.miss_warning.is_none() && p.callout.is_none() && p.act_done.is_none());
        p.beginner_notes(now);
        p.who_do("pick", "loydtwitchgg", 216_000);
        p.beginner_notes(now);
        assert!(!p.notes.iter().any(|n| n.0.contains("Aufstiegs-Prüfung")), "level 2, act 1: no trial");
        // It was never seen: it comes again when that character plays.
        p.change_to(Some("Loydtwitchtv"), 220_000);
        p.beginner_notes(now);
        assert!(p.notes.iter().any(|n| n.0.contains("Aufstiegs-Prüfung")));
    }

    /// The app starts with the game off: the last one shown stays (nobody plays); the next login asks.
    #[test]
    fn without_the_game_the_last_one_stays() {
        for running in [false, true] {
            let mut p = two(&format!("off{running}"));
            let ev = [(20 * MIN, Event::CharSelect), (21 * MIN, area("G1_town", 15)), (22 * MIN, area("G1_5", 5))];
            let before = p.who_before();
            for (_, e) in &ev {
                p.apply_event(e, 40 * MIN, false);
            }
            p.who_after(before, &ev, 40 * MIN, running);
            assert_eq!((p.run.character.as_deref(), p.x.who.ask), if running { (None, true) } else { (Some("Neue"), false) });
        }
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
            assert!(b.len() == PAGE + 3 || b.len() == PAGE + 2 || b.len() == PAGE + 1, "{v}");
            assert!(b.iter().any(|x| x["op"] == "more") && b.last().unwrap()["op"] == "new" && b.iter().any(|x| x["op"] == "form"));
            seen.extend(b.iter().filter(|x| x["op"] == "pick").map(|x| x["n"].as_str().unwrap_or("+").to_string()));
            p.who_do("more", "", 0);
        }
        assert_eq!(seen.len(), 6, "all six: {seen:?}");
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
        p.who_do("pick", "Alte", 30 * MIN);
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
            q.who_after(before, &ev, 40 * MIN, true);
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
