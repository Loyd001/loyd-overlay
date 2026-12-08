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

/// Opens the tour window when the tour is due and the overlay shows; closes it
/// when the overlay goes (game closed, F7, folded in). Called by the window loop.
pub fn sync(app: &tauri::AppHandle, state: &Mutex<Poe2>, overlay: bool) {
    use tauri::Manager;
    let due = overlay && state.lock().port.is_some() && crate::loyd::guide::with(|g| g.tour_due()).flatten().is_some();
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
    let list: Vec<Value> = steps(windows, &shown)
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
    json!({ "lang": lang, "step": step, "steps": list })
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

    /// Every step has its words in German, English and French on the page.
    #[test]
    fn every_step_in_three_languages() {
        let page = include_str!("tour.html");
        for id in ["goal", "map", "item", "build", "buildfile", "feat", "knob"] {
            assert_eq!(page.matches(&format!("{id}: [")).count(), 3, "{id}: DE, EN, FR");
        }
        assert!(!page.to_lowercase().contains("bann"));
    }
}
