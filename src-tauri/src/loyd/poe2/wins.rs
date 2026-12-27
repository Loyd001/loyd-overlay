//! 2.1.26: two more windows of the PoE2 module.
//!
//! - The passive tree ("🌳 Passivbaum", F6): a window over the game with
//!   loyd.gg's tree page (`?app=1`, the build, the level, and the node to
//!   show). Our own frame around it (tree.html: move, size, see-through,
//!   close); the page itself runs inside with no rights of the app. Links to
//!   other places open in the player's browser, never in this window. The
//!   app clicks nothing in the game: it only shows where.
//! - Kaufanfragen (trade.rs): a small list at the top right, also while
//!   PoE2 is not in front; its buttons copy texts, the player pastes them.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use parking_lot::Mutex;

use super::{Poe2, read_json};

pub const TREE_LABEL: &str = "loyd-poe2-tree";
pub const TRADE_LABEL: &str = "loyd-poe2-trade";
/// The tree window's place and size ([x, y, w, h], physical px).
const TREE_PLACE: &str = "poe2-tree-window.json";
/// How see-through the tree window is (40–100 %, 100 = solid).
pub const TREE_OPACITY_KEY: &str = "loyd.poe2.treeOpacity";
pub const TRADE_WIDTH: f64 = 360.0;
/// Where the buyers' list was moved to ([x, y], physical px).
const TRADE_PLACE: &str = "poe2-trade-window.json";

/// Only loyd.gg's own pages are shown in the tree window.
pub fn tree_url_ok(url: &str) -> bool {
    url.starts_with("https://loyd.gg/")
}

/// F6: the tree at the level now, or closed when it shows.
pub fn tree_toggle(app: &tauri::AppHandle, state: &Mutex<Poe2>) {
    use tauri::Manager;
    if app.get_webview_window(TREE_LABEL).is_some_and(|w| w.is_visible().unwrap_or(false)) {
        tree_close(app);
        return;
    }
    let url = state.lock().tree_url_at(None);
    match url {
        Some(u) => tree_open(app, state, Some(&u)),
        // 2.4.0: an own build whose way the page cannot take: said in the window.
        None if state.lock().own_picked() => tree_open(app, state, None),
        None => {
            // No build chosen: the card says what to do (its build block). 2.1.53: and opens the list with a note.
            let mut s = state.lock();
            s.need_build();
            if let Some(op) = s.window_op.as_ref() {
                op(super::WindowOp::Focus);
            }
        }
    }
}

/// 2.4.0: the window could not be made – a small box says so, with „Nochmal versuchen“ (retry.rs).
fn tree_failed(app: &tauri::AppHandle, url: Option<&str>) {
    let (app, url) = (app.clone(), url.map(str::to_string));
    std::thread::spawn(move || {
        let Some(state) = super::STATE.get() else { return };
        let lang = super::language(state.lock().dir_path());
        if crate::loyd::retry::ask(crate::loyd::retry::no_window(&lang), &lang) {
            tree_open(&app, state, url.as_deref());
        }
    });
}

/// 2.4.0 (a player: „Passivbaum lädt nicht, dauerhaft Fehler“): why the page may not come – asked by our frame while
/// nothing is to be seen. "netz": loyd.gg not reached; "seite": it does not answer in time, or with an error; "": it
/// answers. Never the part behind the `#` (the player's own way).
pub fn tree_check(url: Option<&str>) -> &'static str {
    let Some(url) = url.filter(|u| tree_url_ok(u)) else { return "" };
    let page = url.split('#').next().unwrap_or(url);
    check_of(super::data::answers(page))
}

fn check_of(got: Result<u16, bool>) -> &'static str {
    match got {
        Ok(200..=399) => "",
        Ok(_) | Err(true) => "seite",
        Err(false) => "netz",
    }
}

/// The tree window with `url` (loyd.gg only). None: the page has no place for this way (the window says so).
pub fn tree_open(app: &tauri::AppHandle, state: &Mutex<Poe2>, url: Option<&str>) {
    use tauri::Manager;
    let url = url.filter(|u| tree_url_ok(u));
    let (port, dir) = {
        let mut s = state.lock();
        s.x.tree_url = url.map(str::to_string);
        s.x.tree_seq += 1;
        (s.port, s.dir_path().to_path_buf())
    };
    let Some(port) = port else { return tree_failed(app, url) };
    crate::loyd::guide::with(|g| g.used("tree"));
    if let Some(w) = app.get_webview_window(TREE_LABEL) {
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let Ok(page) = format!("http://127.0.0.1:{port}/poe2/tree").parse::<tauri::Url>() else { return };
    let own = format!("http://127.0.0.1:{port}/");
    let built = crate::platform::window::share_process(
        tauri::WebviewWindowBuilder::new(app, TREE_LABEL, tauri::WebviewUrl::External(page)),
        crate::platform::ProcessGroup::Plugins,
    )
    // 2.4.0: whether the page shows something – nothing else goes out of it (tree_eye.js).
    .initialization_script_for_all_frames(include_str!("tree_eye.js"))
    .title("loyd.gg – Passivbaum")
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(true)
    .inner_size(900.0, 640.0)
    .min_inner_size(420.0, 300.0)
    .visible(false)
    // Our frame only; anything else (a link to elsewhere) goes to the browser.
    .on_navigation(move |u| {
        let ok = u.as_str().starts_with(&own);
        if !ok && matches!(u.scheme(), "http" | "https") {
            super::open_in_browser(u.as_str());
        }
        ok
    })
    .on_new_window(|u, _| {
        if matches!(u.scheme(), "http" | "https") {
            super::open_in_browser(u.as_str());
        }
        tauri::webview::NewWindowResponse::Deny
    })
    .build();
    let w = match built {
        Ok(w) => w,
        Err(e) => {
            crate::loyd::diag::line(&format!("tree window: not created: {e}"));
            return tree_failed(app, url);
        }
    };
    let screens: Vec<(i32, i32, i32, i32)> = w.available_monitors().unwrap_or_default().iter()
        .map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32)).collect();
    match read_json::<Option<(i32, i32, u32, u32)>>(&dir.join(TREE_PLACE)) {
        Some((x, y, cw, ch)) if super::place_on_screen(Some((x, y)), &screens) == (x, y) => {
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
            let _ = w.set_size(tauri::PhysicalSize::new(cw.max(420), ch.max(300)));
        }
        _ => {
            if let Ok(Some(m)) = w.current_monitor() {
                let (mw, mh) = (m.size().width as f64, m.size().height as f64);
                let (fw, fh) = (mw * 0.5, mh * 0.62);
                let _ = w.set_size(tauri::PhysicalSize::new(fw as u32, fh as u32));
                let _ = w.set_position(tauri::PhysicalPosition::new(m.position().x + ((mw - fw) / 2.0) as i32, m.position().y + (mh * 0.12) as i32));
            }
        }
    }
    let keep = dir.join(TREE_PLACE);
    let w2 = w.clone();
    w.on_window_event(move |e| {
        if matches!(e, tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_)) {
            if let (Ok(p), Ok(s)) = (w2.outer_position(), w2.inner_size()) {
                if s.width >= 200 && s.height >= 150 && w2.is_visible().unwrap_or(false) {
                    let _ = crate::atomic_file::write(&keep, format!("[{},{},{},{}]", p.x, p.y, s.width, s.height).as_bytes());
                }
            }
        }
    });
    let _ = w.show();
    let _ = w.set_focus();
}

pub fn tree_close(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window(TREE_LABEL) {
        let _ = w.hide();
        super::focus_game();
    }
}

/// The tree window's frame: moved or sized with the pointer (while the left
/// button is held).
#[cfg(windows)]
fn resize_follow(w: &tauri::WebviewWindow) {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let held = || unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } as u16 & 0x8000 != 0;
    let cursor = || {
        let mut p = POINT::default();
        unsafe { GetCursorPos(&mut p) }.ok().map(|_| (p.x, p.y))
    };
    let (Some(start), Ok(from)) = (cursor(), w.inner_size()) else { return };
    let mut last = (from.width as i32, from.height as i32);
    while held() {
        if let Some(c) = cursor() {
            let to = ((from.width as i32 + c.0 - start.0).max(420), (from.height as i32 + c.1 - start.1).max(300));
            if to != last {
                let _ = w.set_size(tauri::PhysicalSize::new(to.0 as u32, to.1 as u32));
                last = to;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}

#[cfg(not(windows))]
fn resize_follow(_w: &tauri::WebviewWindow) {}

/// The frame's buttons: "drag", "resize", "close".
pub fn tree_op(app: &tauri::AppHandle, op: &str) {
    use tauri::Manager;
    let Some(w) = app.get_webview_window(TREE_LABEL) else { return };
    match op {
        "drag" => {
            std::thread::spawn(move || super::drag_follow(&w, None));
        }
        "resize" => {
            std::thread::spawn(move || resize_follow(&w));
        }
        "close" => tree_close(app),
        _ => {}
    }
}

// ------------------------------------------------------------ Kaufanfragen

pub fn create_trade_window(app: &tauri::AppHandle, port: u16) {
    let Ok(url) = format!("http://127.0.0.1:{port}/poe2/trade").parse() else { return };
    // created once (at the start, `start`) – 2.1.47: never a second one.
    let built = crate::platform::window::share_process(
        tauri::WebviewWindowBuilder::new(app, TRADE_LABEL, tauri::WebviewUrl::External(url)),
        crate::platform::ProcessGroup::Plugins,
    )
    .title("loyd.gg Overlay — Kaufanfragen")
    .inner_size(TRADE_WIDTH, 160.0)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .focused(false)
    .visible(false)
    .build();
    match built {
        Ok(w) => {
            // Moved before: there (when still on a screen). Else on the right,
            // below PoE2's minimap (TEST-18: it covered the minimap).
            let screens: Vec<(i32, i32, i32, i32)> = w.available_monitors().unwrap_or_default().iter()
                .map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32)).collect();
            let kept = super::app_dir().and_then(|d| read_json::<Option<(i32, i32)>>(&d.join(TRADE_PLACE)));
            match kept {
                Some(p) if super::place_on_screen(Some(p), &screens) == p => {
                    let _ = w.set_position(tauri::PhysicalPosition::new(p.0, p.1));
                }
                _ => {
                    if let Ok(Some(m)) = w.primary_monitor() {
                        let scale = m.scale_factor();
                        let x = m.position().x as f64 + m.size().width as f64 - (TRADE_WIDTH + 24.0) * scale;
                        let y = m.position().y as f64 + m.size().height as f64 * 0.40;
                        let _ = w.set_position(tauri::PhysicalPosition::new(x as i32, y as i32));
                    }
                }
            }
        }
        Err(e) => crate::loyd::diag::line(&format!("trade window: not created: {e}")),
    }
}

/// Shown while there are requests (also while PoE2 is not in front).
pub fn show_trade_window(app: &tauri::AppHandle, show: bool) {
    use tauri::Manager;
    let Some(w) = app.get_webview_window(TRADE_LABEL) else { return };
    let visible = w.is_visible().unwrap_or(false);
    if show && !visible {
        let _ = w.show();
    } else if !show && visible {
        let _ = w.hide();
    }
}

/// Moved with the pointer (its header), the place kept.
pub fn trade_drag(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window(TRADE_LABEL) {
        std::thread::spawn(move || super::drag_follow(&w, Some(TRADE_PLACE)));
    }
}

pub fn trade_height(app: &tauri::AppHandle, h: f64) {
    use tauri::Manager;
    if let Some(w) = app.get_webview_window(TRADE_LABEL) {
        let _ = w.set_size(tauri::LogicalSize::new(TRADE_WIDTH, h.clamp(60.0, super::max_height(&w))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2.4.0 (a player: „Passivbaum lädt nicht, dauerhaft Fehler“): what the app finds out about a page that does not come.
    #[test]
    fn why_the_tree_does_not_come() {
        for (got, want) in [(Ok(200), ""), (Ok(304), ""), (Ok(404), "seite"), (Ok(500), "seite"), (Ok(522), "seite"), (Err(true), "seite"), (Err(false), "netz")] {
            assert_eq!(check_of(got), want, "{got:?}");
        }
        // Never another site, and nothing asked without an address.
        assert_eq!(tree_check(None), "");
        assert_eq!(tree_check(Some("https://example.com/poe2/passivbaum")), "");
    }

    /// Never an empty window: every reason has its sentence and the button, in three languages; a page that failed is
    /// loaded anew (until 2.3.1 the same address stayed as it was – „dauerhaft“).
    #[test]
    fn the_tree_window_never_stays_empty() {
        let page = include_str!("tree.html");
        for k in ["again: \"", "load: \"", "netz: \"", "seite: \"", "leer: \"", "alt: \"", "weg: \"", "none: \""] {
            assert_eq!(page.matches(&format!(" {k}")).count(), 3, "{k}");
        }
        assert!(page.contains("else if (s.url !== shown || seen !== \"ok\") { shown = s.url; show(s.url); }"));
        assert!(page.contains("call(\"/poe2/tree/do?op=again\")") && page.contains("$(\"again\").hidden = !why || why === \"load\";"));
        // A silent page (WebView2's own grey error page) is covered too, not only named in a line above it.
        assert!(page.contains("if (ms >= 9000) say(\"leer\");") && !page.contains("note.line"));
        // Only loyd.gg's own frame may speak, and only these two words count.
        assert!(page.contains("e.source !== $(\"tree\").contentWindow || e.origin !== \"https://loyd.gg\""));
        let eye = include_str!("tree_eye.js");
        assert!(eye.contains("location.origin !== \"https://loyd.gg\"") && !eye.contains("fetch(") && !eye.contains("localStorage"));
        // The own way goes along behind the `#` only: the check asks for the page without it.
        assert!(include_str!("wins.rs").contains("url.split('#').next()"));
    }
}
