//! Handels-Benachrichtigung: a buyer's whisper in `Client.txt` ("@From …: Hi,
//! I would like to buy your … listed for …") becomes a small card with the
//! buyer, the item, the price, where it lies (stash tab, position) and the
//! time, and buttons that copy "/invite Name", "/tradewith Name" or a short
//! thank-you. The player pastes them; the app presses no key in the game.
//!
//! Only incoming whispers that ask to buy are read (the game writes them
//! into its log); nothing is kept on disk or sent anywhere. The trade site's
//! texts in German and French were not all checked in the game: whatever
//! cannot be taken apart shows as the message itself.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use serde::Serialize;

/// Settings: the notification (on unless "false"), its sound (same).
pub const KEY: &str = "loyd.poe2.trade";
pub const SOUND_KEY: &str = "loyd.poe2.tradeSound";
/// Settings → "Beispiel zeigen": its value changes with each press.
pub const TEST_KEY: &str = "loyd.poe2.tradeTest";
/// The most kept at once, and how long one stays.
pub const MAX: usize = 6;
pub const KEEP_MS: i64 = 15 * 60_000;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Request {
    pub id: u64,
    pub buyer: String,
    /// The item ("" when the text could not be taken apart).
    pub item: String,
    pub price: String,
    pub league: String,
    pub tab: String,
    pub left: Option<u32>,
    pub top: Option<u32>,
    /// The whole message (shown when nothing else could be read).
    pub text: String,
    /// The game's language, by the whisper's "@From" / "@Von" / "@De".
    pub lang: String,
    pub at: i64,
}

/// "@From", "@Von", "@De": an incoming whisper.
const FROM: [(&str, &str); 3] = [("@From ", "en"), ("@Von ", "de"), ("@De ", "fr")];
/// Words that make a whisper a request to buy.
const BUY: [&str; 6] = ["like to buy", "buy your", "kaufen", "acheter", "möchte dein", "would like"];

/// Between `from` (the first of them found) and the first of `to` after it.
fn between<'a>(text: &'a str, from: &[&str], to: &[&str]) -> Option<&'a str> {
    let low = text.to_lowercase();
    let (start, len) = from.iter().filter_map(|f| low.find(&f.to_lowercase()).map(|i| (i, f.len()))).min_by_key(|(i, _)| *i)?;
    let rest_low = &low[start + len..];
    let end = to.iter().filter_map(|t| rest_low.find(&t.to_lowercase())).min()?;
    // Lower case keeps the byte positions of these texts (no ẞ/İ in them).
    text.get(start + len..start + len + end).map(str::trim).filter(|s| !s.is_empty())
}

/// A whisper asking to buy, from the log line's message (`parser::message`).
pub fn parse(message: &str, at: i64) -> Option<Request> {
    let (prefix, lang) = FROM.iter().find(|(p, _)| message.starts_with(p))?;
    let mut rest = &message[prefix.len()..];
    // A guild tag first: "<TAG> Name: …".
    if rest.starts_with('<') {
        rest = rest.split_once("> ").map(|(_, r)| r)?;
    }
    let (buyer, body) = rest.split_once(": ")?;
    let buyer = buyer.trim();
    if buyer.is_empty() || buyer.contains(' ') || buyer.len() > 40 {
        return None;
    }
    let low = body.to_lowercase();
    if !BUY.iter().any(|b| low.contains(b)) || !body.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let item = between(body, &["buy your ", "acheter ton ", "acheter ta ", "acheter tes ", "acheter votre ", "acheter ", "möchte deinen ", "möchte deine ", "möchte dein ", "möchte "], &[" listed for", " for my ", " listé", " pour ", " für ", " zum ", " au prix"])
        .unwrap_or("")
        .trim_matches(|c| c == '\'' || c == '"' || c == '„' || c == '“')
        .to_string();
    let price = between(body, &["listed for ", " for my ", "pour mon ", "pour ma ", "pour mes ", "au prix de ", "listé pour ", " pour ", "preis von ", " für meine ", " für mein ", " für "], &[" in ", " en ", " dans ", " im ", " kaufen", " ("])
        .unwrap_or("")
        .to_string();
    let league = between(body, &[" in league ", " in der ", " dans la ligue ", " dans ", " in "], &[" (", "-liga", ".", " kaufen"]).unwrap_or("").to_string();
    // "(stash tab "Verkauf"; position: left 3, top 5)" and the like.
    let (mut tab, mut left, mut top) = (String::new(), None, None);
    if let Some(open) = body.rfind('(') {
        let inner = &body[open + 1..];
        let mut quoted = inner.split('"');
        if let (Some(_), Some(t)) = (quoted.next(), quoted.next()) {
            tab = t.to_string();
        }
        let after = inner.rsplit('"').next().unwrap_or(inner);
        let nums: Vec<u32> = after.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect();
        if nums.len() >= 2 {
            (left, top) = (Some(nums[0]), Some(nums[1]));
        }
    }
    let text: String = body.chars().take(220).collect();
    Some(Request { id: 0, buyer: buyer.to_string(), item, price, league, tab, left, top, text, lang: lang.to_string(), at })
}

/// The price in the app's language ("5 exalted" → "5 Erhabene"; TEST-18):
/// the trade site writes the currency's short id; anything else stays.
pub fn price_in(price: &str, lang: &str) -> String {
    let Some((n, id)) = price.trim().split_once(' ') else { return price.to_string() };
    if n.parse::<f64>().is_err() || id.contains(' ') {
        return price.to_string();
    }
    let name = super::price::currency_name(&id.to_lowercase(), lang);
    if name == id.to_lowercase() { price.to_string() } else { format!("{n} {name}") }
}

/// The texts the buttons copy, in the game's language.
pub fn invite(r: &Request) -> String {
    format!("/invite {}", r.buyer)
}

pub fn trade_with(r: &Request) -> String {
    format!("/tradewith {}", r.buyer)
}

pub fn thanks(r: &Request) -> String {
    match r.lang.as_str() {
        "de" => format!("@{} Danke, viel Spaß damit!", r.buyer),
        "fr" => format!("@{} Merci, amuse-toi bien !", r.buyer),
        _ => format!("@{} Thanks, have fun with it!", r.buyer),
    }
}

/// An example for Settings → "Beispiel zeigen" (no real buyer needed).
pub fn example(lang: &str, at: i64) -> Request {
    let msg = match lang {
        "de" => "@Von Testkäufer: Hallo, ich möchte deinen Grabes Pfad, Geschnürte Stiefel für 5 exalted in Forbidden Rites kaufen (Truhenfach \"Verkauf\"; Position: links 3, oben 5)",
        "fr" => "@De Acheteurtest: Bonjour, je voudrais acheter ton Sentier funeste, Bottes lacées pour 5 exalted dans Forbidden Rites (onglet \"Vente\" ; position : gauche 3, haut 5)",
        _ => "@From TestBuyer: Hi, I would like to buy your Dread Trail, Laced Boots listed for 5 exalted in Forbidden Rites (stash tab \"Sell\"; position: left 3, top 5)",
    };
    parse(msg, at).expect("the example parses")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_buyer_from_the_trade_site() {
        let r = parse("@From Käufer_Zwei: Hi, I would like to buy your Dread Trail, Laced Boots listed for 5 exalted in Forbidden Rites (stash tab \"~price 5 exalted\"; position: left 3, top 5)", 1).unwrap();
        assert_eq!((r.buyer.as_str(), r.item.as_str(), r.price.as_str(), r.league.as_str()), ("Käufer_Zwei", "Dread Trail, Laced Boots", "5 exalted", "Forbidden Rites"));
        assert_eq!((r.tab.as_str(), r.left, r.top, r.lang.as_str()), ("~price 5 exalted", Some(3), Some(5), "en"));
        assert_eq!(invite(&r), "/invite Käufer_Zwei");
        assert_eq!(price_in(&r.price, "de"), "5 Erhabene");
        assert_eq!(price_in("2 divine", "fr"), "2 Divins");
        assert_eq!(price_in("450 Exalted Orb", "de"), "450 Exalted Orb", "not a short id: as written");
        assert_eq!(trade_with(&r), "/tradewith Käufer_Zwei");
        // With a guild tag; a currency exchange.
        let g = parse("@From <LOYD> Someone: Hi, I'd like to buy your 3 Divine Orb for my 450 Exalted Orb in Forbidden Rites.", 1).unwrap();
        assert_eq!((g.buyer.as_str(), g.item.as_str(), g.price.as_str()), ("Someone", "3 Divine Orb", "450 Exalted Orb"));
    }

    #[test]
    fn german_and_french_and_what_is_no_request() {
        for lang in ["de", "fr", "en"] {
            let r = example(lang, 1);
            assert_eq!(r.lang, lang);
            assert!(!r.item.is_empty() && r.price.contains('5'), "{lang}: {r:?}");
            assert_eq!((r.left, r.top), (Some(3), Some(5)), "{lang}");
            assert!(thanks(&r).starts_with('@'));
        }
        // Whatever cannot be taken apart still shows (as the message).
        let odd = parse("@Von Spieler: Hey, ich würde gern deinen Ring kaufen, 3 ex ok?", 1).unwrap();
        assert!(odd.text.contains("Ring"));
        assert!(parse("@To Spieler: Hi, I would like to buy your ring listed for 1 exalted", 1).is_none(), "my own whisper");
        assert!(parse("@From Spieler: wanna group up?", 1).is_none(), "no request");
        assert!(parse("#Spieler: WTB ring 5 ex", 1).is_none(), "global chat");
        assert!(parse("Spieler hat Stufe 5 erreicht", 1).is_none());
    }
}
