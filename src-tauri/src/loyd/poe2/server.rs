//! The run as a page for OBS (a browser source) and for the overlay window:
//! `http://127.0.0.1:18732/poe2`. Only on this PC (127.0.0.1), read only,
//! a few small requests a second.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;

use super::Poe2;

/// The port asked for first; the next few are tried when it is taken.
pub const PORT: u16 = 18732;

const PAGE: &str = include_str!("page.html");
/// The "Jetzt ausweichen" notes' window (callouts.rs).
const CALLOUT: &str = include_str!("callout.html");
const ITEM: &str = include_str!("item.html");
const TREE: &str = include_str!("tree.html");
const TRADE: &str = include_str!("trade.html");
const PANEL: &str = include_str!("../panel.html");
// 2.1.39: the big tour (tour.rs).
const TOUR: &str = include_str!("tour.html");
const RECAP_JS: &str = include_str!("../recap.js");
const TIPS_JS: &str = include_str!("../tips.js");
/// 2.1.36: the shared look (spacing, type steps, a colour world per game) and our icons.
const UI_CSS: &str = include_str!("../ui.css");
const NEO_CSS: &str = include_str!("../neo.css");
const ICONS_JS: &str = include_str!("../icons.js");
/// The start page without a game (`crate::loyd::games`).
const START: &str = include_str!("../start.html");
/// Umbau: the hub – the main window at the app's start (start.html stays for old links).
pub const HUB: &str = include_str!("../hub.html");
/// Umbau (Steuerung wie die Vorlage): the overlay controls at the right edge, and the stage over the game.
pub const CONTROL: &str = include_str!("../control.html");
pub const STAGE: &str = include_str!("../stage.html");
const RELEASE_NOTES: &str = include_str!("../../../../src/loyd/release-notes.json");
const LOGO: &[u8] = include_bytes!("../../../../src/loyd/logo.png");
const FONT: &[u8] = include_bytes!("../../../../src/loyd/fonts/CormorantGaramond-var-latin.woff2");

/// Listen and serve on a thread of its own. The port it got, if any.
/// Umbau: an overlay's own key: `label` set for `part` when it is a real key and no other action has it
/// ("" clears it). {ok} or {ok: false, why: "part" | "bad" | "taken", with: the other action's name}.
pub fn part_key(dir: &std::path::Path, part: &str, label: &str) -> serde_json::Value {
    let Some(i) = super::parts::PARTS.iter().position(|p| *p == part) else { return serde_json::json!({ "ok": false, "why": "part" }) };
    if !label.is_empty() && super::keys::parse(label).is_none() {
        return serde_json::json!({ "ok": false, "why": "bad" });
    }
    // The game's (or Steam's) own keys: never taken from it (the same list as Settings, and plain letters/digits).
    if super::keys::game_key(label) {
        return serde_json::json!({ "ok": false, "why": "game" });
    }
    let me = super::keys::Action::Part(i as u8);
    let mut labels = super::keys::labels(dir);
    for (a, l) in labels.iter_mut() {
        if *a == me {
            *l = label.to_string();
        }
    }
    if let Some((_, with)) = super::keys::conflicts(&labels).into_iter().find(|(_, list)| list.contains(&me)) {
        let other = with.iter().find(|a| **a != me).map(|a| a.key().trim_start_matches("loyd.poe2.key.").to_string()).unwrap_or_default();
        return serde_json::json!({ "ok": false, "why": "taken", "with": other });
    }
    super::set_setting(me.key(), label);
    serde_json::json!({ "ok": true })
}

pub fn start(state: Arc<Mutex<Poe2>>) -> Option<u16> {
    let (listener, port) = (PORT..PORT + 5).find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok().map(|l| (l, p)))?;
    std::thread::Builder::new()
        .name("loyd-poe2-http".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let state = state.clone();
                std::thread::spawn(move || {
                    let _ = serve(stream, &state);
                });
            }
        })
        .ok()?;
    tracing::info!("loyd poe2: OBS source on http://127.0.0.1:{port}/poe2");
    Some(port)
}

fn serve(mut stream: TcpStream, state: &Arc<Mutex<Poe2>>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request = String::new();
    reader.read_line(&mut request)?;
    let mut parts = request.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/"));
    let path = target.split('?').next().unwrap_or("/");
    // Umbau 2, Teil C: a Spickzettel picture chosen in the main window – only with the page's token, a real
    // picture (by its bytes), at most 8 MB; kept in the app's folder (tools.rs).
    if method == "POST" && path == "/poe2/cheat/add" {
        let query = target.split_once('?').map_or("", |(_, q)| q);
        if !query.split('&').any(|kv| kv == format!("t={}", token())) {
            return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
        }
        let mut length = 0usize;
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
                break;
            }
            if let Some((k, v)) = header.split_once(':') {
                if k.trim().eq_ignore_ascii_case("content-length") {
                    length = v.trim().parse().unwrap_or(0);
                }
            }
        }
        if length == 0 || length > super::tools::MAX_BYTES {
            return respond(&mut stream, "413 Payload Too Large", "application/json", b"{\"ok\":false,\"why\":\"size\"}");
        }
        stream.set_read_timeout(Some(Duration::from_secs(15)))?;
        let mut body = vec![0u8; length];
        std::io::Read::read_exact(&mut reader, &mut body)?;
        let dir = state.lock().dir_path().to_path_buf();
        let out = match super::tools::add(&dir, &body, crate::clock::now_ms()) {
            Ok(name) => serde_json::json!({ "ok": true, "name": name }),
            Err(why) => serde_json::json!({ "ok": false, "why": why }),
        };
        fresh_state();
        return respond(&mut stream, "200 OK", "application/json", out.to_string().as_bytes());
    }
    // 2.4.0: „Eigenes Build“ – the code the player pasted (Ctrl+V in the window's field); it stays on this PC.
    if method == "POST" && path == "/poe2/own/add" {
        let query = target.split_once('?').map_or("", |(_, q)| q);
        let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).map(decode);
        if param("t").as_deref() != Some(token()) {
            return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
        }
        let mut length = 0usize;
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
                break;
            }
            if let Some((k, v)) = header.split_once(':') {
                if k.trim().eq_ignore_ascii_case("content-length") {
                    length = v.trim().parse().unwrap_or(0);
                }
            }
        }
        // The page sends at most a bit more than the longest code: too long is said in words.
        if length > 4 * super::buildcode::MAX_CODE {
            return respond(&mut stream, "413 Payload Too Large", "text/plain", b"size");
        }
        stream.set_read_timeout(Some(Duration::from_secs(15)))?;
        let mut body = vec![0u8; length];
        std::io::Read::read_exact(&mut reader, &mut body)?;
        let out = state.lock().own_add(&String::from_utf8_lossy(&body), param("cls").as_deref());
        fresh_state();
        return respond(&mut stream, "200 OK", "application/json; charset=utf-8", out.to_string().as_bytes());
    }
    if method == "POST" && (path == "/poe2/share" || path == "/poe2/recap/save") {
        // The picture to share (PNG, made on the page): saved under
        // Pictures\loyd.gg. Only with the page's token, at most 8 MB.
        let query = target.split_once('?').map_or("", |(_, q)| q);
        let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).map(decode);
        if param("t").as_deref() != Some(token()) {
            return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
        }
        let mut length = 0usize;
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
                break;
            }
            if let Some((k, v)) = header.split_once(':') {
                if k.trim().eq_ignore_ascii_case("content-length") {
                    length = v.trim().parse().unwrap_or(0);
                }
            }
        }
        if length == 0 || length > 8 * 1024 * 1024 {
            return respond(&mut stream, "413 Payload Too Large", "text/plain", b"size");
        }
        let mut body = vec![0u8; length];
        std::io::Read::read_exact(&mut reader, &mut body)?;
        let name = param("name").unwrap_or_else(|| "loyd-poe2".into());
        let saved = if path == "/poe2/recap/save" { super::share::save_recap(&body) } else { super::share::save_png(&body, &name) };
        return match saved {
            Ok(path) => {
                crate::loyd::diag::line(&format!("poe2 share: picture saved ({})", path.display()));
                crate::loyd::guide::with(|g| g.used("share"));
                respond(&mut stream, "200 OK", "text/plain; charset=utf-8", path.display().to_string().as_bytes())
            }
            Err(e) => respond(&mut stream, "500 Internal Server Error", "text/plain; charset=utf-8", e.as_bytes()),
        };
    }
    if method != "GET" {
        return respond(&mut stream, "405 Method Not Allowed", "text/plain", b"GET only");
    }
    match path {
        "/poe2" | "/poe2/" => {
            let page = PAGE.replace("__LOYD_TOKEN__", token());
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", page.as_bytes())
        }
        // 2.1.39: the big tour – its page, where the windows are, "Weiter"/"Überspringen".
        "/poe2/tour" => {
            let page = TOUR.replace("__LOYD_TOKEN__", token());
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", page.as_bytes())
        }
        "/poe2/tour/state" => {
            let lang = super::language(state.lock().dir_path());
            let json = match super::app_handle() {
                Some(app) => super::tour::state_json(&app, state, &lang),
                None => serde_json::json!({ "lang": lang, "step": null, "steps": [] }),
            };
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", json.to_string().as_bytes())
        }
        // 2.1.39: "Im Spiel anzeigen" – the chosen build as loydgg-<build>.build in the game's
        // BuildPlanner folder (only on this click; buildfile.rs), or the same file as a download.
        "/poe2/buildfile" | "/poe2/buildfile.build" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).map(decode);
            let (b, lang) = {
                let s = state.lock();
                let slug = param("slug").or_else(|| s.picked_slug().map(str::to_string));
                (slug.and_then(|sl| s.builds.get(&sl).cloned()), super::language(s.dir_path()))
            };
            // 2.1.53: „Im Spiel anzeigen“ without a build – never silent: the build list with a note.
            let Some(b) = b else {
                if path == "/poe2/buildfile" && param("t").as_deref() == Some(token()) {
                    state.lock().need_build();
                    fresh_state();
                    return respond(&mut stream, "200 OK", "application/json; charset=utf-8", br#"{"ok":false,"error":"noBuild"}"#);
                }
                return respond(&mut stream, "404 Not Found", "text/plain", b"no build");
            };
            if path == "/poe2/buildfile.build" {
                let text = serde_json::to_string_pretty(&super::buildfile::build_json(&b, &lang)).unwrap_or_default();
                let head = format!("application/octet-stream\r\nContent-Disposition: attachment; filename=\"{}\"", super::buildfile::file_name(&b.slug));
                return respond(&mut stream, "200 OK", &head, text.as_bytes());
            }
            if param("t").as_deref() != Some(token()) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            let out = match super::filter::folder() {
                Some(game) => match super::buildfile::write(&game, &b, &lang) {
                    Ok(p) => {
                        // 2.1.39: done once – the big golden card goes.
                        crate::loyd::guide::with(|g| g.used("buildFile"));
                        fresh_state();
                        serde_json::json!({ "ok": true, "file": p.file_name().map(|f| f.to_string_lossy().to_string()) })
                    }
                    Err(e) => serde_json::json!({ "ok": false, "error": e }),
                },
                None => serde_json::json!({ "ok": false, "error": "noGame" }),
            };
            crate::loyd::diag::line(&format!("build file: {out}"));
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", out.to_string().as_bytes())
        }
        "/poe2/tour/do" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).map(decode);
            if param("t").as_deref() != Some(token()) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            fresh_state();
            if let Some(app) = super::app_handle() {
                super::tour::act(&app, param("op").as_deref().unwrap_or("skip"));
            }
            respond(&mut stream, "200 OK", "text/plain", b"ok")
        }
        "/panel/recap.js" => respond(&mut stream, "200 OK", "text/javascript; charset=utf-8", RECAP_JS.as_bytes()),
        // 2.1.32: the Mini-Infos (tooltips) of every window, one file.
        "/poe2/tips.js" => respond(&mut stream, "200 OK", "text/javascript; charset=utf-8", TIPS_JS.as_bytes()),
        "/poe2/ui.css" => respond(&mut stream, "200 OK", "text/css; charset=utf-8", UI_CSS.as_bytes()),
        // Umbau 2: the new look (controls, stage, main window, overlays in the new look).
        "/poe2/neo.css" => respond(&mut stream, "200 OK", "text/css; charset=utf-8", NEO_CSS.as_bytes()),
        "/poe2/icons.js" => respond(&mut stream, "200 OK", "text/javascript; charset=utf-8", ICONS_JS.as_bytes()),
        "/panel" => {
            let page = PANEL.replace("__LOYD_TOKEN__", token());
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", page.as_bytes())
        }
        "/panel/state" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).map(decode);
            let lang = super::language(state.lock().dir_path());
            let g = param("g").unwrap_or_default();
            let json = match param("mode").as_deref() {
                // The choices on the cards show what is set now (TEST-18: "Normal"
                // looked chosen while the card was on "Alles").
                Some("intro") => crate::loyd::guide::with(|x| x.intro_json(&g, &lang)).map(|mut v| {
                    let s = state.lock();
                    v["card"] = s.card_json();
                    v["front"] = serde_json::json!(super::setting(s.dir_path(), super::FRONT_KEY).as_deref() != Some("false"));
                    v
                }),
                Some("recap") => Some(serde_json::json!({ "lang": lang, "recap": state.lock().last_recap() })),
                Some("searches") => Some(state.lock().searches_json()),
                // "Meine Ausrüstung" (2.1.32): everything kept as worn.
                Some("gear") => Some(state.lock().gear_json()),
                // 2.4.0: the player's own builds.
                Some("own") => Some(state.lock().own_json()),
                // The loot filter: installed where, or why not; the steps in the game.
                Some("fullscreen") => {
                    let (title, text) = super::fullscreen_text(&lang);
                    Some(serde_json::json!({ "lang": lang, "title": title, "text": text }))
                }
                Some("filter") => {
                    let s = state.lock();
                    let tier = super::filter::Tier::from(super::setting(s.dir_path(), super::filter::TIER_KEY).as_deref()).key();
                    let sounds = super::setting(s.dir_path(), super::filter::SOUND_KEY).as_deref() != Some("false");
                    Some(serde_json::json!({ "lang": lang, "filter": s.x.filter_result, "version": super::filter::VERSION, "tier": tier, "sounds": sounds }))
                }
                // "Karte anpassen": the card's look as set.
                Some("card") => {
                    let s = state.lock();
                    let on = |k: &str| super::setting(s.dir_path(), k).as_deref() != Some("false");
                    Some(serde_json::json!({ "lang": lang, "card": s.card_json(), "front": on(super::FRONT_KEY), "perf": super::setting(s.dir_path(), super::PERF_KEY).as_deref() == Some("true"), "liveNote": super::setting(s.dir_path(), super::attention::LIVE_NOTE_KEY).unwrap_or_else(|| "gross".into()), "keys": super::keys::labels(s.dir_path()).into_iter().find(|(a, _)| *a == super::keys::Action::Window).map(|(_, l)| l), "gear": s.x.worn.values().map(|m| m.len()).sum::<usize>() }))
                }
                // 2.1.37 Baukasten: the knob's menu; Umbau: the overlay library.
                Some("layout" | "library") => {
                    let s = state.lock();
                    // 2.1.37e: the Discord switch in the knob's menu.
                    let discord = crate::loyd::discord::Mode::from(super::setting(s.dir_path(), crate::loyd::discord::KEY).as_deref()) != crate::loyd::discord::Mode::Off;
                    // 2.1.51b „Lesbarkeit“: the size now for its slider.
                    // Umbau: each overlay's own key, and keys set twice.
                    let labels = super::keys::labels(s.dir_path());
                    let part_keys: serde_json::Map<String, serde_json::Value> = labels.iter().filter_map(|(a, l)| match a { super::keys::Action::Part(i) => super::parts::PARTS.get(*i as usize).map(|p| (p.to_string(), serde_json::json!(l))), _ => None }).collect();
                    let twice: Vec<String> = super::keys::conflicts(&labels).into_iter().map(|(l, _)| l).collect();
                    Some(serde_json::json!({ "lang": lang, "play": s.build_play(&lang), "layout": s.x.layout.json(), "parts": super::parts::PARTS, "discord": discord, "scale": s.scale, "profile": super::parts::Profiles::load(s.dir_path()).active, "profiles": super::parts::PROFILES, "partKeys": part_keys, "twice": twice, "home": super::parts::homes(&s.x.layout, s.scale), "homeScreen": super::parts::screen_size(), "cheat": super::tools::list(s.dir_path()), "showcase": super::demo::json() }))
                }
                // 2.1.36: the first start's questions: what is set now.
                Some("setup") => {
                    let s = state.lock();
                    let running = crate::loyd::games::running_now();
                    // 2.1.51: "fresh" – a new install (skipping the questions takes „Alles anzeigen“, the default).
                    Some(serde_json::json!({ "lang": lang, "card": s.card_json(), "game": running, "layout": s.x.layout.json(), "fresh": crate::loyd::new_install() }))
                }
                // 2.1.51: the report window – what is sent along.
                Some("report") => {
                    let mut v = state.lock().report_info(env!("CARGO_PKG_VERSION"));
                    v["lang"] = serde_json::json!(lang);
                    Some(v)
                }
                Some("features") => {
                    // 2.1.39: the large tiles – the area guide as a window or in the card, a build to show.
                    let (windows, build, lean, vendor) = {
                        let s = state.lock();
                        (s.x.layout.windows(), s.tree_url_at(None).is_some(), s.x.layout.is_lean(), s.vendor_line())
                    };
                    crate::loyd::guide::with(|x| {
                        x.used("features");
                        x.features_json(&lang)
                    })
                    .map(|mut v| {
                        v["windows"] = serde_json::json!(windows);
                        v["hasBuild"] = serde_json::json!(build);
                        // 2.1.50: lean "Einfach" – "✨ Alles einschalten" on top.
                        v["lean"] = serde_json::json!(lean);
                        // 2.1.51c (TEST-51b): the tile „Händler-Suche“ shows the text to copy.
                        v["vendor"] = serde_json::json!(vendor);
                        // 2.1.51: „🟢 X nutzen gerade die loyd.gg-App“ (loyd.gg's number and threshold).
                        crate::loyd::players::ask(crate::clock::now_ms());
                        v["playing"] = serde_json::json!(crate::loyd::players::shown());
                        v
                    })
                }
                _ => {
                    let mut n = crate::loyd::guide::note_json();
                    n["lang"] = serde_json::json!(lang);
                    Some(n)
                }
            }
            .unwrap_or_else(|| serde_json::json!({ "lang": lang, "cards": [], "features": [] }));
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", json.to_string().as_bytes())
        }
        "/panel/done" | "/panel/close" | "/panel/drag" | "/panel/size" | "/panel/intro" | "/panel/fdrag" | "/panel/fclose" | "/panel/setup" | "/update/install" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).map(decode);
            if param("t").as_deref() != Some(token()) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            match path {
                "/panel/done" => {
                    if let Some(g) = param("g") {
                        crate::loyd::guide::with(|x| x.set_intro_seen(&g));
                    }
                    crate::loyd::guide::close_panel();
                }
                "/panel/close" => crate::loyd::guide::close_panel(),
                // 2.1.36: the first start's questions answered ("done", with the
                // game), skipped, or asked again from "Was kann die App?".
                "/panel/setup" => match param("do").as_deref() {
                    Some("again") => {
                        // 2.1.51b: the whole first start again – the choice, then the three hints.
                        crate::loyd::guide::with(|x| x.first_start_again());
                        crate::loyd::guide::open_setup();
                    }
                    Some("skip") => {
                        crate::loyd::guide::with(|x| {
                            x.set_setup(false);
                            // 2.1.51: then the three hints (each with ×, „Alle überspringen“).
                            x.set_tour_short();
                            x.set_intro_seen("poe2");
                        });
                        crate::loyd::guide::close_panel();
                    }
                    Some("done") => {
                        crate::loyd::guide::with(|x| {
                            x.set_setup(false);
                            x.set_tour_short();
                        });
                        // Its card with the boxes and arrows ("Anleitung").
                        crate::loyd::guide::close_panel();
                        crate::loyd::games::start_intro("poe2");
                        crate::loyd::games::preview("poe2");
                    }
                    _ => {}
                },
                // From the overview: the introduction again.
                "/panel/intro" => {
                    crate::loyd::guide::with(|x| x.reset_intro());
                    crate::loyd::guide::open_intro("poe2");
                }
                // The overview's own header: move, close.
                "/panel/fdrag" | "/panel/fclose" => {
                    if let Some(open) = crate::loyd::guide::FEATURES_WINDOW.get() {
                        open(if path == "/panel/fdrag" { "#drag" } else { "#close" });
                    }
                }
                "/panel/drag" => {
                    if let Some(open) = crate::loyd::guide::PANEL.get() {
                        open(Some("drag"));
                    }
                }
                // The note's window as tall as its text.
                "/panel/size" => {
                    if let (Some(open), Some(h)) = (crate::loyd::guide::PANEL.get(), param("h").and_then(|h| h.parse::<u32>().ok())) {
                        let w = param("w").and_then(|w| w.parse::<u32>().ok()).unwrap_or(560);
                        open(Some(&format!("size:{h}x{w}")));
                    }
                }
                _ => crate::loyd::update::install_now(),
            }
            respond(&mut stream, "200 OK", "text/plain", b"ok")
        }
        // The QR code for the phone (made here, no service): the route on
        // loyd.gg in phone mode, where you are, your build.
        p if p.starts_with("/poe2/img/") => match super::img::get(&p["/poe2/img/".len()..]) {
            Some(bytes) => respond(&mut stream, "200 OK", "image/webp", bytes),
            // A picture fetched for newer data (data.rs), else a shape on the page.
            None => match super::app_dir().and_then(|d| super::data::cached_img(d, &p["/poe2/img/".len()..])) {
                Some(bytes) => respond(&mut stream, "200 OK", "image/webp", &bytes),
                None => respond(&mut stream, "404 Not Found", "text/plain", b"no"),
            },
        },
        "/poe2/qr" => {
            let url = state.lock().qr_url();
            let svg = qrcode::QrCode::new(url.as_bytes())
                .map(|c| c.render::<qrcode::render::svg::Color>().min_dimensions(200, 200).dark_color(qrcode::render::svg::Color("#080b1d")).light_color(qrcode::render::svg::Color("#ffffff")).build())
                .unwrap_or_default();
            respond(&mut stream, "200 OK", "image/svg+xml", svg.as_bytes())
        }
        "/poe2/item" => {
            let page = ITEM.replace("__LOYD_TOKEN__", token());
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", page.as_bytes())
        }
        "/poe2/item/state" => {
            let now = crate::clock::now_ms();
            let json = if super::demo::on() { state.lock().showcase_item(now, super::demo::since()) } else { state.lock().item_json() }.to_string();
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", json.as_bytes())
        }
        "/poe2/callout" => {
            let page = CALLOUT.replace("__LOYD_TOKEN__", token());
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", page.as_bytes())
        }
        // 2.1.47: a click on the live note opens the stream; × closes a note.
        "/poe2/callout/do" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).map(decode);
            if param("t").as_deref() != Some(token()) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            let now = crate::clock::now_ms();
            let kind = state.lock().note_kind_now(now);
            // 2.3.1: „Kein Platz für …“ – shown all the same, or only closed (the panel still says it).
            if kind == Some("dropped") {
                {
                    let mut s = state.lock();
                    s.x.drop_until = 0;
                    if param("op").as_deref() == Some("now") {
                        for p in s.x.layout.dropped.clone() {
                            s.x.layout.show_anyway(&p);
                        }
                        let dir = s.dir_path().to_path_buf();
                        s.x.layout.save(&dir);
                        s.dirty = true;
                    }
                }
                super::focus_game();
                return respond(&mut stream, "200 OK", "text/plain", b"ok");
            }
            // 2.3.1: „Item-Check ist aus – einschalten?“ – on (its window comes at once), never again, or only closed.
            if kind == Some("itemoff") {
                state.lock().item_off_do(param("op").as_deref().unwrap_or(""));
                super::focus_game();
                return respond(&mut stream, "200 OK", "text/plain", b"ok");
            }
            // 2.3.1 (#43, #46): the gear setup's note.
            if kind == Some("setup") {
                state.lock().gear_setup_do(param("op").as_deref().unwrap_or(""), now);
                super::focus_game();
                return respond(&mut stream, "200 OK", "text/plain", b"ok");
            }
            // 2.3.1 (#45): „Wer spielt gerade?“ and „Pausiert – weiter?“.
            if matches!(kind, Some("who" | "paused")) {
                let op = param("op").unwrap_or_default();
                if op == "other" {
                    let ok = state.lock().who_other(&param("n").unwrap_or_default(), param("l").and_then(|l| l.parse().ok()).unwrap_or(0), &param("c").unwrap_or_default(), now);
                    if ok {
                        super::focus_game();
                    }
                    return respond(&mut stream, "200 OK", "text/plain", if ok { b"ok" } else { b"no" });
                }
                state.lock().who_do(&op, param("n").as_deref().unwrap_or(""), now);
                if !matches!(op.as_str(), "more" | "form" | "back") {
                    super::focus_game();
                }
                return respond(&mut stream, "200 OK", "text/plain", b"ok");
            }
            // Spieltest n: „× Nicht mehr anzeigen“ on the hint – off for good (Settings turn it on again).
            if kind == Some("pane") {
                super::panes::hint_never();
                return respond(&mut stream, "200 OK", "text/plain", b"ok");
            }
            if param("op").as_deref() == Some("open") && kind == Some("live") {
                super::open_in_browser(crate::loyd::live::TWITCH);
            }
            // 2.1.48: the update note's [Jetzt] – install now (the overlay restarts, the game runs on), or
            // the Store page for the Store package; the example only closes.
            if param("op").as_deref() == Some("now") && kind == Some("update") {
                match state.lock().x.update_note {
                    Some((_, true)) | None => {}
                    Some((true, false)) => crate::loyd::store::open_store_page(),
                    Some((false, false)) => crate::loyd::update::install_now(),
                }
            }
            state.lock().close_note(now);
            respond(&mut stream, "200 OK", "text/plain", b"ok")
        }
        // 2.1.26: the passive tree's window (its frame) and the buyers' list.
        "/poe2/tree" => {
            let page = TREE.replace("__LOYD_TOKEN__", token());
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", page.as_bytes())
        }
        "/poe2/tree/state" => {
            let json = {
                let s = state.lock();
                let opacity = super::setting(s.dir_path(), super::wins::TREE_OPACITY_KEY).and_then(|v| v.parse::<u32>().ok()).unwrap_or(100).clamp(40, 100);
                serde_json::json!({ "seq": s.x.tree_seq, "url": s.x.tree_url, "own": s.own_picked(), "opacity": opacity, "lang": super::language(s.dir_path()), "buildNote": crate::loyd::remote::build_note(crate::clock::now_ms()) }).to_string()
            };
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", json.as_bytes())
        }
        // 2.4.0: nothing to be seen in the window – why (asked outside the lock).
        "/poe2/tree/check" => {
            let url = state.lock().x.tree_url.clone();
            let json = serde_json::json!({ "why": super::wins::tree_check(url.as_deref()) }).to_string();
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", json.as_bytes())
        }
        "/poe2/trade" => {
            let page = TRADE.replace("__LOYD_TOKEN__", token());
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", page.as_bytes())
        }
        "/poe2/trade/state" => {
            let json = state.lock().trades_json(crate::clock::now_ms()).to_string();
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", json.as_bytes())
        }
        "/poe2/callout/state" => {
            let json = state.lock().callout_json(crate::clock::now_ms()).to_string();
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", json.as_bytes())
        }
        // "🔎 Händler-Suche": the text to paste at the vendor (the page copies it).
        "/poe2/vendor" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            if !query.split('&').any(|kv| kv == format!("t={}", token())) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            let text = state.lock().vendor_text();
            crate::loyd::guide::with(|g| g.used("vendor"));
            respond(&mut stream, "200 OK", "text/plain; charset=utf-8", text.as_bytes())
        }
        // loyd-overlay: Spieltest o (Loyd: „Vorschau sieht so leer aus“) – the main window's preview of an overlay that would
        // show nothing in the game now: the Vorführ-Modus' example (the player's state untouched, nothing kept, not cached).
        "/poe2/state" if target.split_once('?').is_some_and(|(_, q)| q.split('&').any(|kv| kv == "example=1")) => {
            let now = crate::clock::now_ms();
            let json = {
                let mut s = state.lock();
                s.x.example_all = true;
                let v = s.showcase_state(now, now);
                s.x.example_all = false;
                v
            }
            .to_string();
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", json.as_bytes())
        }
        "/poe2/state" => {
            // 2.1.37: the card and every part window ask once a second – one answer
            // serves all of them for a moment (dropped at once by any change, `fresh_state`).
            let json = {
                let mut c = STATE_CACHE.lock();
                match c.as_ref() {
                    Some((at, j)) if at.elapsed() < Duration::from_millis(STATE_CACHE_MS) => j.clone(),
                    _ => {
                        // Umbau, Teil C: the Vorführ-Modus – the example's state, the player's untouched.
                        let now = crate::clock::now_ms();
                        let j = if super::demo::on() { state.lock().showcase_state(now, super::demo::since()) } else { state.lock().state_json(now) }.to_string();
                        *c = Some((std::time::Instant::now(), j.clone()));
                        j
                    }
                }
            };
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", json.as_bytes())
        }
        p if p.starts_with("/poe2/do/") => {
            // An overlay button: pause, split, reset (twice). Only with the
            // token the page was served with: another web page cannot read
            // it, so it cannot press the buttons through 127.0.0.1.
            let query = target.split_once('?').map_or("", |(_, q)| q);
            if !query.split('&').any(|kv| kv == format!("t={}", token())) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            fresh_state();
            // Umbau, Teil C: the example's clock is no clock of the player's.
            if super::demo::on() {
                return respond(&mut stream, "200 OK", "application/json", b"{\"done\":false}");
            }
            let done = super::keys::Action::from_name(&p["/poe2/do/".len()..]).is_some_and(|a| super::act(state, a));
            give_focus(state, p);
            let body: &[u8] = if done { b"{\"done\":true}" } else { b"{\"done\":false}" };
            respond(&mut stream, "200 OK", "application/json", body)
        }
        // The overlay page's own calls, each with the page's token.
        "/poe2/ui" | "/poe2/check" | "/poe2/drag" | "/poe2/partresize" | "/poe2/scale" | "/poe2/dismiss" | "/poe2/glossaryToggle" | "/poe2/dismissShare" | "/poe2/settings" | "/poe2/item/close" | "/poe2/item/drag" | "/poe2/item/size" | "/poe2/size" | "/poe2/features" | "/poe2/build" | "/poe2/recap" | "/poe2/missed" | "/poe2/item/trade" | "/poe2/item/price" | "/poe2/item/filter" | "/poe2/item/runes" | "/poe2/item/wear" | "/poe2/cardset" | "/poe2/cardpanel" | "/poe2/tree/do" | "/poe2/trade/do" | "/poe2/filter" | "/poe2/report" | "/poe2/updatecheck" | "/poe2/pickLog" | "/poe2/endgame" | "/poe2/endgame/open" | "/poe2/searches" | "/poe2/example" | "/poe2/item/unwear" | "/poe2/gear" | "/poe2/coach" | "/poe2/strip" | "/poe2/testquit" | "/poe2/reportok" | "/poe2/lang" | "/poe2/shareFolder" | "/poe2/char" | "/poe2/whoask" | "/poe2/restart" | "/poe2/layout" | "/poe2/discord" | "/poe2/gearsetup" | "/poe2/context" | "/poe2/support" | "/poe2/report/browser" | "/poe2/openapp" | "/poe2/watch" | "/poe2/cheat" | "/poe2/demo" | "/poe2/own" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).map(decode);
            if param("t").as_deref() != Some(token()) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            // Umbau, Teil C: while the Vorführ-Modus runs only the look and the places change – a press on an
            // example (a step, the build, the clock …) does nothing, so the player's own state stays as it was.
            if super::demo::on() && !super::demo::may(path) {
                return respond(&mut stream, "200 OK", "application/json", b"{}");
            }
            // Something was pressed: the next state is built anew (no old answer).
            if path != "/poe2/ui" && path != "/poe2/size" {
                fresh_state();
            }
            // Window moves are done after the state is let go: the window code
            // takes it too (TEST-10: × on the item window locked the app).
            let mut ops: Vec<super::WindowOp> = Vec::new();
            // 2.1.37 Baukasten: a part window's call names its part (`p`).
            let part = param("p").and_then(|p| super::parts::known(&p));
            if let Some(p) = part.filter(|p| *p != super::parts::KNOB) {
                *super::LAST_PART.lock() = Some(p);
            }
            let mut s = state.lock();
            match path {
                // Where its clickable places are: "x,y,w,h;…" in window pixels.
                "/poe2/ui" => {
                    let rects: Vec<(i32, i32, i32, i32)> = param("r")
                        .unwrap_or_default()
                        .split(';')
                        .filter_map(|r| {
                            let n: Vec<i32> = r.split(',').filter_map(|x| x.parse().ok()).collect();
                            (n.len() == 4).then(|| (n[0], n[1], n[2], n[3]))
                        })
                        .take(20)
                        .collect();
                    match part {
                        Some(p) => {
                            s.x.rects.insert(super::parts::label(p), rects);
                        }
                        None => s.buttons = rects,
                    }
                }
                // The knob and its menu: fold all in/out, a preset, a part on/off,
                // see-through, "Fixieren", "Anordnung zurücksetzen".
                "/poe2/layout" => {
                    let dir = s.dir_path().to_path_buf();
                    let scale_now = s.scale;
                    let mut scale_back: Option<f64> = None;
                    // 2.3.1: the item check switched on here – its switch in the settings too (else the chip says „on“ and nothing comes).
                    let mut item_on = false;
                    let lay = &mut s.x.layout;
                    match param("do").as_deref() {
                        Some("collapse") => lay.collapsed = !lay.collapsed,
                        Some("preset") => {
                            // 2.1.38: the card's Einfach/Profi follows the windows' (one switch, not two).
                            let v = param("v").unwrap_or_default();
                            lay.set_preset(&v);
                            if super::CARD_MODES.contains(&v.as_str()) {
                                super::set_setting(super::CARD_MODE_KEY, &v);
                            }
                        }
                        Some("part") => {
                            let p = param("v").unwrap_or_default();
                            lay.set_on(&p, param("on").as_deref() == Some("1"));
                            lay.collapsed = false;
                            // Spieltest i: switched on by hand – no longer among the ones left out.
                            lay.dropped.retain(|d| *d != p);
                            item_on = p == super::parts::ITEM && param("on").as_deref() == Some("1");
                        }
                        // 2.3.1: „Doch zeigen“ – overlays left out for want of room (one, or „all“ of them).
                        Some("show") => {
                            let v = param("v").unwrap_or_default();
                            for p in if v == "all" { lay.dropped.clone() } else { vec![v] } {
                                lay.show_anyway(&p);
                            }
                            ops.push(super::WindowOp::Parts("relayout"));
                        }
                        // Umbau 4: a ready set („Einsteiger“, „Standard“, „Alles“) – the overlays on/off, places and sizes stay.
                        Some("set") => {
                            if lay.apply_set(&param("v").unwrap_or_default()) {
                                item_on = lay.is_on(super::parts::ITEM);
                                // 2.3.0 (Loyd: beim Set fragen „Aufräumen“ oder „Meine Plätze behalten“): tidy=1 – every one anew.
                                if param("tidy").as_deref() == Some("1") {
                                    super::parts::tidy(lay, scale_now);
                                }
                                ops.push(super::WindowOp::Parts("places"));
                            }
                        }
                        // 2.3.0: „Aufräumen“ – every overlay that is on anew without overlap; „Rückgängig“; the update's
                        // question answered „Meine Plätze behalten“.
                        Some("tidy") => {
                            super::parts::tidy(lay, scale_now);
                            ops.push(super::WindowOp::Parts("places"));
                        }
                        Some("untidy") => {
                            scale_back = super::parts::untidy(lay);
                            ops.push(super::WindowOp::Parts("places"));
                        }
                        Some("tidyKeep") => lay.tidy_ask = false,
                        Some("opacity") => {
                            let v = param("n").and_then(|n| n.parse::<u8>().ok()).unwrap_or(super::parts::DEFAULT_OPACITY);
                            lay.set_opacity(&param("v").unwrap_or_default(), v);
                        }
                        // 2.1.51b „Lesbarkeit“: one see-through for every window at once.
                        Some("opacityAll") => {
                            let v = param("n").and_then(|n| n.parse::<u8>().ok()).unwrap_or(super::parts::DEFAULT_OPACITY);
                            for p in super::parts::PARTS {
                                lay.set_opacity(p, v);
                            }
                        }
                        Some("lock") => lay.locked = param("on").as_deref() == Some("1"),
                        // 2.1.41: Kompakt / Normal / Groß per part (the knob's menu).
                        Some("size") => {
                            lay.set_size(&param("v").unwrap_or_default(), &param("n").unwrap_or_default());
                            ops.push(super::WindowOp::Parts("relayout"));
                        }
                        Some("reset") => ops.push(super::WindowOp::Parts("reset")),
                        // 2.1.50: "✨ Alles einschalten" (lean "Einfach" → every note and window as before);
                        // "Mehr Funktionen?" closed for good.
                        Some("allOn") => {
                            super::lean::all_on(lay);
                            item_on = true;
                            ops.push(super::WindowOp::Parts("relayout"));
                        }
                        Some("moreSeen") => super::set_setting(super::lean::MORE_KEY, "true"),
                        // 2.1.51: the first start's choice („Alles anzeigen (wie im Video)“ or „Einfach“).
                        Some("firstLook") => {
                            let mode = super::lean::first_look(lay, param("v").as_deref() == Some("simple"));
                            super::set_setting(super::CARD_MODE_KEY, mode);
                            ops.push(super::WindowOp::Parts("relayout"));
                        }
                        Some("menu") => ops.push(super::WindowOp::Parts("menu")),
                        // Umbau: the edit mode – on: every overlay shows, moves, snaps; "Fertig": locked again.
                        Some("edit") => {
                            let on = param("on").as_deref() == Some("1");
                            lay.edit = on;
                            lay.gear = None;
                            if on {
                                lay.collapsed = false;
                            } else {
                                lay.locked = true;
                            }
                            ops.push(super::WindowOp::Parts("relayout"));
                        }
                        // Umbau: the card players' note – „Rückgängig“ (the one card again) or × (seen).
                        Some("undoCard") => {
                            super::parts::undo_card(lay);
                            ops.push(super::WindowOp::Parts("relayout"));
                        }
                        Some("cardNoteSeen") => lay.card_note = false,
                        // Umbau: an overlay's ⚙ (the stage: game dimmed, its settings, a live preview) – or closed.
                        Some("gear") => lay.gear = param("v").and_then(|p| super::parts::known(&p)).filter(|p| *p != super::parts::KNOB).map(str::to_string),
                        // Umbau: pinned – it stays where it is, also in the edit mode.
                        Some("pin") => {
                            if let Some(p) = param("v").and_then(|p| super::parts::known(&p)) {
                                if !lay.pinned.remove(p) {
                                    lay.pinned.insert(p.to_string());
                                }
                            }
                        }
                        // Umbau 2: the overlay editor in the main window – an overlay put on its place before the game
                        // (physical px on the screen, as the windows keep them); also a shared layout's places.
                        Some("place") => {
                            let p = param("v").and_then(|p| super::parts::known(&p)).filter(|p| *p != super::parts::KNOB);
                            let xy = (param("x").and_then(|x| x.parse::<i32>().ok()), param("y").and_then(|y| y.parse::<i32>().ok()));
                            if let (Some(p), (Some(x), Some(y))) = (p, xy) {
                                if (-20_000..=20_000).contains(&x) && (-20_000..=20_000).contains(&y) {
                                    lay.places.insert(p.to_string(), (x, y));
                                    // Umbau 2: the others keep their place (nothing moves by itself).
                                    ops.push(super::WindowOp::Parts("freeze"));
                                    ops.push(super::WindowOp::Parts("places"));
                                }
                            }
                        }
                        // Umbau 2 (Loyd: „Ecke ändert Breite und Höhe – auch im Overlay-Editor im Hauptfenster“): an overlay's
                        // size there (logical px at zoom 1); the others keep their place.
                        Some("box") => {
                            if let Some(p) = param("v").and_then(|p| super::parts::known(&p)).filter(|p| *p != super::parts::KNOB) {
                                if let Some(w) = param("w").and_then(|w| w.parse::<f64>().ok()) {
                                    lay.set_wide(p, w);
                                }
                                if let Some(h) = param("h").and_then(|h| h.parse::<f64>().ok()) {
                                    lay.set_tall(p, h);
                                }
                                ops.push(super::WindowOp::Parts("freeze"));
                                ops.push(super::WindowOp::Parts("relayout"));
                            }
                        }
                        // Umbau: one overlay back to its home place (its ↺).
                        Some("resetPart") => {
                            if let Some(p) = param("v").and_then(|p| super::parts::known(&p)).filter(|p| *p != super::parts::KNOB) {
                                ops.push(super::WindowOp::PartReset(p));
                            }
                        }
                        // Umbau (Stream-Profil): the overlays out of recordings and streams (on the screen they stay).
                        Some("capture") => lay.capture_hidden = param("on").as_deref() == Some("1"),
                        // Umbau, Teil D: an overlay „Immer“ or „Nur wenn passend“.
                        // Spieltest j: „Bei offenen Spielfenstern ausblenden“ (a setting for every overlay).
                        Some("paneHide") => {
                            let on = param("on").as_deref() == Some("1");
                            super::set_setting(super::panes::KEY, if on { "true" } else { "false" });
                            super::panes::set_on(on);
                        }
                        Some("fit") => lay.set_fit(&param("v").unwrap_or_default(), param("on").as_deref() == Some("1")),
                        // Umbau: „Was zeigen“ – a line of an overlay on or off.
                        Some("sub") => {
                            let (p, sub) = (param("v").unwrap_or_default(), param("s").unwrap_or_default());
                            lay.set_sub(&p, &sub, param("on").as_deref() == Some("1"));
                        }
                        // Umbau: a profile (Kampagne / Endgame / Stream).
                        Some("profile") => {
                            let mut ps = super::parts::Profiles::load(&dir);
                            if ps.switch(lay, &param("v").unwrap_or_default()) {
                                ps.save(&dir);
                                ops.push(super::WindowOp::Parts("places"));
                            }
                        }
                        _ => {}
                    }
                    if item_on {
                        s.item_check_enable();
                    }
                    s.x.layout.save(&dir);
                    if let Some(sc) = scale_back {
                        s.scale = sc;
                        let _ = crate::atomic_file::write(&dir.join("poe2-scale.json"), sc.to_string().as_bytes());
                        ops.push(super::WindowOp::Scale(sc));
                    }
                }
                // 2.1.37: who plays (one of yours, or "new"), and "↻ Neu starten".
                "/poe2/char" => match param("name").as_deref() {
                    // 2.3.1 (#45): picked by hand – it plays (who.rs).
                    Some("new") => s.pick_char(None, crate::clock::now_ms()),
                    Some(n) => s.pick_char(Some(n), crate::clock::now_ms()),
                    None => {}
                },
                // 2.3.1: „Wer spielt gerade?“ (or „Anderer Charakter“) opened by hand.
                "/poe2/whoask" => {
                    s.x.who.closed = false;
                    s.x.who.form = param("form").is_some();
                    s.x.who.opened = crate::clock::now_ms();
                }
                "/poe2/restart" => s.restart_progress(),
                // Umbau 2, Teil C: the stopwatch's buttons; the Spickzettel's ‹ › and a picture removed.
                "/poe2/watch" => {
                    let now = crate::clock::now_ms();
                    match param("do").as_deref() {
                        Some("toggle") => s.x.watch.toggle(now),
                        Some("reset") => s.x.watch.reset(),
                        _ => {}
                    }
                }
                // Umbau, Teil C: the Vorführ-Modus on/off, its mark, the item check's example.
                "/poe2/demo" => {
                    if let Some(on) = param("on") {
                        super::demo::set(on == "1", crate::clock::now_ms());
                    }
                    if let Some(b) = param("badge") {
                        super::demo::set_badge(b == "1");
                    }
                    if param("item").is_some() {
                        super::demo::ask_item();
                    }
                }
                "/poe2/cheat" => {
                    let dir = s.dir_path().to_path_buf();
                    let n = super::tools::list(&dir).len();
                    match param("do").as_deref() {
                        Some("next") if n > 0 => s.x.cheat_i = (s.x.cheat_i.min(n - 1) + 1) % n,
                        Some("prev") if n > 0 => s.x.cheat_i = (s.x.cheat_i.min(n - 1) + n - 1) % n,
                        Some("del") => {
                            super::tools::remove(&dir, &param("f").unwrap_or_default());
                        }
                        _ => {}
                    }
                }
                // „Hauptfenster öffnen“ – the main window, in front.
                "/poe2/openapp" => {
                    if let Some(app) = super::app_handle() {
                        std::thread::spawn(move || crate::loyd::games::open_main(&app));
                    }
                }
                // 2.1.37e: Discord-Status on/off from the knob's menu (the mode from Settings kept).
                "/poe2/discord" => {
                    let now = super::setting(s.dir_path(), crate::loyd::discord::KEY);
                    let before = super::setting(s.dir_path(), crate::loyd::discord::BEFORE_KEY);
                    let (v, keep) = crate::loyd::discord::switch(param("on").as_deref() == Some("1"), now.as_deref(), before.as_deref());
                    if let Some(k) = keep {
                        super::set_setting(crate::loyd::discord::BEFORE_KEY, &k);
                    }
                    super::set_setting(crate::loyd::discord::KEY, &v);
                }
                "/poe2/check" => {
                    if let Some(step) = param("step") {
                        s.check(&step, param("on").as_deref() != Some("0"));
                    }
                }
                "/poe2/dismiss" => s.dismiss_warning(),
                "/poe2/glossaryToggle" => {
                    s.glossary_open = !s.glossary_open;
                    crate::loyd::guide::with(|g| g.used("glossary"));
                }
                // "Nichts vergessen": one reward (×) or all gone.
                "/poe2/missed" => s.missed_do(&param("do").unwrap_or_default(), &param("id").unwrap_or_default()),
                // The tree window's frame: move, size, close, how see-through,
                // or the page in the browser instead.
                "/poe2/tree/do" => match param("op").as_deref() {
                    Some("drag") => ops.push(super::WindowOp::Tree("drag")),
                    Some("resize") => ops.push(super::WindowOp::Tree("resize")),
                    Some("close") => ops.push(super::WindowOp::Tree("close")),
                    // 2.4.0: „Nochmal versuchen“ – the page anew, with the build as it is now.
                    Some("again") => {
                        if s.x.tree_url.is_none() || s.own_picked() {
                            s.x.tree_url = s.tree_url_at(None);
                        }
                        s.x.tree_seq += 1;
                    }
                    Some("opacity") => {
                        if let Some(v) = param("v").and_then(|v| v.parse::<u32>().ok()).filter(|v| (40..=100).contains(v)) {
                            super::set_setting(super::wins::TREE_OPACITY_KEY, &v.to_string());
                        }
                    }
                    Some("browser") => {
                        if let Some(u) = s.x.tree_url.clone().filter(|u| super::wins::tree_url_ok(u)) {
                            super::open_in_browser(&u.replace("&app=1", ""));
                        }
                    }
                    _ => {}
                },
                // Kaufanfragen: one away, all away, a text copied (the page
                // copies it; then the keyboard back to the game), its height.
                "/poe2/trade/do" => match param("op").as_deref() {
                    Some("size") => ops.push(super::WindowOp::TradeHeight(param("h").and_then(|h| h.parse().ok()).unwrap_or(160.0))),
                    Some("drag") => ops.push(super::WindowOp::TradeDrag),
                    Some(op) => s.trade_do(op, param("id").and_then(|i| i.parse().ok()).unwrap_or(0)),
                    None => {}
                },
                // "Leveling-Filter installieren" (introduction, "Was kann die App?").
                // The loot filter: install (default), "Erledigt ✓", "Später
                // erinnern", the card's line away for good, the steps again.
                "/poe2/filter" => match param("do").as_deref() {
                    Some("done") => {
                        super::set_setting(super::filter::DONE_KEY, "true");
                        crate::loyd::guide::PANEL.get().map(|open| open(None));
                    }
                    Some("later") => {
                        crate::loyd::guide::PANEL.get().map(|open| open(None));
                    }
                    Some("lineoff") => super::set_setting(super::filter::LINE_KEY, "false"),
                    // The step (Sanft / Normal / Streng) and the sounds: set,
                    // the file written by the watcher (with its note).
                    Some("tier") => {
                        if let Some(v) = param("v").filter(|v| ["gentle", "normal", "strict"].contains(&v.as_str())) {
                            super::set_setting(super::filter::TIER_KEY, &v);
                        }
                    }
                    Some("sounds") => {
                        if let Some(v) = param("v").filter(|v| v == "true" || v == "false") {
                            super::set_setting(super::filter::SOUND_KEY, &v);
                        }
                    }
                    Some("show") => {
                        if s.x.filter_result.is_none() {
                            s.write_filter();
                        }
                        crate::loyd::guide::PANEL.get().map(|open| open(Some("/panel?mode=filter")));
                    }
                    _ => {
                        s.write_filter();
                        if param("show").as_deref() == Some("1") {
                            crate::loyd::guide::PANEL.get().map(|open| open(Some("/panel?mode=filter")));
                        }
                    }
                },
                // "Ordner auswählen": Windows' folder picker; the Client.txt in it
                // is kept (poe2-settings.json) and read at once.
                "/poe2/pickLog" => {
                    let dir = s.dir_path().to_path_buf();
                    std::thread::spawn(move || super::pick_log(&dir));
                }
                // "Bitte aktualisieren" (loyd.gg's minVersion): look for the update now.
                // 2.1.47: the Store package updates through the Store – its page opens.
                "/poe2/updatecheck" if crate::loyd::store::is_store() => crate::loyd::store::open_store_page(),
                "/poe2/updatecheck" => super::set_setting(crate::loyd::update::CHECK_NOW_KEY, &crate::clock::now_ms().to_string()),
                // "🐞 Fehler melden": loyd.gg's form with where you are (no name).
                "/poe2/report" => {
                    // "Neue Meldung" on the "behoben" line: that one is seen.
                    s.report_seen();
                    // 2.1.51: our own report window (text, kind, optional name); the browser form from there.
                    if let Some(open) = crate::loyd::guide::PANEL.get() {
                        open(Some("/panel?mode=report"));
                    }
                }
                // 2.1.51: „Im Browser öffnen“ in the report window – loyd.gg's form as before.
                "/poe2/report/browser" => {
                    let url = s.report_url(env!("CARGO_PKG_VERSION"));
                    std::thread::spawn(move || super::open_report(&url));
                }
                // The endgame plan: a step ticked, the plan hidden, or its page
                // on loyd.gg (only the plan's own link, loyd.gg only).
                // "Beispiel zeigen" (Was kann die App?).
                "/poe2/example" => s.example(&param("what").unwrap_or_default(), crate::clock::now_ms()),
                // Such-Texte: our window with the copy buttons.
                "/poe2/searches" => {
                    if let Some(open) = crate::loyd::guide::PANEL.get() {
                        open(Some("/panel?mode=searches"));
                    }
                    crate::loyd::guide::with(|g| g.used("searches"));
                }
                "/poe2/endgame" => s.endgame_do(&param("do").unwrap_or_default(), &param("id").unwrap_or_default()),
                "/poe2/endgame/open" => {
                    if let Some(u) = s.x.endgame.url.clone() {
                        super::open_in_browser(&u);
                    }
                }
                // "📌 Das trage ich" (the item shown is the one worn).
                // 2.1.49: a search line on/off or its minimum (no request).
                "/poe2/item/filter" => s.price_filter(param("i").and_then(|i| i.parse().ok()).unwrap_or(usize::MAX), param("op").as_deref().unwrap_or("")),
                "/poe2/item/runes" => s.set_runes(param("v").as_deref() == Some("true")),
                "/poe2/item/wear" if param("do").as_deref() == Some("other") => s.wear_other(),
                "/poe2/item/wear" => s.wear_item(param("n").and_then(|n| n.parse().ok()).unwrap_or(1), param("hand").as_deref()),
                // 2.1.32: × at a kept place: free again.
                "/poe2/item/unwear" => match param("hand") {
                    // 2.1.35: one hand of a weapon set.
                    Some(h) => s.unwear_hand(param("n").and_then(|n| n.parse().ok()).unwrap_or(1), &h),
                    None => s.unwear_item(param("n").and_then(|n| n.parse().ok()).unwrap_or(1)),
                },
                // "Meine Ausrüstung": one piece away, all of it, or the window.
                "/poe2/gear" => match param("do").as_deref() {
                    Some("drop") => s.gear_drop(&param("who").unwrap_or_default(), &param("key").filter(|k| !k.is_empty()).unwrap_or_else(|| "#none".into())),
                    Some("clear") => s.gear_drop("*", ""),
                    _ => {
                        if let Some(open) = crate::loyd::guide::PANEL.get() {
                            open(Some("/panel?mode=gear"));
                        }
                    }
                },
                // 2.1.34: a test build ends cleanly from outside (its own token
                // only; nothing in a real install).
                "/poe2/testquit" => {
                    if let Some(app) = super::app_handle().filter(crate::loyd::tray::test_instance) {
                        std::thread::spawn(move || {
                            std::thread::sleep(std::time::Duration::from_millis(200));
                            crate::app::quit_app(app);
                        });
                    }
                }
                // "✅ Deine Meldung wurde behoben": × (2.1.35).
                "/poe2/reportok" => s.report_seen(),
                // 2.1.51: „Ausrüstung in 1 Minute einrichten“ (start, skip, back, stop, later).
                "/poe2/gearsetup" => s.gear_setup_do(param("do").as_deref().unwrap_or(""), crate::clock::now_ms()),
                // 2.1.51b: the context line – ×, „Nicht mehr zeigen“, „✓ Hab ich“.
                "/poe2/context" => s.context_do(&param("do").unwrap_or_default(), &param("k").unwrap_or_default(), &param("id").unwrap_or_default()),
                // 2.1.36: the language from the card's head or the first start.
                "/poe2/lang" => super::set_language(&param("v").unwrap_or_default()),
                // 2.1.36: "Ordner öffnen" after sharing: only our own folders.
                "/poe2/shareFolder" => {
                    let dir = if param("which").as_deref() == Some("recap") { super::share::recap_dir() } else { super::share::share_dir() };
                    if let Some(d) = dir.filter(|d| d.is_dir()) {
                        if let Err(e) = tauri_plugin_opener::open_path(d.display().to_string(), None::<&str>) {
                            crate::loyd::diag::line(&format!("share folder not opened: {e}"));
                        }
                    }
                }
                // "Erster Start in 20 Sekunden": done / skipped, or again.
                "/poe2/coach" => match param("do").as_deref() {
                    Some("again") => crate::loyd::guide::with(|g| g.start_coach()).unwrap_or(()),
                    // 2.1.38: the tour – "Weiter" and "Überspringen".
                    Some("tourNext") => crate::loyd::guide::with(|g| g.tour_next()).unwrap_or(()),
                    Some("tourSkip") => crate::loyd::guide::with(|g| g.tour_skip()).unwrap_or(()),
                    // 2.1.39: „Neu: Tour ansehen?“ – Ja / Nein.
                    Some("tourNewsYes") => crate::loyd::guide::with(|g| g.tour_news_answer(true)).unwrap_or(()),
                    Some("tourNewsNo") => crate::loyd::guide::with(|g| g.tour_news_answer(false)).unwrap_or(()),
                    // 2.1.39: "Nein danke" on the golden "Im Spiel anzeigen" card.
                    Some("bfNo") => crate::loyd::guide::with(|g| g.used("buildFileNo")).unwrap_or(()),
                    _ => crate::loyd::guide::with(|g| g.coach_done()).unwrap_or(()),
                },
                // "🆕 X neue Funktionen": × closes it; "ansehen" opens the overview at the new ones.
                // 2.1.37c: "Alles klar" on the preview after the first start.
                "/poe2/strip" if param("do").as_deref() == Some("preview") => crate::loyd::games::end_preview(),
                "/poe2/strip" if param("do").as_deref() == Some("tipoff") => {
                    crate::loyd::guide::with(|g| g.close_tips());
                }
                "/poe2/strip" => {
                    crate::loyd::guide::with(|g| g.close_strip());
                    if param("do").as_deref() == Some("open") {
                        crate::loyd::guide::open_features("poe2&focus=new");
                    }
                }
                // The price's trade page (GGG's official trade site only).
                "/poe2/item/trade" => {
                    if let Some(url) = s.x.item_price.as_ref().and_then(|p| p["url"].as_str()).filter(|u| super::price::trade_url_ok(u)) {
                        super::open_in_browser(url);
                    }
                }
                // "Karte anpassen" (the gear, the introduction).
                "/poe2/cardpanel" => {
                    if let Some(open) = crate::loyd::guide::PANEL.get() {
                        open(Some("/panel?mode=card"));
                    }
                }
                "/poe2/cardset" => {
                    let (k, v) = (param("k").unwrap_or_default(), param("v").unwrap_or_default());
                    let ok = match k.as_str() {
                        super::CARD_MODE_KEY => super::CARD_MODES.contains(&v.as_str()),
                        super::CARD_OPACITY_KEY => v.parse::<u32>().is_ok_and(|o| (40..=100).contains(&o)),
                        super::FRONT_KEY => v == "true" || v == "false",
                        super::PERF_KEY => v == "true" || v == "false",
                        super::attention::LIVE_NOTE_KEY => super::attention::LIVE_MODES.contains(&v.as_str()),
                        super::CARD_FOLD_KEY => super::fold_ok(&v),
                        super::FOLD_TIP_KEY => v == "false",
                        // 2.1.40: the Drops note closed for this day ("2026-12-12").
                        super::DROPS_KEY => v.len() == 10 && v.chars().all(|c| c.is_ascii_digit() || c == '-'),
                        super::GUIDE_BTN_KEY => v == "true" || v == "false",
                        super::ITEM_DETAILS_KEY => v == "true" || v == "false",
                        k => k.strip_prefix("loyd.poe2.card.").is_some_and(|p| super::CARD_PARTS.contains(&p)) && (v == "true" || v == "false"),
                    };
                    if ok {
                        // A mode chosen: the parts as that mode has them.
                        if k == super::CARD_MODE_KEY {
                            for p in super::CARD_PARTS {
                                super::set_setting(&format!("loyd.poe2.card.{p}"), "true");
                            }
                            // 2.1.38 (a tester switched to Profi and got no area guide): with the
                            // part windows, Einfach/Profi anywhere (the windows' head, Karte
                            // anpassen, the first start) is the windows' preset – every Profi
                            // window shows at once, own switches cleared.
                            if s.x.layout.follow_mode(&v) {
                                let dir = s.dir_path().to_path_buf();
                                s.x.layout.save(&dir);
                            }
                        }
                        super::set_setting(&k, &v);
                        if k != super::CARD_FOLD_KEY {
                            crate::loyd::guide::with(|g| g.used("cardLook"));
                        }
                    }
                }
                // The gear: the app's Settings (same as the start page's).
                "/poe2/settings" => crate::loyd::games::start_page_op("settings"),
                "/poe2/item/close" | "/poe2/item/drag" | "/poe2/item/size" => {
                    let op = match path {
                        "/poe2/item/close" => super::WindowOp::ItemClose,
                        "/poe2/item/drag" => super::WindowOp::ItemDrag,
                        _ => super::WindowOp::ItemHeight(param("h").and_then(|h| h.parse().ok()).unwrap_or(200.0)),
                    };
                    if op == super::WindowOp::ItemClose {
                        s.item = None;
                    }
                    ops.push(op);
                }
                // ✨ on the card: "Was kann die App?" while playing.
                "/poe2/features" => crate::loyd::guide::open_features("poe2"),
                "/poe2/support" => s.support_do(&param("do").unwrap_or_default(), &param("a").unwrap_or_default()),
                "/poe2/recap" => {
                    super::support::with(s.dir_path(), |x| x.success(crate::clock::now_ms()));
                    if let Some(open) = crate::loyd::guide::PANEL.get() {
                        open(Some("/panel?mode=recap"));
                    }
                }
                // 2.4.0: the window „Eigenes Build“, and its buttons.
                "/poe2/own" => match param("do") {
                    Some(what) => s.own_do(&what, &param("slug").unwrap_or_default(), &param("arg").unwrap_or_default()),
                    None => {
                        if let Some(open) = crate::loyd::guide::PANEL.get() {
                            open(Some("/panel?mode=own"));
                        }
                    }
                },
                // The build's buttons on the card (builds.rs).
                "/poe2/build" => {
                    let what = param("do").unwrap_or_default();
                    // 2.1.53: never silent – no build: the build list opens with a note (`need_build`).
                    if what == "guide" {
                        match s.build_url() {
                            Some(url) => super::open_in_browser(&url),
                            None => s.need_build(),
                        }
                    } else if what == "tree" {
                        // The app's own window (2.1.26), at the node clicked ("Nächster Punkt").
                        let node = param("arg").filter(|a| !a.is_empty());
                        match s.tree_url_at(node.as_deref()) {
                            Some(url) => {
                                s.x.tree_url = Some(url);
                                ops.push(super::WindowOp::Tree("open"));
                            }
                            // 2.4.0: an own build whose way the page cannot take: said in the window.
                            None if s.own_picked() => {
                                s.x.tree_url = None;
                                ops.push(super::WindowOp::Tree("open"));
                            }
                            None => s.need_build(),
                        }
                    } else {
                        s.build_do(&what, &param("arg").unwrap_or_default());
                    }
                }
                // The card's height, as its content needs (CSS px).
                "/poe2/size" => {
                    let h = param("h").and_then(|h| h.parse().ok()).unwrap_or(520.0);
                    // 2.1.37c: how tall the part's content really is (before it scrolls): the
                    // layout plans with that, not with the window it has now.
                    if let (Some(p), Some(need)) = (part, param("need").and_then(|n| n.parse::<f64>().ok())) {
                        // In steps of 60 px: small changes of the content never move the layout.
                        s.x.part_need.insert(p.to_string(), (need.clamp(30.0, 4000.0) / 60.0).ceil() * 60.0);
                    }
                    // Spieltest i: where its core ends, and whether it shows anything at all (places::reflow).
                    if let Some(p) = part {
                        if let Some(c) = param("core").and_then(|n| n.parse::<f64>().ok()) {
                            s.x.part_core.insert(p.to_string(), c.clamp(0.0, 4000.0));
                        }
                        match param("empty").as_deref() {
                            Some("1") => { s.x.part_empty.insert(p.to_string()); }
                            Some(_) => { s.x.part_empty.remove(p); }
                            None => {}
                        }
                    }
                    ops.push(match part {
                        Some(p) => super::WindowOp::PartSize(p, h),
                        None => super::WindowOp::CardHeight(h),
                    });
                }
                // 2.1.41: a part window's height pulled at its corner (parts.rs resize).
                "/poe2/partresize" => {
                    if let Some(p) = part {
                        let axis = match param("axis").as_deref() { Some("w") => "w", Some("h") => "h", _ => "both" };
                        ops.push(super::WindowOp::PartResize(p, axis));
                    }
                }
                "/poe2/drag" => ops.push(match part {
                    // Umbau 2: the handle outside the edit mode.
                    Some(p) if param("free").as_deref() == Some("1") => super::WindowOp::PartFree(p),
                    Some(p) => super::WindowOp::PartDrag(p),
                    None => super::WindowOp::Drag,
                }),
                "/poe2/scale" => {
                    let d: f64 = param("d").and_then(|d| d.parse().ok()).unwrap_or(0.0);
                    // 2.1.51b „Lesbarkeit“: the slider sets the size itself (`v`, 0.7–1.6).
                    let to = param("v").and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(s.scale + d * 0.1);
                    s.scale = (to * 10.0).round() / 10.0;
                    // 2.3.0: down to 50 % – the arrangement makes it smaller where the screen has too little room.
                    s.scale = s.scale.clamp(if to < 0.7 { 0.5 } else { 0.7 }, 1.6);
                    let _ = crate::atomic_file::write(&s.dir_path().join("poe2-scale.json"), s.scale.to_string().as_bytes());
                    ops.push(super::WindowOp::Scale(s.scale));
                }
                _ => {}
            }
            let f = s.window_op.clone();
            drop(s);
            if let Some(f) = f {
                for op in ops {
                    f(op);
                }
            }
            // 2.1.48: "💰 Was ist das wert?" – the player's own click, one price.
            if path == "/poe2/item/price" {
                super::start_price(state);
            }
            // The guide or the tree opened in the browser: it keeps the keyboard.
            let opened = (path == "/poe2/build" && matches!(param("do").as_deref(), Some("tree" | "guide"))) || path == "/poe2/report" || path == "/poe2/own" || path == "/poe2/report/browser" || (path == "/poe2/layout" && param("do").as_deref() == Some("menu"));
            // The tree's frame keeps the keyboard while open (Esc / × close it).
            let own = (path == "/poe2/tree/do" && param("op").as_deref() != Some("close")) || (path == "/poe2/trade/do" && matches!(param("op").as_deref(), Some("size" | "drag")));
            give_focus(state, if opened || own { "/poe2/build/open" } else { path });
            respond(&mut stream, "200 OK", "text/plain", b"ok")
        }
        // 2.1.51: the report window's „Senden“ – sent to loyd.gg outside the lock; its number kept on success.
        "/poe2/report/send" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).map(decode);
            if param("t").as_deref() != Some(token()) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            let info = state.lock().report_info(env!("CARGO_PKG_VERSION"));
            let nr = super::reports::new_nr();
            let made = super::reports::body(&param("text").unwrap_or_default(), &param("kat").unwrap_or_default(), &param("name").unwrap_or_default(), &param("wo").unwrap_or_default(), &info, &nr);
            let out = match made {
                Err(why) => serde_json::json!({ "ok": false, "why": why }),
                Ok(_) if crate::loyd::remote::off(super::reports::OFF) => serde_json::json!({ "ok": false, "why": "weg" }),
                Ok(body) => match super::reports::post(&body).map(|(st, t)| super::reports::sent(st, &t)) {
                    Ok(Ok(theirs)) => {
                        state.lock().report_kept(theirs.unwrap_or(nr));
                        crate::loyd::diag::line("reports: sent from the window");
                        serde_json::json!({ "ok": true })
                    }
                    Ok(Err(why)) => serde_json::json!({ "ok": false, "why": why }),
                    Err(_) => serde_json::json!({ "ok": false, "why": "weg" }),
                },
            };
            respond(&mut stream, "200 OK", "application/json", out.to_string().as_bytes())
        }
        "/start" => {
            let page = START.replace("__LOYD_TOKEN__", token());
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", page.as_bytes())
        }
        "/hub" => {
            let page = HUB.replace("__LOYD_TOKEN__", token());
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", page.as_bytes())
        }
        // Umbau 2, Teil C: a Spickzettel picture (only names this app gave, only with the page's token).
        "/poe2/cheat/img" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).map(decode);
            if param("t").as_deref() != Some(token()) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            let dir = state.lock().dir_path().to_path_buf();
            match super::tools::read(&dir, &param("f").unwrap_or_default()) {
                Some((bytes, mime)) => respond(&mut stream, "200 OK", mime, &bytes),
                None => respond(&mut stream, "404 Not Found", "text/plain", b"none"),
            }
        }
        "/control" => {
            let page = CONTROL.replace("__LOYD_TOKEN__", token());
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", page.as_bytes())
        }
        "/stage" => {
            let page = STAGE.replace("__LOYD_TOKEN__", token());
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", page.as_bytes())
        }
        // Umbau: an overlay's own key – set (checked: a real key, not taken by another action) or cleared.
        "/poe2/partkey" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).map(decode);
            if param("t").as_deref() != Some(token()) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            let dir = state.lock().dir_path().to_path_buf();
            let out = part_key(&dir, &param("v").unwrap_or_default(), param("k").unwrap_or_default().trim());
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", out.to_string().as_bytes())
        }
        // Umbau: "Was ist neu" on the hub – this version's notes (release-notes.json), in the app's language.
        "/hub/news" => {
            let lang = super::language(state.lock().dir_path());
            let all: serde_json::Value = serde_json::from_str(RELEASE_NOTES).unwrap_or_default();
            let v = env!("CARGO_PKG_VERSION");
            let text = all[v][lang.as_str()].as_str().or_else(|| all[v]["de"].as_str()).unwrap_or("");
            let json = serde_json::json!({ "version": v, "text": text }).to_string();
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", json.as_bytes())
        }
        // 2.2.0: the licence text the app comes with (GPL-3.0 §4), for "GPL-3.0 lesen".
        "/license" => respond(&mut stream, "200 OK", "text/plain; charset=utf-8", crate::loyd::settings::LICENSE.as_bytes()),
        // 2.2.0: the settings window (loyd/settings.rs). Everything but the page itself only with the page's token.
        "/settings" => {
            let page = crate::loyd::settings::PAGE.replace("__LOYD_TOKEN__", token());
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", page.as_bytes())
        }
        "/settings/state" | "/settings/set" | "/settings/op" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).map(decode);
            if param("t").as_deref() != Some(token()) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            match path {
                "/settings/set" => {
                    let (k, v) = (param("k").unwrap_or_default(), param("v").unwrap_or_default());
                    if k == "dpsMeter.language" {
                        super::set_language(&v);
                    } else if crate::loyd::settings::may_set(&k) && v.len() <= 400 {
                        super::set_setting(&k, &v);
                        // 2.3.1: one switch, not two – on in the settings is on in the panel.
                        if k == super::items::KEY && v == "true" {
                            state.lock().item_check_enable();
                        }
                    }
                    respond(&mut stream, "200 OK", "text/plain", b"ok")
                }
                "/settings/op" => {
                    crate::loyd::settings::op(param("do").as_deref().unwrap_or(""));
                    respond(&mut stream, "200 OK", "text/plain", b"ok")
                }
                _ => {
                    let all = crate::loyd::settings::all_settings();
                    let lang = all.get("dpsMeter.language").filter(|l| ["de", "en", "fr"].contains(&l.as_str())).cloned().unwrap_or_else(|| "de".into());
                    let log = super::log_in_use(&state.lock());
                    let v = crate::loyd::settings::state(&all, &lang, env!("CARGO_PKG_VERSION"), log);
                    respond(&mut stream, "200 OK", "application/json; charset=utf-8", v.to_string().as_bytes())
                }
            }
        }
        "/start/state" => {
            let lang = super::language(&state.lock().dir_path());
            let mut v = crate::loyd::games::state_json(&lang);
            v["marks"] = serde_json::json!(crate::loyd::guide::with(|g| g.marks()).unwrap_or_default());
            v["updateReady"] = serde_json::json!(crate::loyd::update::ready());
            v["gameRunning"] = serde_json::json!(crate::loyd::games::any_running());
            // Umbau 2: the main window greets the character playing (its name from Client.txt, shown only here on the PC).
            {
                let s = state.lock();
                v["character"] = serde_json::json!(s.run.character.clone().unwrap_or_default());
            }
            // 2.1.27: "🔴 Loyd ist live" and the launch countdown.
            let dir = state.lock().dir_path().to_path_buf();
            v["live"] = crate::loyd::live::status(&dir, crate::clock::now_ms());
            v["launch"] = crate::loyd::live::countdown(crate::clock::now_ms()).unwrap_or_default();
            v["remote"] = crate::loyd::remote::json(&lang, env!("CARGO_PKG_VERSION"), crate::clock::now_ms());
            // 2.1.40: "Loyd live ab 16 Uhr" until the stream, "Ist mein Build tot?", the new league once.
            v["stream"] = crate::loyd::live::stream_line(crate::clock::now_ms()).unwrap_or_default();
            // 2.1.43: the test version's show of the beginner notes (starthilfe.rs), visible without the game.
            v["demo"] = serde_json::json!(super::starthilfe::demo_lines());
            // Umbau, Teil C: the Vorführ-Modus (on, the mark).
            v["showcase"] = super::demo::json();
            v["leagueNote"] = serde_json::json!(super::filter::one_oh_at(crate::clock::now_ms()) && super::setting(&dir, super::LEAGUE_NOTE_KEY).as_deref() != Some("true"));
            let json = v.to_string();
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", json.as_bytes())
        }
        // 2.1.40: "Ist mein Build tot?" on loyd.gg in the browser; the league note closed for good.
        "/start/check" | "/start/leagueseen" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            if !query.split('&').any(|kv| kv == format!("t={}", token())) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            if path == "/start/check" {
                super::open_in_browser(crate::loyd::live::CHECK_URL);
            } else {
                super::set_setting(super::LEAGUE_NOTE_KEY, "true");
            }
            respond(&mut stream, "200 OK", "text/plain", b"ok")
        }
        // "Zuschauen ↗": Loyd's channel in the browser (the card and the start page).
        "/start/live" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            if !query.split('&').any(|kv| kv == format!("t={}", token())) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            // 2.1.50: "🔴 Asleyia ist live – Zuschauen ↗" opens her channel.
            let asleyia = query.split('&').any(|kv| kv == "who=asleyia");
            super::open_in_browser(if asleyia { crate::loyd::live::TWITCH_ASLEYIA } else { crate::loyd::live::TWITCH });
            respond(&mut stream, "200 OK", "text/plain", b"ok")
        }
        "/start/updatecheck" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            if !query.split('&').any(|kv| kv == format!("t={}", token())) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            if crate::loyd::store::is_store() {
                crate::loyd::store::open_store_page();
            } else {
                super::set_setting(crate::loyd::update::CHECK_NOW_KEY, &crate::clock::now_ms().to_string());
            }
            respond(&mut stream, "200 OK", "text/plain", b"ok")
        }
        "/start/size" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            if !query.split('&').any(|kv| kv == format!("t={}", token())) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            let h = query.split('&').find_map(|kv| kv.strip_prefix("h=")).and_then(|h| h.parse::<u32>().ok()).unwrap_or(340);
            // Umbau: the hub asks its width too.
            match query.split('&').find_map(|kv| kv.strip_prefix("w=")).and_then(|w| w.parse::<u32>().ok()) {
                Some(w) => crate::loyd::games::start_page_op(&format!("size:{h}:{w}")),
                None => crate::loyd::games::start_page_op(&format!("size:{h}")),
            }
            respond(&mut stream, "200 OK", "text/plain", b"ok")
        }
        "/start/drag" | "/start/close" | "/start/settings" => {
            // The start page's own header. With the page's token.
            let query = target.split_once('?').map_or("", |(_, q)| q);
            if !query.split('&').any(|kv| kv == format!("t={}", token())) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            crate::loyd::games::start_page_op(&path["/start/".len()..]);
            respond(&mut stream, "200 OK", "text/plain", b"ok")
        }
        "/start/features" => {
            // "Was kann die App?": its own window. With the page's token.
            let query = target.split_once('?').map_or("", |(_, q)| q);
            if !query.split('&').any(|kv| kv == format!("t={}", token())) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            crate::loyd::guide::open_features(crate::loyd::games::last_game());
            respond(&mut stream, "200 OK", "text/plain", b"ok")
        }
        "/start/open" => {
            // A tile: that game's view by hand. With the page's token.
            let query = target.split_once('?').map_or("", |(_, q)| q);
            let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).map(decode);
            if param("t").as_deref() != Some(token()) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            if let Some(g) = param("g") {
                crate::loyd::games::open(&g);
            }
            respond(&mut stream, "200 OK", "text/plain", b"ok")
        }
        // 2.1.47: a small link to a loyd.gg page (Aszendenz, Sekhemas, Übersetzer) – only a "/poe2/…" path.
        "/poe2/link" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).map(decode);
            if param("t").as_deref() != Some(token()) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            let lang = super::language(&state.lock().dir_path().to_path_buf());
            if let Some(u) = param("to").and_then(|p| super::lexikon::url_of(&p, &lang)) {
                super::open_in_browser(&u);
            }
            respond(&mut stream, "200 OK", "text/plain", b"ok")
        }
        // 2.1.47: "Mehr auf loyd.gg" in the item check – only the page of the item shown (lexikon.rs).
        "/poe2/item/page" => {
            let query = target.split_once('?').map_or("", |(_, q)| q);
            if !query.split('&').any(|kv| kv == format!("t={}", token())) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            let url = state.lock().item.as_ref().and_then(|c| c["page"].as_str().map(str::to_string));
            if let Some(u) = url.filter(|u| u.starts_with("https://loyd.gg/")) {
                super::open_in_browser(&u);
            }
            respond(&mut stream, "200 OK", "text/plain", b"ok")
        }
        "/poe2/guide" => {
            // "Ganzer Guide": the boss page on loyd.gg in the browser. Only
            // with the page's token, only a page the file names (bosses.rs).
            let query = target.split_once('?').map_or("", |(_, q)| q);
            let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).map(decode);
            if param("t").as_deref() != Some(token()) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"no");
            }
            let url = param("id").and_then(|id| state.lock().bosses.get(&id).and_then(|b| b.url.clone()));
            match url {
                Some(u) => {
                    super::open_in_browser(&u);
                    give_focus(state, "/poe2/guide");
                    respond(&mut stream, "200 OK", "text/plain", b"ok")
                }
                None => respond(&mut stream, "404 Not Found", "text/plain", b"no guide"),
            }
        }
        "/poe2/glossary" => {
            // The search box: terms matching ?q=.
            let query = target.split_once('?').map_or("", |(_, q)| q);
            let q = query.split('&').find_map(|kv| kv.strip_prefix("q=")).map(decode).unwrap_or_default();
            let s = state.lock();
            let lang = super::language(s.dir_path());
            let json = s.glossary.search_json(&q, 8, &lang).to_string();
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", json.as_bytes())
        }
        "/poe2/logo.png" => respond(&mut stream, "200 OK", "image/png", LOGO),
        "/poe2/font.woff2" => respond(&mut stream, "200 OK", "font/woff2", FONT),
        _ => respond(&mut stream, "404 Not Found", "text/plain", b"not found"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    /// 2.1.50 (NACHTEST 1): + in "Suche anpassen" did nothing – the window sent "op=min+" and a "+" in a
    /// query is a space. Now the ops the window sends go through the server's own decoding, − and +.
    #[test]
    fn search_plus_and_minus_reach_the_filter() {
        let line = || super::super::price::Filter { id: "x".into(), text: String::new(), value: 20.0, min: Some(20.0), max: None, cap: 22.0, on: true, weight: 1 };
        for (op, want) in [("down", 19.0), ("up", 21.0)] {
            assert!(ITEM.contains(&format!("go(\"{op}\")")), "{op}: the button");
            let query = format!("i=0&op={op}");
            let param = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(&format!("{k}="))).map(decode);
            let mut f = line();
            f.change(param("op").as_deref().unwrap_or(""));
            assert_eq!(f.min, Some(want), "{op}");
            f.change(param("op").as_deref().unwrap_or(""));
            assert_eq!(f.min, Some(want + (want - 20.0)), "{op} twice");
        }
        assert!(ITEM.contains("op=${encodeURIComponent(op)}"), "the op is escaped");
        assert!(!ITEM.contains("go(\"min+\")"), "no + in a query");
        // An old window still sending "min+" (decoded: "min ") – understood.
        let mut f = line();
        f.change(&decode("min+"));
        assert_eq!(f.min, Some(21.0));
        // + stops at the upper limit once it is on; off at first.
        let mut f = line();
        assert_eq!(f.max, None);
        f.change("max");
        assert_eq!(f.max, Some(22.0));
        for _ in 0..5 { f.change("up"); }
        assert_eq!(f.min, Some(22.0));
    }

    fn get(port: u16, path: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }

    #[test]
    fn serves_the_page_and_the_state_on_localhost() {
        let state = Arc::new(Mutex::new(super::super::Poe2::for_test()));
        state.lock().run.deaths = 3;
        let port = start(state).expect("a free port");
        let page = get(port, "/poe2");
        assert!(page.starts_with("HTTP/1.1 200") && page.contains("loyd<b>.gg</b>"));
        let st = get(port, "/poe2/state");
        assert!(st.contains("\"deaths\":3"), "{st}");
        assert!(get(port, "/elsewhere").starts_with("HTTP/1.1 404"));
        // 2.1.36: the shared look, our icons; the language and the share folder
        // are routes of their own (with the page's token, else 403 – never 404).
        assert!(get(port, "/poe2/ui.css").contains("data-game=\"poe2\""));
        assert!(get(port, "/poe2/icons.js").contains("LoydIco"));
        for p in ["/poe2/lang?v=en", "/poe2/shareFolder", "/panel/setup?do=skip"] {
            assert!(get(port, p).starts_with("HTTP/1.1 403"), "{p}");
        }
    }

    /// TEST-10: × on the item window locked the whole app (the window code
    /// waited for the state the server still held). Window moves now run
    /// with the state free: item shown → × → item again → card moved.
    #[test]
    fn window_moves_never_wait_for_the_state() {
        let state = Arc::new(Mutex::new(super::super::Poe2::for_test()));
        let seen: Arc<Mutex<Vec<(super::super::WindowOp, bool)>>> = Arc::default();
        {
            let (st, seen) = (state.clone(), seen.clone());
            state.lock().window_op = Some(Arc::new(move |op| {
                // As the real window code does: it takes the state.
                let free = st.try_lock_for(Duration::from_millis(500)).is_some();
                seen.lock().push((op, free));
            }));
        }
        let port = start(state.clone()).expect("a free port");
        let t = token();
        let boots = "Item Class: Boots\nRarity: Rare\nDread Trail\nLaced Boots\n--------\nItem Level: 27\n--------\n+28 to maximum Life\n";
        assert!(state.lock().note_clipboard(boots));
        assert!(get(port, &format!("/poe2/item/close?t={t}")).starts_with("HTTP/1.1 200"));
        assert!(state.lock().item.is_none(), "× hides the item");
        assert!(state.lock().note_clipboard(boots), "the next item still comes");
        assert!(get(port, "/poe2/item/state").contains("Dread Trail"));
        assert!(get(port, &format!("/poe2/drag?t={t}")).starts_with("HTTP/1.1 200"), "the card still moves");
        assert!(get(port, &format!("/poe2/size?h=640&t={t}")).starts_with("HTTP/1.1 200"));
        let seen = seen.lock();
        assert!(seen.iter().any(|(op, _)| *op == super::super::WindowOp::ItemClose));
        assert!(seen.iter().any(|(op, _)| *op == super::super::WindowOp::Drag));
        assert!(seen.iter().any(|(op, _)| *op == super::super::WindowOp::CardHeight(640.0)));
        assert!(seen.iter().all(|(_, free)| *free), "every window move with the state free: {seen:?}");
    }
}

/// The keyboard after a click: the search box, else the game (`focus_after`).
fn give_focus(state: &Mutex<super::Poe2>, path: &str) {
    let (f, to) = {
        let s = state.lock();
        (s.window_op.clone(), super::focus_after(path, s.glossary_open))
    };
    if let (Some(op), Some(to)) = (f, to) {
        op(to);
    }
}

/// A query value, %-decoded (UTF-8); "+" is a space.
pub(super) fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(x) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(x);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A random token for this run, put into the page.
/// 2.1.37: the last state answer and when it was built (shared by all windows).
static STATE_CACHE: Mutex<Option<(std::time::Instant, String)>> = Mutex::new(None);
const STATE_CACHE_MS: u64 = 400;

/// The next `/poe2/state` is built anew (a click changed something).
pub fn fresh_state() {
    *STATE_CACHE.lock() = None;
}

fn token() -> &'static str {
    static TOKEN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TOKEN.get_or_init(|| {
        let mut b = [0u8; 16];
        let _ = getrandom::fill(&mut b);
        b.iter().map(|x| format!("{x:02x}")).collect()
    })
}

fn respond(stream: &mut TcpStream, status: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    stream.flush()
}
