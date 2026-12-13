//! The Microsoft Store package (2.1.34): the same app as an MSIX, signed by
//! Microsoft. Built with the cargo feature `store`. What differs:
//! - updates come from the Store (our updater stays off, update.rs);
//! - "Mit Windows starten" opens Windows' own list of startup apps (the
//!   package's StartupTask; a Run key written from a package does not count);
//! - installed next to the loyd.gg/GitHub version: a note once, "eine reicht"
//!   (only one runs at a time anyway: the same single-instance lock).
//!
//! Part of loyd-overlay, a fork of A2Tools DPS Meter by taengu.
//! Copyright (C) 2026 loyd.gg. GPL-3.0-or-later, see LICENSE.

/// Built as the Store package.
pub fn is_store() -> bool {
    cfg!(feature = "store")
}

/// The Store package's identity (Partner Center, not secret).
pub const IDENTITY_NAME: &str = "loyd.gg.loyd.gg";
pub const PUBLISHER: &str = "CN=0D579671-EF41-46F0-8803-C008A71A224A";
pub const FAMILY_NAME: &str = "loyd.gg.loyd.gg_0bmr0aw338f3t";
pub const STORE_ID: &str = "9PLN9TVRFVMM";
/// The Store page (for loyd.gg/app and the note).
pub const STORE_URL: &str = "https://apps.microsoft.com/detail/9PLN9TVRFVMM";

/// 2.1.47: the Store app's own page for the package ("Bitte aktualisieren" in the Store package).
pub const STORE_APP_URL: &str = "ms-windows-store://pdp/?productid=9PLN9TVRFVMM";

/// 2.1.47: "Bitte aktualisieren" in the Store package: the Store's page (its app, else the web page) –
/// our own updater is off there, a check would do nothing.
pub fn open_store_page() {
    if tauri_plugin_opener::open_url(STORE_APP_URL, None::<&str>).is_err() {
        crate::loyd::poe2::open_in_browser(STORE_URL);
    }
}

/// Windows' own startup list (the package's StartupTask is switched there).
pub const STARTUP_SETTINGS: &str = "ms-settings:startupapps";

/// 2.1.48: the Microsoft Store's own answer for this package: an update's version ("2.1.48"), or
/// none (none there, not the Store package, no answer). Asks only, never installs.
#[cfg(windows)]
pub fn update_version() -> Option<String> {
    use windows::Services::Store::StoreContext;
    if !is_store() {
        return None;
    }
    let ctx = StoreContext::GetDefault().ok()?;
    let list = ctx.GetAppAndOptionalStorePackageUpdatesAsync().ok()?.get().ok()?;
    let first = list.GetAt(0).ok()?;
    let v = first.Package().ok()?.Id().ok()?.Version().ok()?;
    Some(format!("{}.{}.{}", v.Major, v.Minor, v.Build))
}

#[cfg(not(windows))]
pub fn update_version() -> Option<String> {
    None
}

/// The other version (loyd.gg/GitHub, per-user NSIS install) is there too:
/// its uninstall entry names the product.
#[cfg(windows)]
pub fn other_install_present() -> bool {
    let out = std::process::Command::new("reg")
        .args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall", "/s", "/f", "loyd.gg Overlay", "/d"])
        .output();
    out.is_ok_and(|o| found_in(&String::from_utf8_lossy(&o.stdout)))
}

#[cfg(not(windows))]
pub fn other_install_present() -> bool {
    false
}

/// `reg query … /f "loyd.gg Overlay" /d` printed a match.
pub fn found_in(reg_output: &str) -> bool {
    reg_output.lines().any(|l| l.contains("DisplayName") && l.contains("loyd.gg Overlay"))
}

/// The note when both are installed.
pub fn twice_note(lang: &str) -> (&'static str, &'static str) {
    match lang {
        "en" => ("You have the app twice", "You installed the loyd.gg app from the Microsoft Store and from loyd.gg. One is enough – remove the other under Windows Settings → Apps. Only one runs at a time."),
        "fr" => ("Tu as l’appli deux fois", "Tu as installé l’appli loyd.gg depuis le Microsoft Store et depuis loyd.gg. Une seule suffit – désinstalle l’autre dans Paramètres Windows → Applications. Une seule tourne à la fois."),
        _ => ("Du hast die App zweimal", "Du hast die loyd.gg App aus dem Microsoft Store und von loyd.gg installiert. Eine reicht – deinstalliere die andere unter Windows-Einstellungen → Apps. Es läuft immer nur eine."),
    }
}

/// At the start of the Store package: the note once, if both are installed.
pub fn at_start(lang: &str, told_before: bool) -> Option<(&'static str, &'static str)> {
    (is_store() && !told_before && other_install_present()).then(|| twice_note(lang))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_store_package_knows_itself_and_the_other_install() {
        assert_eq!(is_store(), cfg!(feature = "store"));
        assert!(FAMILY_NAME.starts_with(IDENTITY_NAME) && STORE_URL.ends_with(STORE_ID));
        let out = "HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\loyd.gg Overlay\n    DisplayName    REG_SZ    loyd.gg Overlay\n\nEnd of search: 1 match(es) found.";
        assert!(found_in(out));
        assert!(!found_in("End of search: 0 match(es) found."));
        for l in ["de", "en", "fr"] {
            assert!(twice_note(l).1.len() > 40);
        }
        // Not the Store build: never a note.
        if !is_store() {
            assert!(at_start("de", false).is_none());
        }
    }
}
