//! Path of Exile 2's `Client.txt`, a line at a time: the area generated (its
//! id says the act), the area's name, a level up, a death. Read only; the
//! game is never touched.
//!
//! What the lines look like is data (`src/data/poe2/patterns.json`), as
//! templates: `: {name} ({class}) hat Stufe {level} erreicht.` A `{hole}`
//! stands for any text up to the literal after it, so a template can be fixed
//! on launch day without a new build.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;

/// The patterns file shipped with the app.
pub const DEFAULT_PATTERNS: &str = include_str!("../../../../src/data/poe2/patterns.json");

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Patterns {
    pub area: String,
    pub scene: String,
    pub acts: Vec<ActRule>,
    #[serde(default)]
    pub area_acts: BTreeMap<String, u32>,
    pub start: StartRule,
    /// By game language: `de` first, then the others.
    pub languages: BTreeMap<String, LanguagePatterns>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ActRule {
    pub prefix: String,
    #[serde(default)]
    pub cruel: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartRule {
    pub area: String,
    pub area_level: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguagePatterns {
    pub level_up: String,
    pub death: String,
}

impl Patterns {
    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }

    pub fn default_set() -> Self {
        Self::parse(DEFAULT_PATTERNS).expect("the shipped patterns parse")
    }

    /// Languages in the order they are tried: German first (the streamer's
    /// game language), then English, then the rest.
    fn languages(&self) -> Vec<&LanguagePatterns> {
        let mut keys: Vec<&String> = self.languages.keys().collect();
        let rank = |k: &str| match k {
            "de" => 0,
            "en" => 1,
            _ => 2,
        };
        keys.sort_by_key(|k| (rank(k), (*k).clone()));
        keys.into_iter().filter_map(|k| self.languages.get(k)).collect()
    }

    /// The act an area id belongs to (`G3_town` → 3), with whether it is the
    /// cruel difficulty; None for areas of no act (hideouts, maps).
    pub fn act_of(&self, area: &str) -> Option<(u32, bool)> {
        if let Some(&act) = self.area_acts.get(area) {
            return Some((act, false));
        }
        for rule in &self.acts {
            let Some(rest) = area.strip_prefix(&rule.prefix) else { continue };
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() && rest[digits.len()..].starts_with('_') {
                if let Ok(n) = digits.parse() {
                    return Some((n, rule.cruel));
                }
            }
        }
        None
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// An area was generated: the player is entering it.
    Area { id: String, level: u32 },
    /// The area's name as the game shows it (newer clients only).
    AreaName(String),
    LevelUp { name: String, class: String, level: u32 },
    Death { name: String },
    /// 2.1.37b: back to the character selection or the login (the game
    /// connects to its login server again). Nothing of the game shows then.
    CharSelect,
    /// 2.2.0: a passive point allocated (`on`) or taken back, by its game id (`minion_offence21_`,
    /// `AscendancyWitch1Notable7`). The game writes it in English whatever its language:
    /// `Successfully allocated passive skill id: minion_offence21_, name: Unbarmherzige Gefallene`
    /// `Successfully unallocated passive skill id: mana8, name: …`. The line names no character: it is
    /// the one logged in.
    Passive { id: String, on: bool, name: String },
}

/// 2.2.0: the two lines of a passive point (the game's own words, any game language).
pub const ALLOCATED: &str = "Successfully allocated passive skill id: ";
pub const UNALLOCATED: &str = "Successfully unallocated passive skill id: ";

/// The point's id in such a line ("minion_offence21_"): letters, digits and "_" only.
fn passive_id(rest: &str) -> Option<String> {
    let id = rest.split(',').next()?.trim();
    (!id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then(|| id.to_string())
}

/// The point's name as the game wrote it (its language), for a note: no control characters, short.
fn passive_name(rest: &str) -> String {
    rest.split_once(", name: ").map(|(_, n)| n.chars().filter(|c| !c.is_control()).take(60).collect::<String>().trim().to_string()).unwrap_or_default()
}

/// Match `text` against a template, whole. Holes are `{name}`.
pub fn match_template(template: &str, text: &str) -> Option<HashMap<String, String>> {
    enum Token<'a> {
        Lit(&'a str),
        Hole(&'a str),
    }
    let mut tokens = Vec::new();
    let mut rest = template;
    while !rest.is_empty() {
        match rest.find('{') {
            Some(0) => {
                let end = rest.find('}')?;
                tokens.push(Token::Hole(&rest[1..end]));
                rest = &rest[end + 1..];
            }
            Some(at) => {
                tokens.push(Token::Lit(&rest[..at]));
                rest = &rest[at..];
            }
            None => {
                tokens.push(Token::Lit(rest));
                rest = "";
            }
        }
    }
    let mut out = HashMap::new();
    let mut pos = 0;
    for (i, token) in tokens.iter().enumerate() {
        match token {
            Token::Lit(lit) => {
                if !text[pos..].starts_with(lit) {
                    return None;
                }
                pos += lit.len();
            }
            Token::Hole(name) => {
                let end = match tokens.get(i + 1) {
                    Some(Token::Lit(next)) => pos + text[pos..].find(next)?,
                    _ => text.len(),
                };
                if end == pos {
                    return None;
                }
                out.insert((*name).to_string(), text[pos..end].to_string());
                pos = end;
            }
        }
    }
    (pos == text.len()).then_some(out)
}

/// 2.1.37: another player in your area (": Name has joined the area." or
/// "… has left the area.", the game's three languages): the name. Such a name
/// is a party member, never one of your own characters.
pub fn joined(msg: &str) -> Option<&str> {
    let rest = msg.strip_prefix(": ")?;
    const ENDS: [&str; 6] = [
        " has joined the area.", " has left the area.",
        " hat das Gebiet betreten.", " hat das Gebiet verlassen.",
        " a rejoint la zone.", " a quitté la zone.",
    ];
    let name = ENDS.iter().find_map(|e| rest.strip_suffix(e))?;
    (!name.is_empty() && !name.contains(' ') && name.len() <= 40).then_some(name)
}

/// 2.1.37b: the game connects to its login server – the player is back at the
/// character selection (or the login): "Async connecting to mil.login.pathofexile2.com:21270".
/// An area change connects to an instance server instead ("Connecting to instance
/// server at …"), never to the login server. Shape as measured on PoE2 0.5 logs
/// (JuiceJournal, Oct 2026), to be checked in game (TEST-30).
pub fn is_char_select(msg: &str) -> bool {
    msg.starts_with("Async connecting to ") && msg.to_ascii_lowercase().contains("login")
}

/// The message of a log line: what follows its `[LEVEL Client N] ` tag.
/// `2024/12/07 01:07:57 547059953 3ef2336d [INFO Client 28932] : Name …`
pub fn message(line: &str) -> Option<&str> {
    let line = line.trim_end_matches(['\r', '\n']);
    let open = line.find(" [")?;
    let close = open + line[open..].find("] ")?;
    Some(&line[close + 2..])
}

/// When a line was written: its timestamp ("2024/12/11 20:15:31", the
/// computer's local time) as unix ms; None for a line without one.
pub fn line_time(line: &str) -> Option<i64> {
    use chrono::TimeZone;
    let stamp = line.get(..19)?;
    let naive = chrono::NaiveDateTime::parse_from_str(stamp, "%Y/%m/%d %H:%M:%S").ok()?;
    chrono::Local.from_local_datetime(&naive).earliest().map(|t| t.timestamp_millis())
}

/// A chat line (global `#`, trade `$`, party `%`, guild `&`, whisper `@`):
/// never read further, whatever it says.
fn is_chat(message: &str) -> bool {
    message.starts_with(['#', '$', '%', '&', '@'])
}

pub fn parse_line(patterns: &Patterns, line: &str) -> Option<Event> {
    // 2.1.37c: the game just started (its log opens): at the login, like the character selection.
    if line.contains("***** LOG FILE OPENING *****") {
        return Some(Event::CharSelect);
    }
    let msg = message(line)?;
    if is_chat(msg) {
        return None;
    }
    if is_char_select(msg) {
        return Some(Event::CharSelect);
    }
    if let Some(rest) = msg.strip_prefix(ALLOCATED) {
        return passive_id(rest).map(|id| Event::Passive { id, on: true, name: passive_name(rest) });
    }
    if let Some(rest) = msg.strip_prefix(UNALLOCATED) {
        return passive_id(rest).map(|id| Event::Passive { id, on: false, name: passive_name(rest) });
    }
    if let Some(m) = match_template(&patterns.area, msg) {
        return Some(Event::Area { id: m.get("area")?.clone(), level: m.get("level")?.parse().ok()? });
    }
    if let Some(m) = match_template(&patterns.scene, msg) {
        let name = m.get("name")?.trim().to_string();
        // "(null)" and the like come between areas.
        if name.is_empty() || name.starts_with('(') {
            return None;
        }
        return Some(Event::AreaName(name));
    }
    if !msg.starts_with(": ") {
        return None;
    }
    for lang in patterns.languages() {
        if let Some(m) = match_template(&lang.level_up, msg) {
            let name = m.get("name")?.trim().to_string();
            // A chat sender is "Name: text": no colon in a character name.
            if name.contains(':') || name.contains(' ') {
                continue;
            }
            return Some(Event::LevelUp { name, class: m.get("class")?.trim().to_string(), level: m.get("level")?.trim().parse().ok()? });
        }
        if let Some(m) = match_template(&lang.death, msg) {
            let name = m.get("name")?.trim().to_string();
            if name.contains(':') || name.contains(' ') {
                continue;
            }
            return Some(Event::Death { name });
        }
    }
    None
}

/// A line none of the patterns read, that looks like one they should (GGG
/// may change the texts at a launch): "area", "levelup" or "death". Only the
/// kind is counted (the diagnosis log), never the line or a name.
pub fn unrecognised(patterns: &Patterns, line: &str) -> Option<&'static str> {
    let msg = message(line)?;
    if is_chat(msg) || parse_line(patterns, line).is_some() {
        return None;
    }
    let low = msg.to_lowercase();
    if low.contains("generating level") || low.contains("generiere") {
        return Some("area");
    }
    if !msg.starts_with(": ") {
        return None;
    }
    let digits = low.chars().any(|c| c.is_ascii_digit());
    if digits && ["level", "stufe", "niveau"].iter().any(|w| low.contains(w)) && ["reached", "erreicht", "atteint"].iter().any(|w| low.contains(w)) {
        return Some("levelup");
    }
    if ["has been slain", "wurde getötet", "a été tué", "a été tuée", "died", "ist gestorben"].iter().any(|w| low.contains(w)) {
        return Some("death");
    }
    None
}

/// The game's language, from a level-up or death line ("de", "en", "fr").
pub fn line_lang(patterns: &Patterns, line: &str) -> Option<String> {
    let msg = message(line)?;
    if !msg.starts_with(": ") || is_chat(msg) {
        return None;
    }
    patterns
        .languages
        .iter()
        .find(|(_, l)| match_template(&l.level_up, msg).is_some() || match_template(&l.death, msg).is_some())
        .map(|(k, _)| k.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p() -> Patterns {
        Patterns::default_set()
    }

    /// Launch day: lines GGG may change or invent, broken, cut off, any
    /// script – nothing panics, unknown lines are only counted by kind.
    #[test]
    fn odd_and_new_lines_never_break_anything() {
        let pat = p();
        let odd = [
            "",
            "2026/12/11",
            "2026/12/11 19:00:01 1 2 [INFO Client 1]",
            "2026/12/11 19:00:01 1 2 [INFO Client 1] ",
            "2026/12/11 19:00:01 1 2 [INFO Client 1] : ",
            "2026/12/11 19:00:01 1 2 [INFO Client 1] : Testheld (Duellant) is now level 3",
            "2026/12/11 19:00:01 1 2 [INFO Client 1] : Testheld (Schatten) hat jetzt Stufe 3 erreicht!",
            "2026/12/11 19:00:01 1 2 [INFO Client 1] : Testheld ist im Kampf gefallen.",
            "2026/12/11 19:00:01 1 2 [DEBUG Client 1] Generating level 70 area \"G5_12\" with seed 4 and a new suffix",
            "2026/12/11 19:00:01 1 2 [DEBUG Client 1] Generating level x area \"\" with seed",
            "2026/12/11 19:00:01 1 2 [DEBUG Client 1] Generiere Gebiet der Stufe 70 \"G6_1\"",
            "2026/12/11 19:00:01 1 2 [INFO Client 1] : 🗡️ Ünïcødé ☃ (Klasse) hat Stufe ∞ erreicht.",
            "2026/12/11 19:00:01 1 2 [INFO Client 1] @From Name: 中文 kaufen 5",
            "2026/12/11 19:00:01 1 2 [INFO Client 1] : Gräfin Ölberg: Ihr werdet sterben!",
            "]]][[[: : : (((",
            " ",
        ];
        for l in odd {
            let _ = parse_line(&pat, l);
            let _ = line_lang(&pat, l);
            let _ = message(l);
            let _ = line_time(l);
            let _ = unrecognised(&pat, l);
            let _ = super::super::callouts::speech(message(l).unwrap_or(""));
            let _ = super::super::trade::parse(message(l).unwrap_or(""), 0);
        }
        // A level line with a new wording: counted as "levelup", not read.
        assert_eq!(unrecognised(&pat, odd[6]), Some("levelup"));
        assert_eq!(unrecognised(&pat, odd[10]), Some("area"));
        // A known line is not "unrecognised".
        assert_eq!(unrecognised(&pat, "2026/12/11 19:00:01 1 2 [INFO Client 1] : Testheld (Hexe) hat Stufe 3 erreicht."), None);
        // A new area id (act 5/6) is read as an area.
        assert!(matches!(parse_line(&pat, "2026/12/11 19:00:01 1 2 [DEBUG Client 1] Generating level 70 area \"G5_12\" with seed 4"), Some(Event::Area { .. })));
    }

    #[test]
    fn templates_match_whole_lines_only() {
        let m = match_template(": {name} wurde getötet.", ": Testheld wurde getötet.").unwrap();
        assert_eq!(m["name"], "Testheld");
        assert!(match_template(": {name} wurde getötet.", ": Testheld wurde getötet. Nochmal").is_none());
        assert!(match_template(": {name} wurde getötet.", "Testheld wurde getötet.").is_none());
    }

    #[test]
    fn german_lines_from_a_real_client_txt() {
        let p = p();
        assert_eq!(
            parse_line(&p, "2024/12/07 01:03:21 546784187 2caa1679 [DEBUG Client 28932] Generating level 1 area \"G1_1\" with seed 2886019490"),
            Some(Event::Area { id: "G1_1".into(), level: 1 })
        );
        assert_eq!(
            parse_line(&p, "2024/12/07 02:13:28 550990515 3ef2336d [INFO Client 28932] : Testheld (Hexe) hat Stufe 3 erreicht."),
            Some(Event::LevelUp { name: "Testheld".into(), class: "Hexe".into(), level: 3 })
        );
        assert_eq!(
            parse_line(&p, "2024/12/07 01:47:47 549450203 3ef2336d [INFO Client 28932] : Testheld wurde getötet."),
            Some(Event::Death { name: "Testheld".into() })
        );
        // Not a level up: the chat rule mentions "Stufe 2 erreicht".
        assert_eq!(
            parse_line(&p, "2024/12/07 01:03:45 546807468 3ef2336d [INFO Client 28932] : Du kannst erst Nachrichten im Global-Chat versenden, wenn du Stufe 2 erreicht hast."),
            None
        );
        // Another player entering is no area change of ours.
        assert_eq!(parse_line(&p, "2024/12/07 02:33:17 552180265 3ef2336d [INFO Client 28932] : Halat hat das Gebiet betreten."), None);
    }

    /// 2.1.37d (TEST-31): every line the app reads, in the game's German, English and
    /// French – made-up names and lines in the game's shape (German checked against a
    /// real German log by hand, nothing of it copied).
    #[test]
    fn every_line_the_app_reads_in_german_english_and_french() {
        let p = p();
        let l = |m: &str| format!("2026/12/06 21:00:00 123456 abcdef [INFO Client 4242] {m}");
        let lv = |n: &str, c: &str, level: u32| Some(Event::LevelUp { name: n.into(), class: c.into(), level });
        // Level up: name, class, level.
        assert_eq!(parse_line(&p, &l(": Erdenwind (Hexe) hat Stufe 16 erreicht.")), lv("Erdenwind", "Hexe", 16));
        assert_eq!(parse_line(&p, &l(": Erdenwind (Waldläuferin) hat Stufe 9 erreicht.")), lv("Erdenwind", "Waldläuferin", 9));
        assert_eq!(parse_line(&p, &l(": Earthwind (Witch) is now level 16")), lv("Earthwind", "Witch", 16));
        // 2.2.0: passive points – the lines as the game writes them (Loyd's log, 18.12.2026; our own of 07.12.2024).
        let raw = |m: &str| format!("2024/12/07 01:11:14 547257078 f4ab40f7 [INFO Client 28932] {m}");
        assert_eq!(parse_line(&p, &raw("Successfully allocated passive skill id: minion_offence21_, name: Unbarmherzige Gefallene")), Some(Event::Passive { id: "minion_offence21_".into(), on: true, name: "Unbarmherzige Gefallene".into() }));
        assert_eq!(parse_line(&p, &raw("Successfully unallocated passive skill id: evasion_and_energy_shield1, name: Ausweichen und Energieschild")), Some(Event::Passive { id: "evasion_and_energy_shield1".into(), on: false, name: "Ausweichen und Energieschild".into() }));
        assert_eq!(parse_line(&p, &raw("Successfully allocated passive skill id: AscendancyWitch1Notable7, name: Vasall von K'Tash")), Some(Event::Passive { id: "AscendancyWitch1Notable7".into(), on: true, name: "Vasall von K'Tash".into() }));
        assert_eq!(parse_line(&p, &raw("Successfully allocated passive skill id: , name: x")), None, "no id: nothing");
        assert_eq!(parse_line(&p, &raw("#Spieler: Successfully allocated passive skill id: x1, name: y")), None, "chat never");
        // 2.2.0: after the first trial the line names the Ascendancy (Loyd's log, 18.12.2026).
        assert_eq!(parse_line(&p, &l(": Loydtwitchtv (Infernalistin) hat Stufe 28 erreicht.")), lv("Loydtwitchtv", "Infernalistin", 28));
        assert_eq!(parse_line(&p, &l(": Testheld (Hexe) hat Stufe 9 erreicht.")), lv("Testheld", "Hexe", 9));
        assert_eq!(parse_line(&p, &l(": Ventterre (Sorcière) a atteint le niveau 16.")), lv("Ventterre", "Sorcière", 16));
        // Death.
        assert_eq!(parse_line(&p, &l(": Erdenwind wurde getötet.")), Some(Event::Death { name: "Erdenwind".into() }));
        assert_eq!(parse_line(&p, &l(": Earthwind has been slain.")), Some(Event::Death { name: "Earthwind".into() }));
        assert_eq!(parse_line(&p, &l(": Ventterre a été tué.")), Some(Event::Death { name: "Ventterre".into() }));
        // A party member in the area.
        for (m, n) in [(": Gastfreund hat das Gebiet betreten.", "Gastfreund"), (": Guestfriend has left the area.", "Guestfriend"), (": Amiinvite a rejoint la zone.", "Amiinvite")] {
            assert_eq!(message(&l(m)).and_then(joined), Some(n));
        }
        // An area (the same in every language: id and level), its name in the game's language.
        assert_eq!(parse_line(&p, &l("Generating level 2 area \"G1_2\" with seed 1234567")), Some(Event::Area { id: "G1_2".into(), level: 2 }));
        for n in ["Lichtfall", "Clearfell", "La Clairière"] {
            assert_eq!(parse_line(&p, &l(&format!("[SCENE] Set Source [{n}]"))), Some(Event::AreaName(n.into())));
        }
        // The login and the character selection; the game starting.
        assert_eq!(parse_line(&p, &l("Async connecting to fra01.login.pathofexile2.com:21270")), Some(Event::CharSelect));
        assert_eq!(parse_line(&p, "2026/12/06 21:00:00 ***** LOG FILE OPENING *****"), Some(Event::CharSelect));
        // Look-alikes that are none: chat, the global-chat level notice, instance changes.
        assert_eq!(parse_line(&p, &l("#Erdenwind: Erdenwind (Hexe) hat Stufe 16 erreicht.")), None);
        assert_eq!(parse_line(&p, &l(": Du kannst erst Nachrichten im Global-Chat versenden, wenn du Stufe 10 erreicht hast.")), None);
        assert_eq!(parse_line(&p, &l("Connecting to instance server at 10.0.0.1:6112")), None);
        assert_eq!(parse_line(&p, &l("Got Instance Details from login server")), None);
    }

    #[test]
    fn chat_is_never_read() {
        let p = p();
        assert_eq!(parse_line(&p, "2024/12/07 02:00:00 1 2 [INFO Client 1] #Spieler: Testheld wurde getötet."), None);
        assert_eq!(parse_line(&p, "2024/12/07 02:00:00 1 2 [INFO Client 1] @Von Spieler: : X (Hexe) hat Stufe 9 erreicht."), None);
    }

    #[test]
    fn english_lines_and_newer_area_names() {
        let p = p();
        assert_eq!(
            parse_line(&p, "2026/12/11 20:00:00 1 2 [INFO Client 1] : Testhero (Shadow) is now level 12"),
            Some(Event::LevelUp { name: "Testhero".into(), class: "Shadow".into(), level: 12 })
        );
        assert_eq!(
            parse_line(&p, "2026/12/11 20:00:00 1 2 [DEBUG Client 1] [SCENE] Set Source [Clearfell]"),
            Some(Event::AreaName("Clearfell".into()))
        );
        assert_eq!(parse_line(&p, "2026/12/11 20:00:00 1 2 [DEBUG Client 1] [SCENE] Set Source [(null)]"), None);
    }

    #[test]
    fn acts_from_area_ids() {
        let p = p();
        assert_eq!(p.act_of("G1_1"), Some((1, false)));
        assert_eq!(p.act_of("G1_town"), Some((1, false)));
        assert_eq!(p.act_of("G6_12"), Some((6, false)));
        assert_eq!(p.act_of("C_G2_9_2_"), Some((2, true)));
        assert_eq!(p.act_of("HideoutFelled"), None);
        assert_eq!(p.act_of("Gx_1"), None);
    }
}
