//! Spieltest j (Loyd, 20.12.: „Overlays, die unter einem offenen Spielfenster liegen, verschwinden kurz und kommen
//! sofort wieder, wenn es zu ist“): the game's own windows – the inventory (right), the gem cutting (middle). Which one
//! is open the app learns only from the player's own key presses and clicks: a low-level keyboard hook that only
//! watches (the key still reaches the game, like the mouse buttons in `mouse.rs`) and a click on the window's ×.
//! Nothing of the screen is read, nothing of the game's memory, nothing is sent to the game. (GGG's rules for apps
//! next to the game: reading the screen at most once per manual key press – this reads none; listening to keys, as
//! Awakened PoE Trade and Exiled Exchange 2 do, the rules do not forbid.)
//!
//! - I opens and closes the inventory, G the gem cutting; Esc closes them; Enter opens and closes the chat (letters
//!   typed there change nothing); with Ctrl or Alt held nothing changes (other keybinds).
//! - A click on the window's × closes it; a new area closes all (the game's loading screen).
//! - An overlay whose window lies under an open one steps aside until it is closed; the others stay.
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::Mutex;

use super::places::Edge;

/// A window of the game an overlay can lie under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Inventory,
    GemCut,
}

/// Each window: its key (Windows key code), where it lies (edge, x, y, w, h in screen heights, as `places::KEEP_OUT`)
/// and the middle of its × (x from the edge, y). Measured on Loyd's screenshots j-6 and j-7 (2560×1440): the inventory
/// 1675…2560 × 0…1238 px, its × at 2515, 90; the gem cutting 800…1760 × 50…1245 px, its × at 1729, 108.
pub const PANES: [(Pane, u32, Edge, f64, f64, f64, f64, f64, f64); 2] = [
    (Pane::Inventory, 0x49, Edge::Right, 0.0, 0.0, 0.615, 0.86, 0.031, 0.0625),
    (Pane::GemCut, 0x47, Edge::Middle, -0.333, 0.035, 0.666, 0.83, 0.312, 0.075),
];
/// How near the × a click counts (screen heights).
const CLOSE_R: f64 = 0.022;
const VK_ESCAPE: u32 = 0x1B;
const VK_RETURN: u32 = 0x0D;

/// What the player has open, by his keys.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub open: Vec<Pane>,
    /// The chat is open (typed letters are no keybinds).
    pub chat: bool,
    /// Keys held down now (a held key repeats – it counts once).
    held: Vec<u32>,
}

impl State {
    /// A key pressed (`mods`: Ctrl or Alt held). Whether what is open changed.
    pub fn key_down(&mut self, vk: u32, mods: bool) -> bool {
        if self.held.contains(&vk) {
            return false;
        }
        self.held.push(vk);
        let before = self.open.clone();
        match vk {
            VK_RETURN if !mods => self.chat = !self.chat,
            VK_ESCAPE if self.chat => self.chat = false,
            VK_ESCAPE => self.open.clear(),
            _ if self.chat || mods => {}
            _ => {
                if let Some((p, ..)) = PANES.iter().find(|x| x.1 == vk) {
                    match self.open.iter().position(|o| o == p) {
                        Some(i) => {
                            self.open.remove(i);
                        }
                        None => self.open.push(*p),
                    }
                }
            }
        }
        self.open != before
    }

    pub fn key_up(&mut self, vk: u32) {
        self.held.retain(|k| *k != vk);
    }

    /// A left click at x, y in the game's picture (px, its size `sw`×`sh`): on the × of an open window, it closes.
    pub fn click(&mut self, x: f64, y: f64, sw: f64, sh: f64) -> bool {
        let before = self.open.len();
        self.open.retain(|p| {
            let (cx, cy) = close_at(*p, sw, sh);
            ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() > CLOSE_R * sh
        });
        self.open.len() != before
    }

    /// A new area (the loading screen closes the game's windows), or the game gone.
    pub fn reset(&mut self) -> bool {
        let was = !self.open.is_empty() || self.chat;
        self.open.clear();
        self.chat = false;
        was
    }
}

fn pane(p: Pane) -> &'static (Pane, u32, Edge, f64, f64, f64, f64, f64, f64) {
    PANES.iter().find(|x| x.0 == p).expect("every pane is listed")
}

/// Where a window of the game lies in its picture `sw`×`sh` (x, y, w, h).
pub fn rect(p: Pane, sw: f64, sh: f64) -> (f64, f64, f64, f64) {
    let z = pane(p);
    super::places::zone(&("", z.2, z.3, z.4, z.5, z.6), sw, sh)
}

/// The middle of its ×.
fn close_at(p: Pane, sw: f64, sh: f64) -> (f64, f64) {
    let z = pane(p);
    let x = match z.2 {
        Edge::Right => sw - z.7 * sh,
        Edge::Middle => sw / 2.0 + z.7 * sh,
        Edge::Left => z.7 * sh,
        Edge::Width => z.7 * sw,
    };
    (x, z.8 * sh)
}

/// Whether an overlay at `r` (x, y, w, h in the game's picture) lies under one of the windows `open`.
pub fn covered(r: (f64, f64, f64, f64), open: &[Pane], sw: f64, sh: f64) -> bool {
    open.iter().any(|p| super::places::hit(r, rect(*p, sw, sh)))
}

static STATE: Mutex<State> = Mutex::new(State { open: Vec::new(), chat: false, held: Vec::new() });
/// Counts every change (the windows' loop looks at once).
static SEQ: AtomicU64 = AtomicU64::new(0);

/// The game's windows open now.
pub fn open_now() -> Vec<Pane> {
    STATE.lock().open.clone()
}

pub fn seq() -> u64 {
    SEQ.load(Ordering::SeqCst)
}

fn changed() {
    SEQ.fetch_add(1, Ordering::SeqCst);
    ANY.store(!STATE.lock().open.is_empty(), Ordering::SeqCst);
}

static ANY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether one of the game's windows is open (asked by the mouse hook for every click – only an atomic read).
pub fn any_open() -> bool {
    ANY.load(Ordering::SeqCst)
}

/// A new area: all closed.
pub fn new_area() {
    if STATE.lock().reset() {
        changed();
    }
}

/// The setting „Bei offenen Spielfenstern ausblenden“ (on by default).
pub const KEY: &str = "loyd.poe2.paneHide";
static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The setting now (the windows' loop reads it now and then); on: the watching starts.
pub fn set_on(on: bool) {
    if on {
        start();
    }
    if ON.swap(on, Ordering::SeqCst) != on {
        changed();
    }
}

pub fn on() -> bool {
    ON.load(Ordering::SeqCst)
}

/// The game's picture on the screen (physical px: x, y, w, h), its window's inside; none: no game.
#[cfg(windows)]
pub fn game_rect() -> Option<(i32, i32, i32, i32)> {
    use windows::Win32::Foundation::{POINT, RECT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetClientRect};
    use windows::core::w;
    let h = unsafe { FindWindowW(None, w!("Path of Exile 2")) }.ok().filter(|h| !h.0.is_null())?;
    let mut r = RECT::default();
    unsafe { GetClientRect(h, &mut r) }.ok()?;
    let mut p = POINT { x: 0, y: 0 };
    let _ = unsafe { ClientToScreen(h, &mut p) };
    let (w, hh) = (r.right - r.left, r.bottom - r.top);
    (w > 100 && hh > 100).then_some((p.x, p.y, w, hh))
}

#[cfg(not(windows))]
pub fn game_rect() -> Option<(i32, i32, i32, i32)> {
    None
}

/// Starts watching the keys (once) and the clicks; only while PoE2 is in front does anything count.
pub fn start() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let (tx, rx) = std::sync::mpsc::channel::<(u32, bool)>();
        *SENDER.lock() = Some(tx);
        std::thread::Builder::new()
            .name("loyd-panes".into())
            .spawn(move || {
                for (vk, down) in rx {
                    if !down {
                        STATE.lock().key_up(vk);
                        continue;
                    }
                    if !crate::loyd::games::poe2_in_front() {
                        continue;
                    }
                    let changed_now = STATE.lock().key_down(vk, mods_held());
                    if changed_now {
                        changed();
                    }
                }
            })
            .ok();
        hook();
        crate::loyd::diag::line("panes: watching the keys I, G, Esc, Enter and clicks on a game window's × (no screen read)");
        crate::loyd::mouse::on_click(any_open, Box::new(|x, y| {
            if !crate::loyd::games::poe2_in_front() {
                return;
            }
            if let Some((gx, gy, gw, gh)) = game_rect() {
                if STATE.lock().click((x - gx) as f64, (y - gy) as f64, gw as f64, gh as f64) {
                    changed();
                }
            }
        }));
    });
}

static SENDER: Mutex<Option<std::sync::mpsc::Sender<(u32, bool)>>> = Mutex::new(None);

#[cfg(windows)]
fn mods_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU};
    let down = |k: u16| unsafe { GetAsyncKeyState(k as i32) } as u16 & 0x8000 != 0;
    down(VK_CONTROL.0) || down(VK_MENU.0)
}

#[cfg(not(windows))]
fn mods_held() -> bool {
    false
}

/// The keyboard hook on a thread of its own: it only passes each key on (to `start`'s thread) and lets it through.
#[cfg(windows)]
fn hook() {
    std::thread::Builder::new()
        .name("loyd-keys-watch".into())
        .spawn(|| {
            use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
            use windows::Win32::UI::WindowsAndMessaging::*;
            unsafe extern "system" fn proc_(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
                if code >= 0 {
                    let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
                    let msg = wparam.0 as u32;
                    let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
                    let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
                    if down || up {
                        if let Some(tx) = SENDER.lock().as_ref() {
                            let _ = tx.send((info.vkCode, down));
                        }
                    }
                }
                unsafe { CallNextHookEx(None, code, wparam, lparam) }
            }
            unsafe {
                if SetWindowsHookExW(WH_KEYBOARD_LL, Some(proc_), None, 0).is_err() {
                    tracing::warn!("loyd: key watch not set");
                    return;
                }
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
            }
        })
        .ok();
}

#[cfg(not(windows))]
fn hook() {}

#[cfg(test)]
mod tests {
    use super::*;

    const I: u32 = 0x49;
    const G: u32 = 0x47;

    fn press(s: &mut State, vk: u32) -> bool {
        let c = s.key_down(vk, false);
        s.key_up(vk);
        c
    }

    /// I opens and closes the inventory, G the gem cutting, Esc closes all; a held key counts once.
    #[test]
    fn keys_open_and_close() {
        let mut s = State::default();
        assert!(press(&mut s, I) && s.open == vec![Pane::Inventory]);
        assert!(press(&mut s, G) && s.open == vec![Pane::Inventory, Pane::GemCut]);
        assert!(press(&mut s, G) && s.open == vec![Pane::Inventory]);
        assert!(s.key_down(I, false) && s.open.is_empty());
        assert!(!s.key_down(I, false), "held: it repeats, nothing changes");
        s.key_up(I);
        press(&mut s, I);
        press(&mut s, G);
        assert!(press(&mut s, VK_ESCAPE) && s.open.is_empty(), "Esc closes all");
        assert!(!press(&mut s, 0x41), "another key: nothing");
    }

    /// Letters typed in the chat and keys with Ctrl/Alt change nothing; Esc in the chat only closes the chat.
    #[test]
    fn chat_and_modifiers() {
        let mut s = State::default();
        press(&mut s, I);
        press(&mut s, VK_RETURN);
        assert!(s.chat);
        assert!(!press(&mut s, I) && !press(&mut s, G), "typed in the chat");
        assert!(!press(&mut s, VK_ESCAPE) && !s.chat && s.open == vec![Pane::Inventory], "Esc closes the chat only");
        assert!(!s.key_down(G, true), "Alt+G or Ctrl+G is another keybind");
    }

    /// A click on the ×: that window closes; elsewhere: nothing. A new area closes all.
    #[test]
    fn the_close_button_and_a_new_area() {
        let mut s = State::default();
        press(&mut s, I);
        press(&mut s, G);
        assert!(!s.click(1200.0, 700.0, 2560.0, 1440.0));
        assert!(s.click(2515.0, 90.0, 2560.0, 1440.0) && s.open == vec![Pane::GemCut], "Loyd's j-6: the inventory's ×");
        assert!(s.click(1729.0, 108.0, 2560.0, 1440.0) && s.open.is_empty(), "j-7: the gem cutting's ×");
        press(&mut s, I);
        assert!(s.reset() && s.open.is_empty());
    }

    /// Loyd's j-6 and j-7 (2560×1440): the inventory covers the overlays right (Spickzettel, Lexikon, Ausrüstung,
    /// XP-Leiste, Stoppuhr), not the left ones nor the strip below the middle; the gem cutting covers the Stoppuhr, not
    /// the Gemmen left of it.
    #[test]
    fn what_lies_under_which() {
        let (sw, sh) = (2560.0, 1440.0);
        let inv = [Pane::Inventory];
        for r in [(1755.0, 740.0, 233.0, 60.0), (2025.0, 740.0, 233.0, 60.0), (2295.0, 870.0, 233.0, 100.0), (2025.0, 930.0, 233.0, 40.0), (1705.0, 1085.0, 233.0, 45.0)] {
            assert!(covered(r, &inv, sw, sh), "{r:?}");
        }
        for r in [(561.0, 130.0, 233.0, 700.0), (20.0, 200.0, 233.0, 300.0), (1060.0, 1230.0, 233.0, 120.0), (1330.0, 1230.0, 233.0, 80.0)] {
            assert!(!covered(r, &inv, sw, sh), "{r:?}");
        }
        let gem = [Pane::GemCut];
        assert!(covered((1705.0, 1085.0, 233.0, 45.0), &gem, sw, sh), "the Stoppuhr under the gem cutting");
        assert!(!covered((561.0, 130.0, 233.0, 700.0), &gem, sw, sh), "the Gemmen beside it");
        // Full HD the same, by its height.
        assert!(covered((1300.0, 600.0, 200.0, 100.0), &inv, 1920.0, 1080.0) && !covered((20.0, 200.0, 200.0, 300.0), &inv, 1920.0, 1080.0));
    }
}
