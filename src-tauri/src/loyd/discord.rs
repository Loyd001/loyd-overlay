//! Discord-Status (Rich Presence, 2.1.33): "Path of Exile 2 · Akt 2 · Stufe 16"
//! / "mit der loyd.gg App" in the player's Discord profile, under loyd.gg's
//! application ("loyd.gg", picture "logo"), with a "loyd.gg" button. AION 2:
//! "Aion 2 · DPS-Meter"; no game: "Bereit für PoE2 1.0 · loyd.gg". Never a
//! character name. Only through the Discord app on this computer (its local
//! pipe `\\.\pipe\discord-ipc-N`); nothing goes over the internet from here,
//! nothing is read from Discord.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// loyd.gg's application in Discord's developer portal (not a secret: every
/// app that shows a status ships its id). Its name there is "loyd.gg", the
/// big picture is the asset "logo".
pub const APP_ID: &str = "1578804903927611503";
/// Settings → "Discord-Status": "always" (default: while the app is open),
/// "playing" (only while PoE2 or AION 2 runs), "off". Before 2.1.33 it was
/// on/off ("true"/"false").
pub const KEY: &str = "loyd.discord";
/// The button on the status.
pub const BUTTON_URL: &str = "https://loyd.gg/app";
/// How often the status is looked at; sent only when it changed, and again
/// now and then (so a Discord started later or restarted gets it).
const TICK: Duration = Duration::from_secs(5);
const MIN_GAP: Duration = Duration::from_secs(15);
const RESEND: Duration = Duration::from_secs(90);

/// 2.1.37e: the switch in the knob's menu: off keeps the mode chosen before (in
/// `BEFORE_KEY`), on brings it back ("always" when none) – a choice made in
/// Settings is never overwritten by the switch.
pub const BEFORE_KEY: &str = "loyd.discordBefore";

/// What to write for the switch: (`KEY`'s new value, `BEFORE_KEY`'s new value or None).
pub fn switch(on: bool, now: Option<&str>, before: Option<&str>) -> (String, Option<String>) {
    let mode_now = Mode::from(now);
    match (on, mode_now) {
        (false, Mode::Off) => ("off".into(), None),
        (false, _) => ("off".into(), Some(now.unwrap_or("always").to_string())),
        (true, Mode::Off) => (before.filter(|b| Mode::from(Some(b)) != Mode::Off).unwrap_or("always").to_string(), None),
        (true, _) => (now.unwrap_or("always").to_string(), None),
    }
}

pub fn ready() -> bool {
    APP_ID.chars().all(|c| c.is_ascii_digit()) && APP_ID.len() >= 15
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Always,
    Playing,
    Off,
}

impl Mode {
    pub fn from(v: Option<&str>) -> Mode {
        match v {
            Some("false") | Some("off") => Mode::Off,
            Some("playing") => Mode::Playing,
            _ => Mode::Always,
        }
    }
}

/// The game in front of the status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Now {
    /// PoE2 runs: its line ("Path of Exile 2 · Akt 2 · Stufe 16").
    Poe2(String),
    Aion2,
    Nothing,
}

/// The two lines (details, state) for the mode and the game, or None (no
/// status). The second line never has a character name.
pub fn lines(mode: Mode, now: &Now, lang: &str) -> Option<(String, String)> {
    // 2.1.37e: small, under the game.
    let app = match lang {
        "en" => "with loyd.gg",
        "fr" => "avec loyd.gg",
        _ => "mit loyd.gg",
    };
    match (mode, now) {
        (Mode::Off, _) => None,
        (_, Now::Poe2(line)) => Some((line.clone(), app.into())),
        (_, Now::Aion2) => Some(("Aion 2 · DPS-Meter".into(), app.into())),
        (Mode::Playing, Now::Nothing) => None,
        (Mode::Always, Now::Nothing) => Some((
            match lang {
                "en" => "Ready for PoE2 1.0 · loyd.gg",
                "fr" => "Prêt pour PoE2 1.0 · loyd.gg",
                _ => "Bereit für PoE2 1.0 · loyd.gg",
            }
            .into(),
            match lang {
                "en" => "Overlay open",
                "fr" => "Overlay ouvert",
                _ => "Overlay offen",
            }
            .into(),
        )),
    }
}

/// One message to Discord: op (0 handshake, 1 frame), length, JSON.
pub fn frame(op: u32, body: &Value) -> Vec<u8> {
    let text = body.to_string();
    let mut out = Vec::with_capacity(8 + text.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
    out
}

/// What the profile shows: the line (details), the second line (state).
/// 2.1.37e (Loyd: "loyd.gg" pushed "spielt Path of Exile 2" away): while a game
/// runs, Discord's status line shows the first line – "Path of Exile 2 · Akt 1 ·
/// Lichtfall" – instead of the application's name ("status_display_type": 2 =
/// details); "mit loyd.gg" stays small below and on the picture. Discord itself
/// decides which of several activities leads; an application's own name can not
/// be changed from here. `plain`: without the field (a Discord that refused it).
pub fn activity(details: &str, state: &str, started: i64, game_first: bool, plain: bool) -> Value {
    let mut a = json!({
        "details": details.chars().take(120).collect::<String>(),
        "state": state.chars().take(120).collect::<String>(),
        "timestamps": { "start": started / 1000 },
        "assets": { "large_image": "logo", "large_text": state.chars().take(120).collect::<String>() },
        "buttons": [{ "label": "loyd.gg", "url": BUTTON_URL }],
    });
    if game_first && !plain {
        a["status_display_type"] = json!(2);
    }
    a
}

struct Pipe(std::fs::File);

impl Pipe {
    fn open() -> Option<Pipe> {
        (0..10).find_map(|i| std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{i}")).ok()).map(Pipe)
    }

    fn send(&mut self, op: u32, body: &Value) -> std::io::Result<Value> {
        self.0.write_all(&frame(op, body))?;
        let mut head = [0u8; 8];
        self.0.read_exact(&mut head)?;
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        let mut buf = vec![0u8; len.min(64 * 1024)];
        self.0.read_exact(&mut buf)?;
        // Discord closes the pipe after an error (op 2): open again next time.
        if u32::from_le_bytes([head[0], head[1], head[2], head[3]]) == 2 {
            return Err(std::io::Error::other("discord closed"));
        }
        Ok(serde_json::from_slice(&buf).unwrap_or_default())
    }
}

fn setting(dir: &Path, key: &str) -> Option<String> {
    std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get(key).and_then(|x| x.as_str()).map(str::to_string))
}

/// Looks every few seconds; tells Discord only what changed (at most every
/// 15 seconds, Discord's limit is 5 in 20), again every 90 seconds. Discord
/// not running, closed or started later: no error, it connects again by
/// itself. Only through the Discord app on this computer (its local pipe).
pub fn start(dir: PathBuf) {
    if !ready() {
        return;
    }
    std::thread::Builder::new()
        .name("loyd-discord".into())
        .spawn(move || {
            let mut pipe: Option<Pipe> = None;
            // 2.1.37e: a Discord that refused "status_display_type" gets the status without it.
            let mut plain = false;
            let mut refused_once = false;
            let mut shown: Option<(String, String)> = None;
            let mut sent_at: Option<Instant> = None;
            let mut game: Option<&'static str> = None;
            let mut started = crate::clock::now_ms();
            // Into the diagnosis log, each change once (no names, no text).
            let mut told = "";
            let mut tell = |what: &'static str| {
                if told != what {
                    told = what;
                    crate::loyd::diag::line(&format!("discord: {what}"));
                }
            };
            loop {
                std::thread::sleep(TICK);
                let lang = setting(&dir, "dpsMeter.language").filter(|l| ["de", "en", "fr"].contains(&l.as_str())).unwrap_or_else(|| "de".into());
                let mode = if crate::loyd::remote::off("discord") { Mode::Off } else { Mode::from(setting(&dir, KEY).as_deref()) };
                let now = if crate::loyd::games::running(crate::loyd::games::POE2) {
                    crate::loyd::poe2::presence(&lang).map_or(Now::Nothing, Now::Poe2)
                } else if crate::loyd::games::running(crate::loyd::games::AION2) {
                    Now::Aion2
                } else {
                    Now::Nothing
                };
                // The time counts from when this game (or none) started.
                let g = match now { Now::Poe2(_) => "poe2", Now::Aion2 => "aion2", Now::Nothing => "" };
                if game != Some(g) {
                    game = Some(g);
                    started = crate::clock::now_ms();
                }
                let want = lines(mode, &now, &lang);
                let due = sent_at.is_none_or(|t| t.elapsed() >= MIN_GAP);
                let again = sent_at.is_some_and(|t| t.elapsed() >= RESEND) && want.is_some();
                if !due || (want == shown && !again && (pipe.is_some() || want.is_none())) {
                    continue;
                }
                if pipe.is_none() {
                    if want.is_none() {
                        shown = None;
                        continue;
                    }
                    pipe = Pipe::open().and_then(|mut p| p.send(0, &json!({ "v": 1, "client_id": APP_ID })).ok().map(|_| p));
                    if pipe.is_none() {
                        // Discord not running: quietly again later.
                        tell("not reachable (Discord closed?)");
                        sent_at = Some(Instant::now());
                        continue;
                    }
                    tell("connected");
                }
                let Some(p) = pipe.as_mut() else { continue };
                let game_first = !matches!(now, Now::Nothing);
                let act = want.as_ref().map(|(d, s)| activity(d, s, started, game_first, plain));
                let body = json!({ "cmd": "SET_ACTIVITY", "args": { "pid": std::process::id(), "activity": act }, "nonce": format!("{}", crate::clock::now_ms()) });
                sent_at = Some(Instant::now());
                match p.send(1, &body) {
                    Ok(_) => {
                        tell(if want.is_some() { "status shown" } else { "status cleared" });
                        shown = want;
                    }
                    // Discord closed (or refused the status): again later – a second refusal
                    // with the game-first field: from then on without it.
                    Err(_) => {
                        tell("connection lost, again later");
                        if game_first && !plain {
                            if refused_once {
                                plain = true;
                            }
                            refused_once = true;
                        }
                        pipe = None;
                        shown = None;
                    }
                }
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_and_the_status() {
        let f = frame(1, &json!({ "a": 1 }));
        assert_eq!(&f[..4], &1u32.to_le_bytes());
        assert_eq!(u32::from_le_bytes([f[4], f[5], f[6], f[7]]) as usize, f.len() - 8);
        let a = activity("Path of Exile 2 · Akt 1 · Lichtfall", "mit loyd.gg", 1_700_000_000_000, true, false);
        assert_eq!(a["buttons"][0]["url"], "https://loyd.gg/app");
        assert_eq!(a["assets"]["large_image"], "logo");
        assert_eq!(a["timestamps"]["start"], 1_700_000_000);
        // 2.1.37e: the game in Discord's status line, "mit loyd.gg" small.
        assert_eq!(a["status_display_type"], 2);
        assert_eq!(a["assets"]["large_text"], "mit loyd.gg");
        assert!(activity("Bereit", "x", 0, false, false).get("status_display_type").is_none(), "no game: the app's name");
        assert!(activity("Path of Exile 2", "x", 0, true, true).get("status_display_type").is_none(), "a Discord that refused it");
        assert!(ready(), "loyd.gg's application id is set");
    }

    /// 2.1.37e: the knob's switch keeps a choice made in Settings ("nur beim Spielen").
    #[test]
    fn the_switch_keeps_the_choice_from_settings() {
        assert_eq!(switch(false, Some("playing"), None), ("off".to_string(), Some("playing".to_string())));
        assert_eq!(switch(true, Some("off"), Some("playing")), ("playing".to_string(), None));
        assert_eq!(switch(true, Some("off"), None), ("always".to_string(), None));
        assert_eq!(switch(true, None, None), ("always".to_string(), None), "never set: on as before");
        assert_eq!(switch(false, Some("false"), None), ("off".to_string(), None), "already off: nothing kept");
        assert_eq!(switch(true, Some("playing"), None), ("playing".to_string(), None), "on stays as chosen");
    }

    /// 2.1.33: three settings; the first line the game or "Bereit für PoE2 1.0";
    /// never a character name; the old on/off still understood.
    #[test]
    fn three_settings_and_the_lines() {
        assert_eq!(Mode::from(None), Mode::Always);
        assert_eq!(Mode::from(Some("true")), Mode::Always);
        assert_eq!(Mode::from(Some("false")), Mode::Off);
        assert_eq!(Mode::from(Some("playing")), Mode::Playing);
        let poe = Now::Poe2("Path of Exile 2 · Akt 2 · Stufe 16".into());
        for m in [Mode::Always, Mode::Playing] {
            assert_eq!(lines(m, &poe, "de"), Some(("Path of Exile 2 · Akt 2 · Stufe 16".into(), "mit loyd.gg".into())));
            assert_eq!(lines(m, &Now::Aion2, "en").unwrap().0, "Aion 2 · DPS-Meter");
        }
        assert_eq!(lines(Mode::Always, &Now::Nothing, "de").unwrap().0, "Bereit für PoE2 1.0 · loyd.gg");
        assert_eq!(lines(Mode::Always, &Now::Nothing, "fr").unwrap().0, "Prêt pour PoE2 1.0 · loyd.gg");
        assert_eq!(lines(Mode::Playing, &Now::Nothing, "de"), None, "only while playing");
        assert_eq!(lines(Mode::Off, &poe, "de"), None);
    }
}
