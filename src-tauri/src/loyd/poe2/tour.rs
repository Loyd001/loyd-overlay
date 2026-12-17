//! 2.1.39: the big tour (a tester: "zu viel Text, muss intuitiv sein", the
//! "Funktionen" button not seen). One see-through window over the screen the
//! overlay is on, above every other window of ours: a large card in the middle,
//! one sentence per step, an arrow to the real window it is about. The steps
//! follow what shows (Einfach, Profi, Alles in einer Karte); after "Los geht's"
//! or "Überspringen" it never comes by itself again (`guide.rs tour_*`).
//! The window exists only while the tour runs (no WebView kept for later).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

use super::parts;
use super::Poe2;
use parking_lot::Mutex;
use serde_json::{json, Value};

pub const LABEL: &str = "loyd-poe2-tour";

/// The steps the tour can have, in order: its id, the windows it points at
/// (the first that shows wins), where on that window ("bottom": its lowest
/// part, where the ✨ button sits).
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub id: &'static str,
    pub target: Option<String>,
    pub at: &'static str,
}

/// The steps for what shows now. `windows`: part windows (else the one card);
/// `shown`: is a part's window on screen. A step whose window is not there is
/// left out (Einfach has no build window), except the item check (in the game).
pub fn steps(windows: bool, shown: &dyn Fn(&str) -> bool) -> Vec<Step> {
    let card = || Some(super::WINDOW_LABEL.to_string());
    let part = |ps: &[&str]| ps.iter().find(|p| shown(p)).map(|p| parts::label(p));
    let mut out = Vec::new();
    let mut add = |id, target: Option<String>, at, needed: bool| {
        if target.is_some() || !needed {
            out.push(Step { id, target, at });
        }
    };
    if windows {
        add("goal", part(&["quest", "info"]), "center", true);
        add("map", part(&["map"]), "center", true);
        add("item", None, "center", false);
        add("build", part(&["build"]), "center", true);
        // 2.1.39 (Loyd: "niemand findet das"): "Im Spiel anzeigen" – the golden card on top of the build window.
        add("buildfile", part(&["build"]), "top", true);
        add("feat", part(&["info", "bar"]), "bottom", true);
        add("knob", part(&[parts::KNOB]), "center", true);
    } else {
        add("goal", card(), "center", false);
        add("item", None, "center", false);
        add("build", card(), "center", false);
        add("buildfile", card(), "center", false);
        add("feat", card(), "bottom", false);
    }
    // At most six steps: the knob only when there is room.
    if out.len() > 6 {
        out.retain(|s| s.id != "knob");
    }
    out
}

/// 2.1.51: the first start's short tour – three hints, each one sentence: where the build is chosen
/// and the gear set up (both behind ✨ Funktionen: the arrow points at that button) and how the item
/// check goes (in the game, no window).
pub fn short_steps(windows: bool, shown: &dyn Fn(&str) -> bool) -> Vec<Step> {
    // The ✨ button: at the bottom of the mini infos or the bar (Profi), of "Was jetzt?" (Einfach), of the card.
    let feat = if windows { ["info", "bar", "quest"].iter().find(|p| shown(p)).map(|p| parts::label(p)) } else { Some(super::WINDOW_LABEL.to_string()) };
    // 2.1.51c (TEST-51c: the arrow showed the card, not „Dein Build“): the build hint points at the build
    // window's top (its „Build wählen“ / „Wechseln“); the window hidden – at the card.
    let build = if windows && shown("build") { Some(parts::label("build")) } else { None };
    let (pick, pick_at) = match build {
        Some(b) => (Some(b), "top"),
        None => (feat.clone(), "bottom"),
    };
    vec![
        Step { id: "pick", target: pick, at: pick_at },
        Step { id: "gear", target: feat, at: "bottom" },
        Step { id: "item", target: None, at: "center" },
    ]
}

/// 2.1.51: the short tour never over a fight or a boss – only while the game is not running (the first
/// start) or in a town or hideout. Left for a fight: it goes and comes back at the same hint in town.
pub fn calm(game_running: bool, area: Option<&str>) -> bool {
    !game_running || area.is_none_or(super::is_town_id)
}

/// Opens the tour window when the tour is due and the overlay shows; closes it
/// when the overlay goes (game closed, F7, folded in). Called by the window loop.
pub fn sync(app: &tauri::AppHandle, state: &Mutex<Poe2>, overlay: bool) {
    use tauri::Manager;
    let due = overlay && state.lock().port.is_some() && crate::loyd::guide::with(|g| g.tour_due()).flatten().is_some();
    // 2.1.51: the short tour (first start) waits for a calm moment; the big one was asked for.
    let short = crate::loyd::guide::with(|g| g.tour_short()).unwrap_or(false);
    let due = due && (!short || calm(super::game_running(), state.lock().run.area_id.as_deref()));
    let w = app.get_webview_window(LABEL);
    match (due, w) {
        (true, None) => open(app, state),
        (false, Some(w)) => {
            let _ = w.destroy();
        }
        _ => {}
    }
}

/// The screen the overlay is on (its card or a part window), else the main one.
fn monitor(app: &tauri::AppHandle) -> Option<tauri::Monitor> {
    use tauri::Manager;
    let mut labels = vec![super::WINDOW_LABEL.to_string()];
    labels.extend(["quest", "info", parts::KNOB].iter().map(|p| parts::label(p)));
    labels
        .iter()
        .filter_map(|l| app.get_webview_window(l))
        .find(|w| w.is_visible().unwrap_or(false))
        .and_then(|w| w.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())
}

fn open(app: &tauri::AppHandle, state: &Mutex<Poe2>) {
    let Some(port) = state.lock().port else { return };
    let Ok(url) = format!("http://127.0.0.1:{port}/poe2/tour").parse() else { return };
    let Some(m) = monitor(app) else { return };
    let built = crate::platform::window::share_process(
        tauri::WebviewWindowBuilder::new(app, LABEL, tauri::WebviewUrl::External(url)),
        crate::platform::ProcessGroup::Plugins,
    )
    .title("loyd.gg Overlay — Tour")
    .inner_size(800.0, 600.0)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .focused(true)
    .visible(false)
    .build();
    match built {
        Ok(w) => {
            let area = m.work_area();
            let _ = w.set_position(tauri::PhysicalPosition::new(area.position.x, area.position.y));
            let _ = w.set_size(tauri::PhysicalSize::new(area.size.width, area.size.height));
            let _ = w.show();
            let _ = w.set_always_on_top(true);
            let _ = w.set_focus();
            crate::loyd::diag::line("tour window opened");
        }
        Err(e) => crate::loyd::diag::line(&format!("tour window: not created: {e}")),
    }
}

/// The tour page's state: the language, the step now, the steps with the
/// place of their window inside the tour window (CSS px). Keeps the tour
/// window above the others (a part window shown again goes on top otherwise).
pub fn state_json(app: &tauri::AppHandle, state: &Mutex<Poe2>, lang: &str) -> Value {
    use tauri::Manager;
    let windows = state.lock().x.layout.windows();
    let tour = app.get_webview_window(LABEL);
    let (origin, scale) = tour
        .as_ref()
        .map(|w| (w.outer_position().map(|p| (p.x, p.y)).unwrap_or((0, 0)), w.scale_factor().unwrap_or(1.0)))
        .unwrap_or(((0, 0), 1.0));
    if let Some(w) = &tour {
        let _ = w.set_always_on_top(true);
    }
    let shown = |p: &str| app.get_webview_window(&parts::label(p)).is_some_and(|w| w.is_visible().unwrap_or(false));
    let short = crate::loyd::guide::with(|g| g.tour_short()).unwrap_or(false);
    let list: Vec<Value> = if short { short_steps(windows, &shown) } else { steps(windows, &shown) }
        .into_iter()
        .map(|st| {
            let rect = st.target.as_ref().and_then(|l| app.get_webview_window(l)).filter(|w| w.is_visible().unwrap_or(false)).and_then(|w| {
                let (p, s) = (w.outer_position().ok()?, w.outer_size().ok()?);
                Some(json!({ "x": (p.x - origin.0) as f64 / scale, "y": (p.y - origin.1) as f64 / scale, "w": s.width as f64 / scale, "h": s.height as f64 / scale }))
            });
            json!({ "id": st.id, "at": st.at, "rect": rect })
        })
        .collect();
    let step = crate::loyd::guide::with(|g| g.tour_due()).flatten();
    json!({ "lang": lang, "step": step, "steps": list, "short": short })
}

/// "Weiter", "Überspringen", "Los geht's" (`skip` also ends it after the last).
pub fn act(app: &tauri::AppHandle, op: &str) {
    use tauri::Manager;
    match op {
        "next" => crate::loyd::guide::with(|g| g.tour_next()).unwrap_or(()),
        _ => crate::loyd::guide::with(|g| g.tour_skip()).unwrap_or(()),
    }
    if op != "next" {
        if let Some(w) = app.get_webview_window(LABEL) {
            let _ = w.destroy();
        }
        if super::game_running() {
            super::focus_game();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[Step]) -> Vec<&'static str> {
        v.iter().map(|s| s.id).collect()
    }

    /// Einfach (place, quest, boss), Profi (all), one card: the tour points at
    /// what is there, never at a window that is off, and has at most six steps.
    #[test]
    fn the_steps_follow_the_windows_that_show() {
        let simple = |p: &str| ["info", "quest", "boss", parts::KNOB].contains(&p);
        let pro = |p: &str| p != "gear";
        let s = steps(true, &simple);
        assert_eq!(ids(&s), ["goal", "item", "feat", "knob"]);
        assert_eq!(s[0].target.as_deref(), Some("loyd-poe2-p-quest"));
        assert_eq!(s[2].at, "bottom", "the ✨ button sits at the bottom of the mini infos");
        let p = steps(true, &pro);
        assert_eq!(ids(&p), ["goal", "map", "item", "build", "buildfile", "feat"]);
        assert_eq!(p[4].at, "top", "the golden card sits on top of the build window");
        assert!(p.len() <= 6);
        let c = steps(false, &|_| false);
        assert_eq!(ids(&c), ["goal", "item", "build", "buildfile", "feat"]);
        assert!(c.iter().all(|s| s.id == "item" || s.target.as_deref() == Some(super::super::WINDOW_LABEL)), "all in one card: the card");
        // The quest window off: the mini infos instead.
        let no_quest = |p: &str| p == "info";
        assert_eq!(steps(true, &no_quest)[0].target.as_deref(), Some("loyd-poe2-p-info"));
    }

    /// 2.1.39 (WebView2 memory): the tour's window is destroyed – never only hidden – when it
    /// ends ("Los geht's" on the last step, "Überspringen", Esc → `act`) and when the overlay
    /// goes (`sync`); Tauri's `destroy` closes it without events (nothing can keep it).
    #[test]
    fn the_window_is_freed_not_hidden() {
        let src = include_str!("tour.rs");
        let code = &src[..src.find("#[cfg(test)]").unwrap()];
        assert!(!code.contains(".hide()") && !code.contains(".close()"), "destroy only");
        assert_eq!(code.matches("w.destroy()").count(), 2, "act and sync");
        let act = &code[code.find("pub fn act(").unwrap()..];
        assert!(act.find("w.destroy()").is_some() && act.contains("if op != \"next\""), "every end but Weiter frees it");
        let page = include_str!("tour.html");
        assert!(page.contains("call(\"skip\")") && page.contains("\"Escape\""), "Esc and Überspringen end it");
    }

    /// 2.1.51: the first start's short tour – build, gear, item check; the arrow at ✨ Funktionen (its
    /// window as it shows: Einfach's "Was jetzt?", Profi's mini infos, the one card); never in a fight.
    /// TEST-51b: the three hints named a way that no longer exists („Funktionen → Mehr → Meine Ausrüstung“):
    /// they name the place on the card itself.
    #[test]
    fn the_three_hints_name_the_place_on_the_card() {
        let page = include_str!("tour.html");
        for old in ["Funktionen → Mehr", "Funktionen → Passivbaum", "Features → More", "Fonctions → Plus", "Features → Passive", "Fonctions → Arbre"] {
            assert!(!page.contains(old), "{old}");
        }
        assert!(page.contains("Klick auf der Karte auf die Zeile 🎒 Ausrüstung – in 1 Minute eingerichtet."));
        // 2.2.0b (Loyd, TEST-2.2.0: the box has no „Build wählen“ at the first start, only the list): what is there.
        assert!(page.contains("Such dir im Kasten „Wähle deinen Build“ einen Build aus der Liste aus – deine Klasse fehlt? „Alle Klassen anzeigen“. Später wechselst du dort mit „Wechseln“."));
    }

    #[test]
    fn the_short_tour_after_the_first_start() {
        let lean = |p: &str| ["quest", parts::KNOB].contains(&p);
        let s = short_steps(true, &lean);
        assert_eq!(ids(&s), ["pick", "gear", "item"]);
        assert_eq!(s[0].target.as_deref(), Some("loyd-poe2-p-quest"), "no build window: the card");
        assert!(s[0].at == "bottom" && s[1].at == "bottom" && s[2].target.is_none());
        let pro = |p: &str| p != "gear";
        assert_eq!(short_steps(true, &pro)[1].target.as_deref(), Some("loyd-poe2-p-info"));
        // TEST-51c: „Dein Build“ shown – the build hint points at its top (the button), not at the card.
        let b = &short_steps(true, &pro)[0];
        assert_eq!((b.target.as_deref(), b.at), (Some("loyd-poe2-p-build"), "top"));
        assert_eq!(short_steps(false, &|_| false)[0].target.as_deref(), Some(super::super::WINDOW_LABEL));
        // Calm: the game not running yet, no area, a town, a hideout; never a fight or a boss area.
        assert!(calm(false, Some("G1_2")) && calm(true, None) && calm(true, Some("G1_town")) && calm(true, Some("HideoutFelled")));
        assert!(!calm(true, Some("G1_2")) && !calm(true, Some("G1_3")) && !calm(true, Some("G2_6")));
        let src = include_str!("tour.rs");
        assert!(src.contains("let due = due && (!short || calm(super::game_running(), state.lock().run.area_id.as_deref()));"));
        // The guide: after the questions the short one; „Einführung erneut zeigen“ the big one.
        let mut g = crate::loyd::guide::Guide::new(None, "2.1.51");
        g.set_setup(false);
        g.set_tour_short();
        assert!(g.tour_short() && g.tour_due() == Some(0));
        // 2.1.51b (TEST-51: the big tour came): „Los geht's“ then starts the card's boxes – the tour stays short.
        g.start_coach_first();
        assert!(g.tour_short() && g.tour_due() == Some(0) && g.coach_due(), "after the choice: still the three hints");
        let games = include_str!("../games.rs");
        let intro = games[games.find("pub fn start_intro").unwrap()..].split("\n}").next().unwrap();
        assert!(intro.contains("g.start_coach_first();") && !intro.contains("g.start_coach();"));
        g.tour_skip();
        g.set_tour_short();
        assert!(!g.tour_short() || g.tour_due().is_none(), "seen: nothing again");
        // 2.1.51b „Erster Start nochmal“ (TikTok): the questions, then after the choice the three hints again.
        g.first_start_again();
        assert!(g.setup_due() && g.tour_due().is_none(), "the questions first");
        g.set_setup(false);
        g.set_tour_short();
        assert!(g.tour_short() && g.tour_due() == Some(0), "then the three hints");
        g.tour_skip();
        g.start_coach();
        assert!(!g.tour_short() && g.tour_due().is_some(), "asked for again: the big tour");
        let server = include_str!("server.rs");
        assert_eq!(server.matches("x.set_tour_short();").count(), 2, "done and skip");
    }

    /// Every step has its words in German, English and French on the page.
    #[test]
    fn every_step_in_three_languages() {
        let page = include_str!("tour.html");
        for id in ["goal", "map", "item", "build", "buildfile", "feat", "knob", "pick", "gear"] {
            assert_eq!(page.matches(&format!("{id}: [")).count(), 3, "{id}: DE, EN, FR");
        }
        assert!(!page.to_lowercase().contains("bann"));
    }
}
