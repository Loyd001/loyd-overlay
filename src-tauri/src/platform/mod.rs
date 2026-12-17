//! Everything that depends on the operating system, and nothing else.
//!
//! **The rule:** `#[cfg(windows)]` / `#[cfg(target_os = ...)]` appear in this
//! module and in `Cargo.toml`, and nowhere else in `src/`. CI enforces it. The
//! rest of the meter calls `platform::...` and never asks which OS it is on.
//!
//! Exactly one OS implementation is compiled in, chosen below. Each lives in its
//! own folder and exposes the **same modules, functions and signatures**:
//!
//! - `win32/` — Windows, the platform the app ships on.
//! - `unsupported/` — every other target (2.2.0: the Linux port went with AION 2). It compiles and does the
//!   safe nothing.
//!
//! OS-neutral helpers that only *support* platform code (the screenshot rect
//! maths and PNG encoder, hotkey-label parsing, the meter anchor's placement
//! maths) live beside this file and re-export the OS half, so callers have one
//! path either way.
//!
//! The folder is `win32`, not `windows`: a local module named `windows` would
//! shadow the `windows` crate the Windows code is written against.

#[cfg(windows)]
#[path = "win32/mod.rs"]
mod os;

// 2.2.0: Windows only (the Linux code went with AION 2).
#[cfg(not(windows))]
#[path = "unsupported/mod.rs"]
mod os;

pub mod hotkeys;
pub mod meter_anchor;
pub mod screenshot;

pub use os::{dialog, window, window_detector};

pub use os::atomic_file;

/// Which web process a window's page shares, where the OS gives each window
/// its own unless told otherwise (Linux: `window::share_process`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessGroup {
    /// The meter and its own windows: Settings, History, Details.
    Meter,
    /// The plugin dock, plugin windows and their widgets, apart from the
    /// meter's, so a busy plugin never stalls the meter.
    Plugins,
}

