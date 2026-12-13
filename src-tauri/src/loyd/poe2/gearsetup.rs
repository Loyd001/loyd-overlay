//! 2.1.51 „Ausrüstung in 1 Minute einrichten“: a guided round through the places a character wears.
//! The card asks for one place at a time („Fahr über deinen Helm und drück Strg+C“); the copy that
//! comes next is kept for that place (as 📌 would) and the next place is asked. „Trage nichts“ skips a
//! place (and frees it). Flasks and charms are not asked. Afterwards the item check compares with the
//! real gear; changing a piece later: Strg+C + 📌 as before.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use super::items::{Hands, Item, Twice};

/// The places in the order asked (the inventory from top to bottom, then the weapon sets).
pub const STEPS: [&str; 12] = ["helm", "body", "gloves", "boots", "belt", "amulet", "ring1", "ring2", "set1main", "set1off", "set2main", "set2off"];

/// Settings: the offer after the first start was answered (Los or Später) – not again by itself.
pub const ASKED_KEY: &str = "loyd.poe2.gearSetupAsked";

/// How long „✓ Ausrüstung eingerichtet“ stays on the card.
pub const DONE_SHOWN_MS: i64 = 10_000;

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

/// Does this piece belong into `step`? A one-handed weapon may go into the off hand (two weapons).
pub fn fits(step: &str, item: &Item) -> bool {
    if !item.wearable() {
        return false;
    }
    match (step, kind(item)) {
        ("ring1" | "ring2", Some("ring")) => true,
        ("set1main" | "set2main", Some("weapon")) => true,
        ("set1off" | "set2off", Some("off")) => true,
        ("set1off" | "set2off", Some("weapon")) => item.one_handed_weapon(),
        (s, Some(k)) => s == k,
        _ => false,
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

/// Is the kept piece under `key` the one `step` asks for (to free it on „Trage nichts“)?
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

/// One round of the setup.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Run {
    /// The place asked now (index into STEPS); STEPS.len(): done.
    pub step: usize,
    /// The last piece kept: (its place, its name).
    pub saved: Option<(usize, String)>,
    /// The last copy did not fit the place asked (its kind, or "" for something not worn).
    pub wrong: Option<String>,
    /// How many places got a piece.
    pub kept: usize,
    /// When it ended (all places asked) – „✓ eingerichtet“ for a moment.
    pub done_at: Option<i64>,
}

impl Run {
    pub fn active(&self) -> bool {
        self.step < STEPS.len()
    }

    pub fn place(&self) -> Option<&'static str> {
        STEPS.get(self.step).copied()
    }

    /// On to the next place. After a two-handed weapon its set's off hand is skipped (both hands
    /// taken); after a bow the off hand asks for the quiver as usual.
    pub fn next(&mut self, after: Option<&Item>, now: i64) {
        let was = self.place();
        self.step += 1;
        if let (Some("set1main" | "set2main"), Some(it)) = (was, after) {
            if it.hands() == Hands::Two {
                self.step += 1;
            }
        }
        if !self.active() {
            self.step = STEPS.len();
            self.done_at = Some(now);
        }
    }

    /// „← Zurück“: the place before (never before the first).
    pub fn back(&mut self) {
        self.step = self.step.saturating_sub(1);
        self.wrong = None;
        self.done_at = None;
    }

    /// For the card: the step (1-based), the total, the place asked, the last kept, a wrong copy.
    pub fn json(&self, now: i64) -> serde_json::Value {
        serde_json::json!({
            "n": (self.step + 1).min(STEPS.len()),
            "total": STEPS.len(),
            "place": self.place(),
            "saved": self.saved.as_ref().map(|(s, name)| serde_json::json!({ "place": STEPS[*s], "name": name })),
            "wrong": self.wrong,
            "done": self.done_at.is_some_and(|d| now - d < DONE_SHOWN_MS),
            "kept": self.kept,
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
    fn every_place_takes_its_own_kind() {
        let helm = it("Helme", "Kopf", "+20 zu maximalem Leben\n");
        let ring = it("Ringe", "Spule", "+16 zu maximalem Leben\n");
        let boots = it("Stiefel", "Lauf", "20% erhöhte Bewegungsgeschwindigkeit\n");
        let wand = it("Zauberstäbe", "Funke", "+1 zu Stufe aller Zauberfertigkeiten\n");
        let shield = it("Schilde", "Wall", "+20 zu maximalem Leben\n");
        let en_gloves = parse("Item Class: Gloves\nRarity: Rare\nGrip\nX\n--------\nItem Level: 20\n--------\n+20 to maximum Life\n").unwrap();
        let fr_belt = parse("Classe d'objet: Ceintures\nRareté: Rare\nLien\nX\n--------\nNiveau de l'objet: 20\n--------\n+20 à la Vie maximale\n").unwrap();
        assert!(fits("helm", &helm) && !fits("body", &helm) && !fits("ring1", &helm));
        assert!(fits("ring1", &ring) && fits("ring2", &ring) && !fits("amulet", &ring));
        assert!(fits("boots", &boots) && fits("gloves", &en_gloves) && fits("belt", &fr_belt));
        assert!(fits("set1main", &wand) && fits("set1off", &wand), "a one-handed wand may go to the off hand");
        assert!(fits("set1off", &shield) && !fits("set1main", &shield));
        assert_eq!(key("ring1", &ring), "ringe#1");
        assert_eq!(key("ring2", &ring), "ringe#2");
        assert_eq!(key("set1main", &wand), "set1:main");
        assert_eq!(key("set1off", &wand), "set1:off");
        assert_eq!(key("set2off", &shield), "set2:off");
        assert_eq!(key("helm", &helm), helm.slot());
        // Freeing a place on „Trage nichts“: only the piece of that place.
        assert!(holds("helm", &helm.slot(), &helm.text) && !holds("helm", &boots.slot(), &boots.text));
        assert!(holds("ring2", "ringe#2", &ring.text) && !holds("ring1", "ringe#2", &ring.text));
        // A flask is never asked.
        let flask = parse("Gegenstandsklasse: Lebensfläschchen\nSeltenheit: Normal\nGroßes Lebensfläschchen\n--------\nGegenstandsstufe: 20\n").unwrap();
        assert_eq!(kind(&flask), None);
    }

    #[test]
    fn the_round_goes_place_by_place() {
        let mut r = Run::default();
        assert!(r.active() && r.place() == Some("helm"));
        for _ in 0..8 {
            r.next(None, 0);
        }
        assert_eq!(r.place(), Some("set1main"));
        // A two-hander takes both hands: the off hand of that set is not asked.
        let staff = parse("Gegenstandsklasse: Kampfstäbe\nSeltenheit: Selten\nStock\nX\n--------\nGegenstandsstufe: 20\n--------\n+20 zu maximalem Leben\n").unwrap();
        assert_eq!(staff.hands(), Hands::Two);
        r.next(Some(&staff), 0);
        assert_eq!(r.place(), Some("set2main"));
        r.back();
        assert_eq!(r.place(), Some("set1off"), "back: the place before");
        r.next(None, 0);
        r.next(None, 0);
        r.next(None, 1_000);
        assert!(!r.active() && r.done_at == Some(1_000));
        let j = r.json(5_000);
        assert_eq!((j["n"].as_u64(), j["total"].as_u64(), j["done"].as_bool()), (Some(12), Some(12), Some(true)));
        assert_eq!(r.json(1_000 + DONE_SHOWN_MS)["done"], false);
        // The offer: once, after the first start, while PoE2 runs, for a character with little kept.
        assert!(offer_due(false, false, true, 0, false));
        assert!(!offer_due(true, false, true, 0, false) && !offer_due(false, true, true, 0, false));
        assert!(!offer_due(false, false, false, 0, false) && !offer_due(false, false, true, 5, false) && !offer_due(false, false, true, 0, true));
    }
}
