//! Mouse side buttons (Mouse4, Mouse5) as keys, for both games: a low-level
//! mouse hook on a thread of its own that only watches, so the button still
//! reaches the game. Each owner (2.2.0: "poe2") sets its buttons; setting
//! none frees them (the games' keys are held only while the game runs).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::sync::Arc;

use parking_lot::Mutex;

/// What a button does: run on a thread of its own, out of the hook.
pub type Handler = Arc<Mutex<Box<dyn Fn() + Send>>>;

/// Each owner's buttons (1 = Mouse4, 2 = Mouse5).
static WATCHED: Mutex<Vec<(&'static str, u16, Handler)>> = Mutex::new(Vec::new());

/// "Mouse4" / "Mouse5" (also XButton1/2): the button, else None.
pub fn parse_label(label: &str) -> Option<u16> {
    match label.trim().to_ascii_lowercase().as_str() {
        "mouse4" | "xbutton1" => Some(1),
        "mouse5" | "xbutton2" => Some(2),
        _ => None,
    }
}

/// The Windows key code a button stands for in a keybind (VK_XBUTTON1/2),
/// and back.
pub fn vk_of(button: u16) -> u32 {
    4 + button as u32
}
pub fn button_of(mods: u32, vk: u32) -> Option<u16> {
    (mods == 0 && (vk == 5 || vk == 6)).then(|| (vk - 4) as u16)
}

/// Replace `owner`'s buttons with these; none frees them.
pub fn set(owner: &'static str, buttons: Vec<(u16, Box<dyn Fn() + Send>)>) {
    let any = !buttons.is_empty();
    register(owner, buttons);
    if any {
        start_hook();
    }
}

/// Spieltest j (panes.rs): left clicks (screen px), watched only – they still reach the game.
pub type Click = Box<dyn Fn(i32, i32) + Send>;
static CLICK: Mutex<Option<Arc<Mutex<Click>>>> = Mutex::new(None);
/// Whether clicks are wanted now (cheap, asked in the hook: most clicks move the character and are not wanted).
static CLICK_WANTED: Mutex<Option<fn() -> bool>> = Mutex::new(None);

/// One watcher of left clicks (the game's windows closed at their ×), only while `wanted`; starts the hook.
pub fn on_click(wanted: fn() -> bool, f: Click) {
    *CLICK.lock() = Some(Arc::new(Mutex::new(f)));
    *CLICK_WANTED.lock() = Some(wanted);
    start_hook();
}

fn register(owner: &'static str, buttons: Vec<(u16, Box<dyn Fn() + Send>)>) {
    let mut w = WATCHED.lock();
    w.retain(|(o, _, _)| *o != owner);
    w.extend(buttons.into_iter().map(|(b, f)| (owner, b, Arc::new(Mutex::new(f)))));
}

fn handlers(button: u16) -> Vec<Handler> {
    WATCHED.lock().iter().filter(|(_, b, _)| *b == button).map(|(_, _, h)| h.clone()).collect()
}

#[cfg(windows)]
fn start_hook() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        std::thread::Builder::new().name("loyd-mouse".into()).spawn(run).ok();
    });
}

#[cfg(not(windows))]
fn start_hook() {}

#[cfg(windows)]
fn run() {
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe extern "system" fn proc_(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 && wparam.0 as u32 == WM_LBUTTONDOWN {
            let wanted = CLICK_WANTED.lock().is_some_and(|w| w());
            if let Some(c) = CLICK.lock().clone().filter(|_| wanted) {
                let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
                let (x, y) = (info.pt.x, info.pt.y);
                // Out of the hook at once.
                std::thread::spawn(move || (c.lock())(x, y));
            }
        }
        if code >= 0 && wparam.0 as u32 == WM_XBUTTONDOWN {
            let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
            let button = (info.mouseData >> 16) as u16;
            let hs = handlers(button);
            if !hs.is_empty() {
                // Out of the hook at once: Windows drops slow hooks.
                std::thread::spawn(move || {
                    for h in hs {
                        (h.lock())();
                    }
                });
            }
        }
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }
    unsafe {
        if SetWindowsHookExW(WH_MOUSE_LL, Some(proc_), None, 0).is_err() {
            tracing::warn!("loyd: mouse hook not set");
            return;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_and_key_codes() {
        assert_eq!(parse_label("Mouse4"), Some(1));
        assert_eq!(parse_label("mouse5"), Some(2));
        assert_eq!(parse_label("F9"), None);
        assert_eq!(button_of(0, vk_of(1)), Some(1));
        assert_eq!(button_of(0, vk_of(2)), Some(2));
        assert_eq!(button_of(2, 5), None, "Ctrl+… is no mouse button");
        assert_eq!(button_of(0, 0x78), None);
    }

    /// Both games share the hook; each frees only its own buttons.
    #[test]
    fn each_game_keeps_its_own_buttons() {
        register("test-other", vec![(1, Box::new(|| {}))]);
        register("test-poe2", vec![(1, Box::new(|| {})), (2, Box::new(|| {}))]);
        assert_eq!(handlers(1).len(), 2);
        register("test-other", Vec::new());
        assert_eq!(handlers(1).len(), 1, "the other owner gone: its Mouse4 freed, PoE2's stays");
        assert_eq!(handlers(2).len(), 1);
        register("test-poe2", Vec::new());
        assert!(handlers(1).is_empty() && handlers(2).is_empty());
    }
}
