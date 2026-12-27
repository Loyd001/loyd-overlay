//! 2.4.0 (a player: „Passivbaum lädt nicht, dauerhaft Fehler“): where no window of ours can say it – the window itself
//! could not be made, or Windows' WebView2 is missing and none can – a small box of Windows' with one sentence and the
//! button „Nochmal versuchen“. (MessageBox knows only „Wiederholen“, in Windows' language; so a TaskDialog.)
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-only, see LICENSE.

/// "de", "en" or "fr" for a language tag, German for all others.
fn at(lang: &str) -> usize {
    match lang.get(..2).unwrap_or("") { "en" => 1, "fr" => 2, _ => 0 }
}

pub fn again(lang: &str) -> &'static str {
    ["Nochmal versuchen", "Try again", "Réessayer"][at(lang)]
}

fn close(lang: &str) -> &'static str {
    ["Schließen", "Close", "Fermer"][at(lang)]
}

/// The tree window could not be made.
pub fn no_window(lang: &str) -> &'static str {
    [
        "Das Fenster mit dem Passivbaum ließ sich nicht öffnen.",
        "The passive tree window could not be opened.",
        "La fenêtre de l’arbre passif n’a pas pu s’ouvrir.",
    ][at(lang)]
}

/// Windows' WebView2 is not there: no window of the app can open.
pub fn no_webview(lang: &str) -> &'static str {
    [
        "Auf deinem PC fehlt „Microsoft Edge WebView2“. Ohne das kann ich keine Fenster zeigen. Installiere es von microsoft.com und versuch es nochmal.",
        "“Microsoft Edge WebView2” is missing on your PC. Without it I can’t show any windows. Install it from microsoft.com and try again.",
        "« Microsoft Edge WebView2 » manque sur ton PC. Sans lui, je ne peux afficher aucune fenêtre. Installe-le depuis microsoft.com et réessaie.",
    ][at(lang)]
}

/// Blocking (never on the main thread while the app runs). True: „Nochmal versuchen“.
#[cfg(windows)]
pub fn ask(text: &str, lang: &str) -> bool {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::Controls::{TASKDIALOG_BUTTON, TASKDIALOG_NOTIFICATIONS, TASKDIALOGCONFIG, TDF_ALLOW_DIALOG_CANCELLATION, TDN_CREATED, TaskDialogIndirect};
    use windows::Win32::UI::WindowsAndMessaging::{HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow, SetWindowPos};
    use windows::core::{HRESULT, HSTRING, PCWSTR};
    const AGAIN: i32 = 100;
    const CLOSE: i32 = 101;
    // Over the game and the overlay's own windows.
    unsafe extern "system" fn made(w: HWND, msg: TASKDIALOG_NOTIFICATIONS, _: WPARAM, _: LPARAM, _: isize) -> HRESULT {
        if msg == TDN_CREATED {
            unsafe {
                let _ = SetWindowPos(w, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                let _ = SetForegroundWindow(w);
            }
        }
        HRESULT(0)
    }
    let (title, text, again, close) = (HSTRING::from("loyd.gg"), HSTRING::from(text), HSTRING::from(again(lang)), HSTRING::from(close(lang)));
    let buttons = [
        TASKDIALOG_BUTTON { nButtonID: AGAIN, pszButtonText: PCWSTR(again.as_ptr()) },
        TASKDIALOG_BUTTON { nButtonID: CLOSE, pszButtonText: PCWSTR(close.as_ptr()) },
    ];
    let config = TASKDIALOGCONFIG {
        cbSize: std::mem::size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION,
        pszWindowTitle: PCWSTR(title.as_ptr()),
        pszContent: PCWSTR(text.as_ptr()),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: AGAIN,
        pfCallback: Some(made),
        ..Default::default()
    };
    let mut pressed = 0;
    unsafe { TaskDialogIndirect(&config, Some(&mut pressed), None, None) }.is_ok() && pressed == AGAIN
}

#[cfg(not(windows))]
pub fn ask(_text: &str, _lang: &str) -> bool {
    false
}

/// Windows' language (the settings are not read yet).
#[cfg(windows)]
fn windows_language() -> &'static str {
    match unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3ff {
        0x09 => "en",
        0x0c => "fr",
        _ => "de",
    }
}

#[cfg(not(windows))]
fn windows_language() -> &'static str {
    "de"
}

/// Before anything opens: is WebView2 there? Without it no window comes and nobody says why. False: the player closed
/// the box. (`LOYD_NO_WEBVIEW`: for looking at the box, debug builds.)
pub fn webview_there() -> bool {
    let missing = || tauri::webview_version().is_err() || (cfg!(debug_assertions) && std::env::var_os("LOYD_NO_WEBVIEW").is_some());
    while missing() {
        let lang = windows_language();
        if !ask(no_webview(lang), lang) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The box itself, for looking at it (closes when it is answered): `LOYD_BOX_LANG` de, en or fr.
    #[test]
    #[ignore]
    fn show_the_box() {
        let Ok(lang) = std::env::var("LOYD_BOX_LANG") else { return };
        println!("again: {}", ask(no_webview(&lang), &lang));
    }

    #[test]
    fn one_sentence_and_the_button_in_three_languages() {
        for f in [again, close, no_window, no_webview] {
            let all: std::collections::BTreeSet<&str> = ["de", "en", "fr"].map(f).into();
            assert_eq!(all.len(), 3);
        }
        assert_eq!((again("de-DE"), again("en-US"), again("fr"), again("")), ("Nochmal versuchen", "Try again", "Réessayer", "Nochmal versuchen"));
        let wins = include_str!("poe2/wins.rs");
        assert!(wins.matches("tree_failed(app, url").count() >= 2, "no window: said, never silent");
        assert!(include_str!("../app.rs").contains("if !crate::loyd::retry::webview_there() {"), "asked before the first window");
    }
}
