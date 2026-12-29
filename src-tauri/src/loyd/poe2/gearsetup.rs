//! 2.1.51 „Ausrüstung in 1 Minute einrichten“: the pieces a character wears, kept for the item check.
//! 2.1.51b (TEST-51: a fixed order was missed – Loyd copied any piece and got „Das passt nicht hierher“):
//! any order. The player copies each worn piece (Strg+C); its place comes from the game's item class.
//! 2.3.1 (report #46: „die Waffen werden nicht als ausgerüstet erkannt“, a witch with a sceptre in the simple view):
//! every weapon was asked for (set I or II), and the question showed only in the notes overlay – which the simple view
//! does not have. Unanswered, the weapon was lost. Now a piece is kept at once: a weapon in set I while it fits there
//! („doch Set II?“), a ring on the left hand first; asked only when set I is taken – and then it is kept in set II
//! meanwhile. All of it is said at the top of the game too (`note`), in every view. Flasks and charms are recognised and kept but are no place the setup waits for.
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

/// 2.3.1: how long „Einrichten beendet – der Item-Check ist wieder da“ shows over the game.
pub const OVER_SHOWN_MS: i64 = 6_000;

/// How long „✓ Ausrüstung eingerichtet“ stays on the card.
pub const DONE_SHOWN_MS: i64 = 10_000;
/// „Doch Set II?“ stays at least this long – also when the next piece is copied, or the round ends.
pub const RATHER_MS: i64 = 9_000;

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

/// A copy asked about: a weapon („set I or II?“). 2.4.0: rings are never asked about – kept at once, see `Run::ring_place`.
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub kind: &'static str,
    pub name: String,
    pub text: String,
    /// 2.3.1: where it is kept meanwhile (None: no free place – the question stays until it is answered).
    pub at: Option<usize>,
}

/// What a copy means for the setup.
#[derive(Debug, Clone, PartialEq)]
pub enum Took {
    /// Kept at this place.
    Place(usize),
    /// 2.3.1: a weapon or ring kept at this place by itself – „doch Set II?“.
    Auto(usize),
    /// A weapon with no room in set I: the two buttons.
    Ask,
    /// A flask or charm: recognised, kept, no place waited for.
    Flask,
    /// Not a piece one wears.
    NotGear,
}

/// A name for a button: at most `max` letters, cut at a word.
fn short_name(name: &str, max: usize) -> String {
    if name.chars().count() <= max {
        return name.to_string();
    }
    let cut: String = name.chars().take(max).collect();
    let at = cut.rfind([' ', '-']).filter(|i| *i >= 4).unwrap_or(cut.len());
    format!("{}…", cut[..at].trim_end())
}

/// One round of the setup.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Run {
    pub slots: [Slot; 12],
    /// The question shown (the newest); `more`: older ones still without a place.
    pub ask: Option<Ask>,
    pub more: Vec<Ask>,
    /// 2.3.1: the weapons kept this round (set I main, off, set II main, off): what fits beside them.
    pub held: [Option<Item>; 4],
    /// 2.3.1: the last weapon or ring kept by itself – it can still go to the other set or hand.
    pub last: Option<usize>,
    /// Its name, until when it is offered for sure (`RATHER_MS`), and whether another piece came since (then only until then).
    pub last_name: String,
    pub last_until: i64,
    pub last_over: bool,
    /// The one kept by itself before it, while its time runs (Loyd: „verschwindet zu schnell“ – the next piece was copied).
    pub before: Option<(usize, String, i64)>,
    /// 2.4.0 (report #49): the hand (6 or 7) the last ring of this round went to – a third one takes the other hand.
    pub ring: Option<usize>,
    /// 2.4.0: the ring that was in the last one's place – „Doch rechter Ring?“ brings it back.
    pub ring_out: Option<super::items::Item>,
    /// 2.4.0: the last copy was the ring kept already at this place – „Trägst du zwei gleiche?“ (never kept twice by itself).
    pub twin: Option<(usize, super::items::Item)>,
    /// 2.3.1: „Einrichten beenden“ pressed.
    pub stopped: Option<i64>,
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
        self.over_at().is_none_or(|t| now < t)
    }

    /// 2.3.1: when it ends (or ended), as things stand: „Einrichten beenden“, all there, forgotten, or too long.
    pub fn over_at(&self) -> Option<i64> {
        let done = self.done_at.filter(|_| !self.open());
        [self.stopped, done, Some(self.last_at + IDLE_END_MS), Some(self.started + MAX_MS)].into_iter().flatten().min()
    }

    /// 2.3.1: a question about a piece that has no place yet – the round does not end over it.
    fn open(&self) -> bool {
        self.ask.iter().chain(&self.more).any(|a| a.at.is_none())
    }

    /// 2.3.1: does the piece fit into set `set` beside what was kept there this round? Its place then.
    pub fn fits_set(&self, set: u8, item: &Item) -> Option<usize> {
        let (main, off) = if set == 2 { (10, 11) } else { (8, 9) };
        let free = |i: usize| matches!(self.slots[i], Slot::Empty | Slot::Nothing);
        let (m, o) = (self.held[main - 8].as_ref(), self.held[off - 8].as_ref());
        let fits = |ok: bool, at: usize| ok.then_some(at);
        if item.off_hand() {
            return fits(free(off) && super::items::off_hand_blocked(m.map(Item::hands), item).is_none(), off);
        }
        match item.hands() {
            Hands::Two => fits(free(main) && free(off), main),
            Hands::Bow => fits(free(main) && (free(off) || o.is_some_and(Item::quiver)), main),
            Hands::One if free(main) => fits(!o.is_some_and(Item::quiver), main),
            Hands::One => fits(free(off) && m.is_some_and(Item::one_handed_weapon), off),
        }
    }

    /// 2.3.1: a copy asked about; an older question without a place waits behind it.
    pub fn asked(&mut self, ask: Ask, now: i64) {
        self.drop_ask();
        self.twin = None;
        self.ask = Some(ask);
        self.not_gear = false;
        self.last_at = now;
    }

    /// The question goes; one whose piece has no place yet is kept for later.
    fn drop_ask(&mut self) {
        if let Some(a) = self.ask.take().filter(|a| a.at.is_none()) {
            self.more.retain(|x| x.text != a.text);
            self.more.push(a);
        }
    }

    /// Answered: this question is gone, an older one comes back.
    pub fn answered(&mut self, text: &str, now: i64) {
        // All was there before the answer: a moment for it, not over at once.
        self.done_at = self.done_at.map(|d| d.max(now + DONE_SHOWN_MS));
        self.last_at = now;
        self.more.retain(|a| a.text != text);
        if self.ask.as_ref().is_some_and(|a| a.text == text) {
            self.ask = None;
        }
        if self.ask.is_none() {
            self.ask = self.more.pop();
        }
    }

    /// The place `at` is free again (its piece went to the other set).
    pub fn free(&mut self, at: usize) {
        self.slots[at] = Slot::Empty;
        if at >= 8 {
            self.held[at - 8] = None;
        }
        if (at == 8 || at == 10) && self.slots[at + 1] == Slot::Taken {
            self.slots[at + 1] = Slot::Empty;
        }
    }

    /// Both hands of set `set` swapped (a sceptre beside a wand: `super::wear_into`).
    pub fn swap_hands(&mut self, set: u8) {
        let m = if set == 2 { 10 } else { 8 };
        self.slots.swap(m, m + 1);
        self.held.swap(m - 8, m - 7);
        for l in self.last.iter_mut().chain(self.before.iter_mut().map(|b| &mut b.0)).filter(|l| **l == m || **l == m + 1) {
            *l = if *l == m { m + 1 } else { m };
        }
        self.saved = self.saved.take().map(|(p, n)| if p == STEPS[m] { (STEPS[m + 1].into(), n) } else if p == STEPS[m + 1] { (STEPS[m].into(), n) } else { (p, n) });
    }

    /// Set I and set II swapped.
    pub fn swap_sets(&mut self) {
        for i in 0..2 {
            self.slots.swap(8 + i, 10 + i);
            self.held.swap(i, 2 + i);
        }
        if let Some(b) = self.before.as_mut().filter(|b| b.0 >= 8) {
            b.0 = if b.0 < 10 { b.0 + 2 } else { b.0 - 2 };
        }
    }

    pub fn kept(&self) -> usize {
        self.slots.iter().filter(|s| **s == Slot::Kept).count()
    }

    /// The first needed place still empty.
    pub fn missing(&self) -> Option<usize> {
        (0..NEEDED).find(|i| self.slots[*i] == Slot::Empty)
    }

    /// Where a copy goes. A ring: the free side; a weapon: set I while it fits there, else asked (2.3.1).
    pub fn place_for(&self, item: &Item) -> Took {
        if !item.wearable() {
            return Took::NotGear;
        }
        if item.flask().is_some() {
            return Took::Flask;
        }
        match kind(item) {
            Some("ring") => Took::Auto(self.ring_place()),
            Some("weapon" | "off") => self.fits_set(1, item).map_or(Took::Ask, Took::Auto),
            Some(k) => Took::Place(index(k)),
            None => Took::NotGear,
        }
    }

    /// 2.4.0 (report #49 „Ringe werden nicht angenommen“): a ring's hand, never asked – the first left, the second right;
    /// both there: the one kept longer makes room (one wears two). „Doch rechter Ring?“ changes it.
    pub fn ring_place(&self) -> usize {
        let is = |s: Slot| [6, 7].into_iter().find(|i| self.slots[*i] == s);
        is(Slot::Empty).or_else(|| is(Slot::Nothing)).unwrap_or(if self.ring == Some(6) { 7 } else { 6 })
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
        self.twin = None;
        if at == 6 || at == 7 {
            self.ring = Some(at);
        }
        if at >= 8 {
            self.held[at - 8] = item.cloned();
            // As `super::wear_into` keeps them: what cannot be held together goes.
            let (m, o) = if at % 2 == 0 { (at, at + 1) } else { (at - 1, at) };
            if let (Some(a), Some(b)) = (&self.held[m - 8], &self.held[o - 8]) {
                if super::items::clash(a, b) {
                    self.free(if at == m { o } else { m });
                    self.slots[at] = Slot::Kept;
                }
            }
        }
        if at == 8 || at == 10 {
            let off = at + 1;
            match item.map(Item::hands) {
                Some(Hands::Two) => {
                    self.slots[off] = Slot::Taken;
                    self.held[off - 8] = None;
                }
                _ if self.slots[off] == Slot::Taken => self.slots[off] = Slot::Empty,
                _ => {}
            }
        }
        self.saved = Some((STEPS[at].to_string(), name.to_string()));
        self.another(Some(at));
        self.drop_ask();
        self.ask = self.more.pop();
        self.not_gear = false;
        self.last_at = now;
        self.check(now);
    }

    /// Another piece was kept (at `at`): the offer for the one before stays until its time is over.
    fn another(&mut self, at: Option<usize>) {
        self.last_over = true;
        if self.last == at {
            self.last = None;
        }
        self.before = self.before.take().filter(|b| Some(b.0) != at);
    }

    /// The pieces kept by themselves that can still go over now: (place, name, other than the one said on the line) – the
    /// newest first.
    pub fn rather(&self, now: i64) -> Vec<(usize, &str, bool)> {
        let last = self.last.filter(|_| !self.last_over || now < self.last_until).map(|at| (at, self.last_name.as_str(), self.last_over));
        let before = self.before.as_ref().filter(|b| now < b.2).map(|b| (b.0, b.1.as_str(), true));
        last.into_iter().chain(before).filter(|(at, _, _)| self.slots[*at] == Slot::Kept).collect()
    }

    /// The older of the two is meant: it becomes the last one.
    pub fn pick_before(&mut self) {
        if let Some((at, name, until)) = self.before.take() {
            self.before = self.last.map(|l| (l, std::mem::take(&mut self.last_name), self.last_until));
            (self.last, self.last_name, self.last_until) = (Some(at), name, until);
        }
    }

    /// A flask or charm: said, no place.
    pub fn flask(&mut self, name: &str, now: i64) {
        self.saved = Some(("flask".into(), name.into()));
        self.twin = None;
        self.another(None);
        self.drop_ask();
        self.ask = self.more.pop();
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
        self.stopped = Some(now);
        self.drop_ask();
    }

    /// 2.3.1: what the game shows at its top while the setup runs (Ctrl+C brings no item window then – it says why), and
    /// shortly after: (the small line, the line, the buttons (words, op), good news).
    pub fn note(&self, now: i64, lang: &str) -> Option<Note> {
        let t = |de: &str, en: &str, fr: &str| match lang { "en" => en, "fr" => fr, _ => de }.to_string();
        if let Some(over) = self.over_at().filter(|o| *o <= now) {
            // The offer „Doch Set II?“ keeps its time, also when the round ended with this piece.
            let rather = self.rather_buttons(now, lang);
            if now - over >= OVER_SHOWN_MS && (rather.is_empty() || now >= self.last_until.max(self.before.as_ref().map_or(0, |b| b.2))) {
                return None;
            }
            // Never lost without a word: a weapon that had no place and got no answer.
            let left = self.ask.iter().chain(&self.more).filter(|a| a.at.is_none()).map(|a| a.name.as_str()).next();
            return Some(Note {
                head: t("Einrichten beendet – der Item-Check ist wieder da.", "Setup ended – the item check is back.", "Configuration terminée – la vérif. d’objet est de retour."),
                text: match left {
                    Some(n) => t("Nicht gespeichert, kein Platz frei: {n}", "Not saved, no free place: {n}", "Pas enregistré, aucune place libre : {n}").replace("{n}", n),
                    None => t("✓ {k} Teile gespeichert", "✓ {k} pieces saved", "✓ {k} pièces enregistrées").replace("{k}", &self.kept().to_string()),
                },
                buttons: rather,
                ok: left.is_none(),
            });
        }
        let head = t("Ausrüstung einrichten läuft – so lange macht der Item-Check Pause.", "Gear setup is running – the item check pauses meanwhile.", "Configuration de l’équipement en cours – la vérif. d’objet attend.");
        let stop = (t("Einrichten beenden", "End setup", "Terminer"), "stop");
        let filled = (0..NEEDED).filter(|i| self.slots[*i] != Slot::Empty).count();
        let place = |at: usize| match at {
            6 => t("linker Ring", "left ring", "anneau gauche"),
            7 => t("rechter Ring", "right ring", "anneau droit"),
            8 | 9 => t("Set I", "set I", "set I"),
            10 | 11 => t("Set II", "set II", "set II"),
            _ => String::new(),
        };
        let (text, mut buttons) = if let Some(a) = &self.ask {
            let q = t("{n} – Set I oder Set II?", "{n} – set I or set II?", "{n} – set I ou set II ?");
            (q.replace("{n}", &a.name), vec![(place(8), "set1"), (place(10), "set2")])
        } else if let Some((at, _)) = &self.twin {
            let q = t("Schon da: {p}. Trägst du zwei gleiche?", "Already there: {p}. Wearing two the same?", "Déjà là : {p}. Tu en portes deux pareils ?");
            (q.replace("{p}", &place(*at)), vec![(t("Ja, zwei gleiche", "Yes, two the same", "Oui, deux pareils"), "twin")])
        } else if self.not_gear {
            (t("Das trägst du nicht – fahr über ein Teil in deiner Ausrüstung.", "You don’t wear that – hover over a piece of your gear.", "Tu ne portes pas ça – survole une pièce de ton équipement."), Vec::new())
        } else if self.missing().is_none() {
            (t("✓ Alles da. Zweites Waffenset? Auch Strg+C.", "✓ All there. Second weapon set? Ctrl+C too.", "✓ Tout est là. Deuxième set d’armes ? Ctrl+C aussi."), Vec::new())
        } else if let Some((p, n)) = &self.saved {
            let at = STEPS.iter().position(|s| s == p);
            let place = at.map(place).filter(|p| !p.is_empty());
            let line = match place {
                Some(p) => t("✓ Gespeichert in {p}: {n}", "✓ Saved in {p}: {n}", "✓ Enregistré ({p}) : {n}").replace("{p}", &p),
                None => t("✓ Gespeichert: {n}", "✓ Saved: {n}", "✓ Enregistré : {n}"),
            };
            (format!("{} · {filled}/{NEEDED}", line.replace("{n}", n)), self.rather_buttons(now, lang))
        } else {
            (t("Fahr über jedes Teil, das du trägst, und drück Strg+C.", "Hover over every piece you wear and press Ctrl+C.", "Survole chaque pièce portée et appuie sur Ctrl+C."), Vec::new())
        };
        // A place still empty after a while: „Trage nichts“ – also without the notes overlay.
        let mut text = text;
        if let Some(m) = self.missing().filter(|_| self.ask.is_none() && self.twin.is_none() && self.rather(now).is_empty() && (filled >= MISSING_AFTER || now - self.last_at >= MISSING_IDLE_MS) && filled > 0) {
            text = t("Noch leer: {p} – trägst du da nichts?", "Still empty: {p} – wearing nothing there?", "Encore vide : {p} – rien là ?").replace("{p}", &place_name(STEPS[m], lang));
            buttons = vec![(t("Trage nichts", "Wearing nothing", "Rien"), "nothing")];
        }
        // Two offers beside it: the short word, so that nothing is cut off.
        buttons.push(if buttons.len() > 1 && self.ask.is_none() { (t("Beenden", "End", "Terminer"), "stop") } else { stop });
        Some(Note { head, text, buttons, ok: false })
    }

    /// „Doch Set II?“ for each piece that can still go over; with its name when the line says another one.
    fn rather_buttons(&self, now: i64, lang: &str) -> Vec<(String, &'static str)> {
        let t = |de: &str, en: &str, fr: &str| match lang { "en" => en, "fr" => fr, _ => de }.to_string();
        self.rather(now)
            .into_iter()
            .map(|(at, name, other)| {
                let to = match at {
                    6 => t("rechter Ring", "right ring", "anneau droit"),
                    7 => t("linker Ring", "left ring", "anneau gauche"),
                    8 | 9 => t("Set II", "set II", "set II"),
                    _ => t("Set I", "set I", "set I"),
                };
                let words = if other { t("{n}: doch {p}?", "{n}: rather {p}?", "{n} : plutôt {p} ?") } else { t("Doch {p}?", "Rather {p}?", "Plutôt {p} ?") };
                (words.replace("{p}", &to).replace("{n}", &short_name(name, 12)), if self.last == Some(at) { "other" } else { "other2" })
            })
            .collect()
    }

    /// 2.3.1: a piece kept by itself: it can still go to the other set or hand – for at least `RATHER_MS`.
    pub fn auto(&mut self, at: usize, name: &str, now: i64) {
        if let Some(l) = self.last.filter(|l| *l != at && now < self.last_until) {
            self.before = Some((l, std::mem::take(&mut self.last_name), self.last_until));
        }
        (self.last, self.last_name, self.last_until, self.last_over) = (Some(at), name.to_string(), now + RATHER_MS, false);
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
        let show_missing = self.ask.is_none() && self.twin.is_none() && (filled >= MISSING_AFTER || now - self.last_at >= MISSING_IDLE_MS);
        let state = |s: Slot| match s {
            Slot::Empty => "empty",
            Slot::Kept => "kept",
            Slot::Nothing => "nothing",
            Slot::Taken => "taken",
        };
        serde_json::json!({
            "slots": STEPS.iter().zip(self.slots.iter()).enumerate().map(|(i, (p, s))| serde_json::json!({ "p": p, "s": state(*s), "free": i >= NEEDED })).collect::<Vec<_>>(),
            // 2.3.1: the last weapon or ring kept by itself – „doch Set II?“ ("set1", "ring1" …: where it is).
            "auto": self.rather(now).first().filter(|r| !r.2).map(|(at, _, _)| match at { 6 => "ring1", 7 => "ring2", 8 | 9 => "set1", _ => "set2" }),
            "ask": self.ask.as_ref().map(|a| serde_json::json!({ "kind": a.kind, "name": a.name })),
            "saved": self.saved.as_ref().map(|(p, n)| serde_json::json!({ "place": p, "name": n })),
            // 2.4.0: the same ring again – „zwei gleiche?“ ("ring1", "ring2": where it is).
            "twin": self.twin.as_ref().map(|(at, _)| STEPS[*at]),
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

/// 2.3.1: what `Run::note` says.
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub head: String,
    pub text: String,
    pub buttons: Vec<(String, &'static str)>,
    pub ok: bool,
}

/// A place's name for the note.
pub fn place_name(step: &str, lang: &str) -> String {
    let n = match step {
        "helm" => ["Helm", "helmet", "casque"],
        "body" => ["Körperrüstung", "body armour", "armure"],
        "gloves" => ["Handschuhe", "gloves", "gants"],
        "boots" => ["Stiefel", "boots", "bottes"],
        "belt" => ["Gürtel", "belt", "ceinture"],
        "amulet" => ["Amulett", "amulet", "amulette"],
        "ring1" => ["linker Ring", "left ring", "anneau gauche"],
        "ring2" => ["rechter Ring", "right ring", "anneau droit"],
        "set1main" | "set2main" => ["Waffe", "weapon", "arme"],
        _ => ["Nebenhand", "off hand", "main secondaire"],
    };
    n[match lang { "en" => 1, "fr" => 2, _ => 0 }].to_string()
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
        assert_eq!(r.place_for(&ring), Took::Auto(6), "2.3.1: the first ring left");
        assert_eq!(r.place_for(&wand), Took::Auto(8), "2.3.1: the first weapon in set I");
        assert_eq!(r.place_for(&shield), Took::Auto(9));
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
    fn weapons_go_to_set_one_while_they_fit() {
        let of = |class: &str| it(class, class, "+20 zu maximalem Leben\n");
        let (wand, sceptre, focus, shield) = (of("Zauberstäbe"), of("Zepter"), of("Fokusse"), of("Schilde"));
        let (bow, quiver, staff, two) = (of("Bögen"), of("Köcher"), of("Kampfstäbe"), of("Zweihandstreitkolben"));
        // Every pair in both orders: all in set I, no question.
        for (a, b) in [(&wand, &sceptre), (&sceptre, &focus), (&sceptre, &shield), (&wand, &focus), (&bow, &quiver)] {
            for (x, y) in [(a, b), (b, a)] {
                let mut r = Run::new(0);
                for i in [x, y] {
                    let Took::Auto(at) = r.place_for(i) else { panic!("{} then {}: asked", x.class, y.class) };
                    assert!(at == 8 || at == 9, "{} then {}", x.class, y.class);
                    r.place(at, &i.name, Some(i), 1);
                }
                assert_eq!((r.slots[8], r.slots[9]), (Slot::Kept, Slot::Kept));
                // Set I is taken now: only then a question; there is room in set II.
                for z in [&wand, &sceptre, &bow, &staff, &two, &shield] {
                    assert_eq!(r.place_for(z), Took::Ask, "{} after {} and {}", z.class, x.class, y.class);
                    assert!(r.fits_set(2, z).is_some());
                }
            }
        }
        // A two-hander fills set I; it does not fit beside a shield, nor a shield beside it, nor a wand beside a quiver.
        for t in [&staff, &two] {
            let mut r = Run::new(0);
            r.place(8, "t", Some(t), 1);
            assert_eq!((r.slots[9], r.place_for(&shield), r.place_for(&wand)), (Slot::Taken, Took::Ask, Took::Ask));
            let mut r = Run::new(0);
            r.place(9, "s", Some(&shield), 1);
            assert_eq!(r.place_for(t), Took::Ask);
        }
        let mut r = Run::new(0);
        r.place(9, "q", Some(&quiver), 1);
        assert_eq!((r.place_for(&wand), r.place_for(&bow)), (Took::Ask, Took::Auto(8)));
        // A druid's talisman takes both hands.
        let mut tal = of("Talismane");
        tal.hand = true;
        assert_eq!(tal.hands(), Hands::Two);
    }

    #[test]
    fn the_note_says_why_no_item_window_comes() {
        let helm = it("Helme", "Kopf", "+20 zu maximalem Leben\n");
        for l in ["de", "en", "fr"] {
            let mut r = Run::new(0);
            let n = r.note(10, l).unwrap();
            assert!(!n.head.is_empty() && n.head.chars().count() <= 75 && n.text.chars().count() <= 62, "{l}: {n:?}");
            assert_eq!(n.buttons.last().unwrap().1, "stop", "„Einrichten beenden“ always");
            r.place(0, "Kopf", Some(&helm), 20);
            // All three minutes long, to the end – and then that it is over.
            for t in [21, 60_000, 20 + IDLE_END_MS - 1] {
                let n = r.note(t, l).unwrap();
                assert!(r.active(t) && n.buttons.iter().any(|b| b.1 == "stop"), "{l} at {t}");
            }
            assert_eq!(r.note(60_000, l).unwrap().buttons[0].1, "nothing", "„Trage nichts“ also without the notes overlay");
            let end = 20 + IDLE_END_MS;
            assert!(!r.active(end));
            let n = r.note(end + 1, l).unwrap();
            assert!(n.ok && n.buttons.is_empty() && n.text.contains('1'));
            assert!(r.note(end + OVER_SHOWN_MS, l).is_none());
        }
        // A weapon without a place and without an answer: the setup does not end over it, and at the end it says so.
        let mut r = Run::new(0);
        for at in 0..12 {
            r.place(at, "x", None, 10);
        }
        assert!(!r.active(11));
        let mut r = Run::new(0);
        for at in 0..10 {
            r.place(at, "x", None, 10);
        }
        r.asked(Ask { kind: "weapon", name: "Fünfte".into(), text: "t".into(), at: None }, 20);
        assert!(r.active(10 + GRACE_MS + 1), "the question stays");
        r.place(0, "y", None, 30);
        assert_eq!(r.ask.as_ref().map(|a| a.name.as_str()), Some("Fünfte"), "also after another copy");
        r.finish(40);
        let n = r.note(41, "de").unwrap();
        assert!(!n.ok && n.text.contains("Fünfte"), "{n:?}");
    }

    /// Loyd's game test of 26.12.: „✓ Gespeichert in Set I · Doch Set II?“ was gone too soon – the next piece was copied.
    #[test]
    fn the_offer_stays_eight_seconds_whatever_comes_next() {
        let ops = |r: &Run, t: i64| r.note(t, "de").map(|n| n.buttons.iter().map(|b| (b.0.clone(), b.1)).collect::<Vec<_>>()).unwrap_or_default();
        let wand = it("Zauberstäbe", "Verkümmerter Zauberstab", "+1 zu Stufe aller Zauberfertigkeiten\n");
        let shield = it("Schilde", "Wall", "+20 zu maximalem Leben\n");
        let mut r = Run::new(0);
        r.place(8, &wand.name, Some(&wand), 1_000);
        r.auto(8, &wand.name, 1_000);
        assert_eq!(ops(&r, 1_100)[0], ("Doch Set II?".to_string(), "other"));
        // Alone it stays as long as nothing else comes.
        assert_eq!(ops(&r, 60_000)[0].1, "other");
        // The helmet half a second later: still there, now with the name.
        r.place(0, "Kopf", None, 1_500);
        for t in [1_500, 9_000, 1_000 + RATHER_MS - 1] {
            assert_eq!(ops(&r, t)[0], ("Verkümmerter…: doch Set II?".to_string(), "other"), "{t}");
        }
        assert!(ops(&r, 1_000 + RATHER_MS).iter().all(|b| b.1 != "other"));
        // The shield right after the wand: both can still go over.
        let mut r = Run::new(0);
        r.place(8, &wand.name, Some(&wand), 1_000);
        r.auto(8, &wand.name, 1_000);
        r.place(9, &shield.name, Some(&shield), 2_000);
        r.auto(9, &shield.name, 2_000);
        let o = ops(&r, 9_500);
        assert_eq!((o[0].1, o[1].1, o[2].1), ("other", "other2", "stop"), "{o:?}");
        assert!(o[0].0 == "Doch Set II?" && o[1].0.starts_with("Verkümmerter"), "{o:?}");
        r.pick_before();
        assert_eq!((r.last, r.last_name.as_str(), r.before.as_ref().map(|b| b.0)), (Some(8), wand.name.as_str(), Some(9)));
        // The round ends with this piece: the offer keeps its time, then the note goes.
        let mut r = Run::new(0);
        for at in 0..12 {
            r.place(at, "x", None, 10);
        }
        r.auto(9, "Wall", 10);
        assert!(!r.active(11));
        assert_eq!(ops(&r, 10 + 8_000).len(), 1);
        assert!(r.note(10 + RATHER_MS + 1, "de").is_none() && OVER_SHOWN_MS < RATHER_MS);
    }

    #[test]
    fn any_order_asks_only_weapons() {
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
        // One ring kept: the next ring goes to the other side without a question; 2.4.0: a third one takes the hand kept longer.
        r.place(6, "Spule", Some(&ring), 3);
        assert_eq!(r.place_for(&ring), Took::Auto(7));
        r.place(7, "Zwei", Some(&ring), 3);
        assert_eq!(r.place_for(&ring), Took::Auto(6));
        r.place(6, "Drei", Some(&ring), 3);
        assert_eq!(r.place_for(&ring), Took::Auto(7), "never a question for a ring");
        // „Trage nichts“ said for a hand, then a ring after all: it goes there.
        r.slots[6] = Slot::Nothing;
        assert_eq!(r.place_for(&ring), Took::Auto(6));
        r.slots[6] = Slot::Kept;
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
