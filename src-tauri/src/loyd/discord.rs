//! Discord-Status (Rich Presence): "Path of Exile 2 · Akt 2 · Infernalistin ·
//! Stufe 23 – mit der loyd.gg App" in the player's Discord profile, with a
//! "loyd.gg" button. Only through the Discord app on this computer (its
//! local pipe `\.\pipe\discord-ipc-N`); nothing goes over the internet from
//! here, nothing is read from Discord. AION 2 the same, shorter.
//!
//! Needs loyd.gg's Discord application id (not a secret: every app that
//! shows a status ships its id). While `APP_ID` is empty the function stays
//! off and Settings says "bald".
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

/// loyd.gg's application in Discord's developer portal (General Information
/// → Application ID). Empty: not set up yet, the status stays off.
pub const APP_ID: &str = "";
/// Settings → "Discord-Status": on unless "false".
pub const KEY: &str = "loyd.discord";

pub fn ready() -> bool {
    APP_ID.chars().all(|c| c.is_ascii_digit()) && APP_ID.len() >= 15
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
pub fn activity(details: &str, state: &str, started: i64) -> Value {
    json!({
        "details": details.chars().take(120).collect::<String>(),
        "state": state.chars().take(120).collect::<String>(),
        "timestamps": { "start": started / 1000 },
        "assets": { "large_image": "logo", "large_text": "loyd.gg" },
        "buttons": [{ "label": "loyd.gg", "url": "https://loyd.gg" }],
    })
}

fn with_app(lang: &str) -> &'static str {
    match lang {
        "en" => "with the loyd.gg app",
        "fr" => "avec l’appli loyd.gg",
        _ => "mit der loyd.gg App",
    }
}

struct Pipe(std::fs::File);

impl Pipe {
    fn open() -> Option<Pipe> {
        (0..10).find_map(|i| std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\.\pipe\discord-ipc-{i}")).ok()).map(Pipe)
    }

    fn send(&mut self, op: u32, body: &Value) -> std::io::Result<Value> {
        self.0.write_all(&frame(op, body))?;
        let mut head = [0u8; 8];
        self.0.read_exact(&mut head)?;
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        let mut buf = vec![0u8; len.min(64 * 1024)];
        self.0.read_exact(&mut buf)?;
        Ok(serde_json::from_slice(&buf).unwrap_or_default())
    }
}

fn setting(dir: &Path, key: &str) -> Option<String> {
    std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get(key).and_then(|x| x.as_str()).map(str::to_string))
}

/// Every 15 seconds: the status as the game is now (only when it changed),
/// cleared when no game runs or it is switched off.
pub fn start(dir: PathBuf) {
    if !ready() {
        return;
    }
    std::thread::Builder::new()
        .name("loyd-discord".into())
        .spawn(move || {
            let mut pipe: Option<Pipe> = None;
            let mut shown: Option<Value> = None;
            let mut started = crate::clock::now_ms();
            loop {
                std::thread::sleep(Duration::from_secs(15));
                let lang = setting(&dir, "dpsMeter.language").filter(|l| ["de", "en", "fr"].contains(&l.as_str())).unwrap_or_else(|| "de".into());
                let on = setting(&dir, KEY).as_deref() != Some("false") && !crate::loyd::remote::off("discord");
                let want: Option<Value> = if !on {
                    None
                } else if crate::loyd::games::running(crate::loyd::games::POE2) {
                    crate::loyd::poe2::presence(&lang).map(|d| activity(&d, with_app(&lang), started))
                } else if crate::loyd::games::running(crate::loyd::games::AION2) {
                    Some(activity("AION 2", with_app(&lang), started))
                } else {
                    None
                };
                if want.is_none() {
                    started = crate::clock::now_ms();
                }
                // Same as shown (the time aside): nothing to tell.
                let same = match (&want, &shown) {
                    (Some(a), Some(b)) => a["details"] == b["details"],
                    (None, None) => true,
                    _ => false,
                };
                if same {
                    continue;
                }
                if pipe.is_none() {
                    if want.is_none() {
                        shown = None;
                        continue;
                    }
                    pipe = Pipe::open().and_then(|mut p| p.send(0, &json!({ "v": 1, "client_id": APP_ID })).ok().map(|_| p));
                }
                let Some(p) = pipe.as_mut() else { continue };
                let body = json!({ "cmd": "SET_ACTIVITY", "args": { "pid": std::process::id(), "activity": want }, "nonce": format!("{}", crate::clock::now_ms()) });
                match p.send(1, &body) {
                    Ok(_) => shown = want,
                    // Discord closed: again later.
                    Err(_) => pipe = None,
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
        let a = activity("Path of Exile 2 · Akt 2 · Infernalistin · Stufe 23", with_app("de"), 1_700_000_000_000);
        assert_eq!(a["state"], "mit der loyd.gg App");
        assert_eq!(a["buttons"][0]["url"], "https://loyd.gg");
        assert_eq!(a["timestamps"]["start"], 1_700_000_000);
        // Without loyd.gg's id the status stays off.
        assert_eq!(ready(), !APP_ID.is_empty());
    }
}
