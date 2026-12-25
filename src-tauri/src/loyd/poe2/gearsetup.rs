//! 2.1.51 „Ausrüstung in 1 Minute einrichten“: the pieces a character wears, kept for the item check.
//! 2.1.51b (TEST-51: a fixed order was missed – Loyd copied any piece and got „Das passt nicht hierher“):
//! any order. The player copies each worn piece (Strg+C); its place comes from the game's item class.
//! Asked only where the class does not say it: a ring (left or right) and a weapon (set I or II) – two
//! big buttons. Flasks and charms are recognised and kept but are no place the setup waits for.
//! „Trage nichts“ only at the end, at a place still empty („Noch leer: Gürtel – trägst du keinen?“).
//! Afterwards the item check compares with the real gear; changing a piece later: Strg+C + 📌 as before.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use super::items::{Hands, Item, Twice};

/// The places (the inventory from top to bottom, then the weapon sets).
pub const STEPS: [&str; 12] = ["helm", "body", "gloves", "boots", "belt", "amulet", "ring1", "ring2", "set1main", "set1off", "set2main", "set2off"];

/// The places the setup waits for (weapon set II is free: many play with one set).
pub const NEEDED: usize = 10;

/// Settings: the offer after the first start was answered (Los or Später) – not again by itself.
pub const ASKED_KEY: &str = "loyd.poe2.gearSetupAsked";

/// How long „✓ Ausrüstung eingerichtet“ stays on the card.
pub const DONE_SHOWN_MS: i64 = 10_000;

/// Everything needed is there: weapon set II may still come this long, then it ends by itself.
pub const GRACE_MS: i64 = 30_000;

/// „Noch leer: … [Trage nichts]“ after this many places, or after this long without a copy.
pub const MISSING_AFTER: usize = 6;
pub const MISSING_IDLE_MS: i64 = 20_000;

/// 2.3.1: a setup nobody goes on with ends by itself, and none lasts longer than this.
pub const IDLE_END_MS: i64 = 3 * 60_000;
pub const MAX_MS: i64 = 15 * 60_000;

fn index(place: &str) -> usize {
    STEPS.iter().position(|p| *p == place).unwrap_or(0)
}

/// A one-place piece's kind by the game's item class (DE/EN/FR).
pub fn kind(item: &Item) -> Option<&'static str> {
    let c = item.class.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| c.contains(w));
    if item.flask().is_some() {
        None
    } else if item.twice() == Some(Twice::Ring) {
        Some("ring")
    } else if item.twice() == Some(Twice::Set) {
        Some(if item.off_hand() { "off" } else { "weapon" })
    } else if has(&["helmet", "helm", "casque"]) {
        Some("helm")
    } else if has(&["body armour", "körperrüstung", "armure"]) {
        Some("body")
    } else if has(&["glove", "handschuh", "gant"]) {
        Some("gloves")
    } else if item.is_boots() {
        Some("boots")
    } else if has(&["belt", "gürtel", "ceinture"]) {
        Some("belt")
    } else if has(&["amulet", "amulett"]) {
        Some("amulet")
    } else {
        None
    }
}

/// The key the piece is kept under in „Meine Ausrüstung“ (the same as 📌 uses).
pub fn key(step: &str, item: &Item) -> String {
    match step {
        "ring1" => item.slot_key(1),
        "ring2" => item.slot_key(2),
        "set1main" => item.slot_key_in(1, None),
        "set1off" => "set1:off".to_string(),
        "set2main" => item.slot_key_in(2, None),
        "set2off" => "set2:off".to_string(),
        _ => item.slot(),
    }
}

/// Is the kept piece under `key` the one `step` holds (to free it on „Trage nichts“)?
pub fn holds(step: &str, key: &str, text: &str) -> bool {
    match step {
        "ring1" => key.ends_with("#1") && super::items::parse(text).is_some_and(|i| kind(&i) == Some("ring")),
        "ring2" => key.ends_with("#2") && super::items::parse(text).is_some_and(|i| kind(&i) == Some("ring")),
        "set1main" => key == "set1:main",
        "set1off" => key == "set1:off",
        "set2main" => key == "set2:main",
        "set2off" => key == "set2:off",
        s => !key.contains('#') && !key.starts_with("set") && super::items::parse(text).is_some_and(|i| kind(&i) == Some(s)),
    }
}

/// A place's state.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Slot {
    #[default]
    Empty,
    Kept,
    /// „Trage nichts“.
    Nothing,
    /// The off hand of a set with a two-handed weapon.
    Taken,
}

/// A copy whose place the class does not say: „ring“ (left or right) or „weapon“ (set I or II).
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub kind: &'static str,
    pub name: String,
    pub text: String,
}

/// What a copy means for the setup.
#[derive(Debug, Clone, PartialEq)]
pub enum Took {
    /// Kept at this place.
    Place(usize),
    /// Ring or weapon: the two buttons.
    Ask,
    /// A flask or charm: recognised, kept, no place waited for.
    Flask,
    /// Not a piece one wears.
    NotGear,
}

/// One round of the setup.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Run {
    pub slots: [Slot; 12],
    pub ask: Option<Ask>,
    /// The last piece kept: (its place, its name) – or a flask („flask“).
    pub saved: Option<(String, String)>,
    /// The last copy was nothing one wears.
    pub not_gear: bool,
    /// The last copy (or the start).
    pub last_at: i64,
    /// 2.3.1: when it started.
    pub started: i64,
    /// All needed places there: it ends at this time (now: ended). None: still going.
    pub done_at: Option<i64>,
}

impl Run {
    pub fn new(now: i64) -> Self {
        Run { last_at: now, started: now, ..Run::default() }
    }

    /// Still taking copies (before the end, or in the moment for weapon set II).
    /// 2.3.1: never for ever – while it runs Ctrl+C brings no item window; forgotten (its line out of sight), the item
    /// check stayed silent until the app was started again. It ends `IDLE_END_MS` after the last copy, at most `MAX_MS` long.
    pub fn active(&self, now: i64) -> bool {
        self.done_at.is_none_or(|d| now < d) && now - self.last_at < IDLE_END_MS && now - self.started < MAX_MS
    }

    pub fn kept(&self) -> usize {
        self.slots.iter().filter(|s| **s == Slot::Kept).count()
    }

    /// The first needed place still empty.
    pub fn missing(&self) -> Option<usize> {
        (0..NEEDED).find(|i| self.slots[*i] == Slot::Empty)
    }

    /// Where a copy goes. A ring: the free side if one side is kept; a weapon: always asked (set I or II).
    pub fn place_for(&self, item: &Item) -> Took {
        if !item.wearable() {
            return Took::NotGear;
        }
        if item.flask().is_some() {
            return Took::Flask;
        }
        match kind(item) {
            Some("ring") => match (self.slots[6], self.slots[7]) {
                (Slot::Empty, Slot::Empty) => Took::Ask,
                (Slot::Empty, _) => Took::Place(6),
                (_, Slot::Empty) => Took::Place(7),
                _ => Took::Ask,
            },
            Some("weapon" | "off") => Took::Ask,
            Some(k) => Took::Place(index(k)),
            None => Took::NotGear,
        }
    }

    /// A weapon's place in set `set` (1 or 2): the off hand for a shield, quiver or focus; the main hand
    /// for a two-hander or bow; a one-handed weapon in the main hand, or the off hand when the main is kept.
    pub fn weapon_place(&self, set: u8, item: &Item) -> usize {
        let (main, off) = if set == 2 { (10, 11) } else { (8, 9) };
        if item.off_hand() {
            off
        } else if item.one_handed_weapon() && self.slots[main] == Slot::Kept && matches!(self.slots[off], Slot::Empty | Slot::Nothing) {
            off
        } else {
            main
        }
    }

    /// A piece kept at `at`. A two-hander takes its set's off hand; one more piece may end the round.
    pub fn place(&mut self, at: usize, name: &str, item: Option<&Item>, now: i64) {
        self.slots[at] = Slot::Kept;
        if at == 8 || at == 10 {
            let off = at + 1;
            match item.map(Item::hands) {
                Some(Hands::Two) => self.slots[off] = Slot::Taken,
                _ if self.slots[off] == Slot::Taken => self.slots[off] = Slot::Empty,
                _ => {}
            }
        }
        self.saved = Some((STEPS[at].to_string(), name.to_string()));
        self.ask = None;
        self.not_gear = false;
        self.last_at = now;
        self.check(now);
    }

    /// A flask or charm: said, no place.
    pub fn flask(&mut self, name: &str, now: i64) {
        self.saved = Some(("flask".into(), name.into()));
        self.ask = None;
        self.not_gear = false;
        self.last_at = now;
    }

    /// „Trage nichts“ at the first place still empty; its index (to free a piece kept there).
    pub fn nothing(&mut self, now: i64) -> Option<usize> {
        let at = self.missing()?;
        self.slots[at] = Slot::Nothing;
        self.last_at = now;
        self.check(now);
        Some(at)
    }

    /// „Fertig“: ends now.
    pub fn finish(&mut self, now: i64) {
        self.done_at = Some(now);
        self.ask = None;
    }

    /// All needed places there: the end – at once when weapon set II is there too, else after a moment.
    fn check(&mut self, now: i64) {
        if self.missing().is_some() {
            return;
        }
        let second = self.slots[10] != Slot::Empty && self.slots[11] != Slot::Empty;
        let end = if second { now } else { now + GRACE_MS };
        self.done_at = Some(self.done_at.map_or(end, |d| d.min(end)));
    }

    /// For the card: every place (kept, empty, nothing, taken), the question, the last kept, the place
    /// still empty (shown after a while), all needed there (the moment for set II), done.
    pub fn json(&self, now: i64) -> serde_json::Value {
        let filled = (0..NEEDED).filter(|i| self.slots[*i] != Slot::Empty).count();
        let show_missing = self.ask.is_none() && (filled >= MISSING_AFTER || now - self.last_at >= MISSING_IDLE_MS);
        let state = |s: Slot| match s {
            Slot::Empty => "empty",
            Slot::Kept => "kept",
            Slot::Nothing => "nothing",
            Slot::Taken => "taken",
        };
        serde_json::json!({
            "slots": STEPS.iter().zip(self.slots.iter()).enumerate().map(|(i, (p, s))| serde_json::json!({ "p": p, "s": state(*s), "free": i >= NEEDED })).collect::<Vec<_>>(),
            "ask": self.ask.as_ref().map(|a| serde_json::json!({ "kind": a.kind, "name": a.name })),
            "saved": self.saved.as_ref().map(|(p, n)| serde_json::json!({ "place": p, "name": n })),
            "notGear": self.not_gear,
            "missing": self.missing().filter(|_| show_missing).map(|i| STEPS[i]),
            "complete": self.missing().is_none() && self.active(now),
            "done": !self.active(now),
            "kept": self.kept(),
            "needed": NEEDED,
            "filled": filled,
        })
    }
}

/// The offer on the card („🎒 Ausrüstung in 1 Minute einrichten?“): once, after the first start's
/// questions and tour, while PoE2 runs, when this character has hardly anything kept.
pub fn offer_due(asked: bool, first_start_busy: bool, game: bool, kept: usize, running: bool) -> bool {
    !asked && !first_start_busy && game && kept < 2 && !running
}

#[cfg(test)]
mod tests {
    use super::super::items::parse;
    use super::*;

    fn it(class: &str, name: &str, lines: &str) -> Item {
        parse(&format!("Gegenstandsklasse: {class}\nSeltenheit: Selten\n{name}\nX\n--------\nGegenstandsstufe: 20\n--------\n{lines}")).unwrap()
    }

    #[test]
    fn every_piece_finds_its_place_by_its_class() {
        let r = Run::new(0);
        let helm = it("Helme", "Kopf", "+20 zu maximalem Leben\n");
        let ring = it("Ringe", "Spule", "+16 zu maximalem Leben\n");
        let boots = it("Stiefel", "Lauf", "20% erhöhte Bewegungsgeschwindigkeit\n");
        let wand = it("Zauberstäbe", "Funke", "+1 zu Stufe aller Zauberfertigkeiten\n");
        let shield = it("Schilde", "Wall", "+20 zu maximalem Leben\n");
        let en_gloves = parse("Item Class: Gloves\nRarity: Rare\nGrip\nX\n--------\nItem Level: 20\n--------\n+20 to maximum Life\n").unwrap();
        let fr_belt = parse("Classe d'objet: Ceintures\nRareté: Rare\nLien\nX\n--------\nNiveau de l'objet: 20\n--------\n+20 à la Vie maximale\n").unwrap();
        assert_eq!(r.place_for(&helm), Took::Place(0));
        assert_eq!(r.place_for(&boots), Took::Place(3));
        assert_eq!(r.place_for(&en_gloves), Took::Place(2));
        assert_eq!(r.place_for(&fr_belt), Took::Place(4));
        assert_eq!(r.place_for(&ring), Took::Ask, "a ring: left or right?");
        assert_eq!(r.place_for(&wand), Took::Ask, "a weapon: set I or II?");
        assert_eq!(r.place_for(&shield), Took::Ask);
        assert_eq!(key("ring1", &ring), "ringe#1");
        assert_eq!(key("ring2", &ring), "ringe#2");
        assert_eq!(key("set1main", &wand), "set1:main");
        assert_eq!(key("set1off", &wand), "set1:off");
        assert_eq!(key("set2off", &shield), "set2:off");
        assert_eq!(key("helm", &helm), helm.slot());
        // Freeing a place on „Trage nichts“: only the piece of that place.
        assert!(holds("helm", &helm.slot(), &helm.text) && !holds("helm", &boots.slot(), &boots.text));
        assert!(holds("ring2", "ringe#2", &ring.text) && !holds("ring1", "ringe#2", &ring.text));
        // A flask or charm: recognised, no place; a gem or currency: nothing one wears.
        let flask = parse("Gegenstandsklasse: Lebensfläschchen\nSeltenheit: Normal\nGroßes Lebensfläschchen\n--------\nGegenstandsstufe: 20\n").unwrap();
        assert_eq!((kind(&flask), r.place_for(&flask)), (None, Took::Flask));
        let orb = parse("Gegenstandsklasse: Stapelbare Währung\nSeltenheit: Währung\nSphäre der Verwandlung\n--------\nStapelgröße: 1/20\n").unwrap();
        assert_eq!(r.place_for(&orb), Took::NotGear);
    }

    #[test]
    fn a_forgotten_setup_ends_and_the_item_check_is_back() {
        let mut r = Run::new(1_000);
        assert!(r.active(1_000 + IDLE_END_MS - 1) && !r.active(1_000 + IDLE_END_MS), "no copy for three minutes");
        // Copies go on (each one counts as going on) – but never longer than a quarter of an hour.
        r.last_at = 1_000 + MAX_MS - 10;
        assert!(r.active(1_000 + MAX_MS - 1) && !r.active(1_000 + MAX_MS));
    }

    #[test]
    fn any_order_asks_only_rings_and_weapons() {
        let mut r = Run::new(0);
        let ring = it("Ringe", "Spule", "+16 zu maximalem Leben\n");
        let wand = it("Zauberstäbe", "Funke", "+1 zu Stufe aller Zauberfertigkeiten\n");
        let shield = it("Schilde", "Wall", "+20 zu maximalem Leben\n");
        let staff = it("Kampfstäbe", "Stock", "+20 zu maximalem Leben\n");
        assert_eq!(staff.hands(), Hands::Two);
        // Boots first, then the helmet: any order.
        r.place(3, "Lauf", None, 1);
        r.place(0, "Kopf", None, 2);
        assert_eq!((r.kept(), r.missing()), (2, Some(1)));
        // One ring kept: the next ring goes to the other side without a question.
        r.place(6, "Spule", Some(&ring), 3);
        assert_eq!(r.place_for(&ring), Took::Place(7));
        // A one-handed wand in set I: the main hand; a second wand: the off hand; a shield: the off hand.
        assert_eq!(r.weapon_place(1, &wand), 8);
        r.place(8, "Funke", Some(&wand), 4);
        assert_eq!(r.weapon_place(1, &wand), 9);
        assert_eq!(r.weapon_place(1, &shield), 9);
        // A two-hander takes its set's off hand.
        r.place(8, "Stock", Some(&staff), 5);
        assert_eq!(r.slots[9], Slot::Taken);
        r.place(8, "Funke", Some(&wand), 6);
        assert_eq!(r.slots[9], Slot::Empty, "a one-hander again: the off hand is free again");
        assert!(r.active(6) && r.done_at.is_none());
        // „Noch leer“: only after a while (6 places, or 20 s without a copy).
        assert!(r.json(7)["missing"].is_null());
        assert_eq!(r.json(6 + MISSING_IDLE_MS)["missing"], "body");
        assert_eq!(r.nothing(7), Some(1), "Trage nichts: the body armour");
        assert_eq!(r.slots[1], Slot::Nothing);
    }

    #[test]
    fn the_round_ends_when_all_needed_places_are_there() {
        let mut r = Run::new(0);
        for at in 0..8 {
            r.place(at, "x", None, 10);
        }
        r.place(8, "x", None, 10);
        assert!(r.done_at.is_none(), "the off hand still missing");
        r.nothing(20);
        // All needed there: weapon set II may still come for a moment …
        assert_eq!(r.done_at, Some(20 + GRACE_MS));
        let j = r.json(25);
        assert!(j["complete"] == true && j["done"] == false && r.active(25));
        // … and with it the round ends at once.
        r.place(10, "y", None, 30);
        r.place(11, "z", None, 40);
        assert_eq!(r.done_at, Some(40));
        assert!(!r.active(40) && r.json(40)["done"] == true);
        // Without set II: by itself after the moment, or „Fertig“.
        let mut q = Run::new(0);
        for at in 0..10 {
            q.place(at, "x", None, 0);
        }
        assert!(q.active(GRACE_MS - 1) && !q.active(GRACE_MS));
        q.finish(5);
        assert!(!q.active(5));
        let j = q.json(5);
        assert_eq!((j["kept"].as_u64(), j["needed"].as_u64(), j["slots"].as_array().map(Vec::len)), (Some(10), Some(10), Some(12)));
        assert_eq!(j["slots"][10]["free"], true, "weapon set II is no place the setup waits for");
        // The offer: once, after the first start, while PoE2 runs, for a character with little kept.
        assert!(offer_due(false, false, true, 0, false));
        assert!(!offer_due(true, false, true, 0, false) && !offer_due(false, true, true, 0, false));
        assert!(!offer_due(false, false, false, 0, false) && !offer_due(false, false, true, 5, false) && !offer_due(false, false, true, 0, true));
    }
}
