//! loyd.gg Overlay: the Path of Exile 2 companion by loyd.gg.
//!
//! Originally a fork of A2Tools DPS Meter by taengu (GPL-3.0-or-later). Since 2.2.0 the AION 2 part (the
//! A2Tools DPS meter, its packet capture, fights and plugins) is gone; its last state is kept on the branch
//! `aion-archiv` (tag `aion-final-2.1.54c`). What is left of A2Tools: the settings file, the log, the window
//! and hotkey helpers (`platform`), the small file and clock helpers.

pub mod clock;

#[cfg(feature = "desktop")]
pub mod config;
#[cfg(feature = "desktop")]
pub mod logging;
#[cfg(feature = "desktop")]
pub mod platform;

#[cfg(feature = "desktop")]
mod app;
#[cfg(feature = "desktop")]
mod atomic_file;
// loyd.gg's own code (src/loyd/).
#[cfg(feature = "desktop")]
mod loyd;

#[cfg(feature = "desktop")]
pub use app::run;
