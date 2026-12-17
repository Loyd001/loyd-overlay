//! The Windows implementation. Every module here has a twin with the same
//! signatures in `../unsupported/` (and, later, `../linux/`).

#[cfg(test)]
mod atomic_file_tests;

pub mod atomic_file;
pub mod dialog;
pub mod hotkeys;
pub mod screen;
pub mod window;
pub mod window_detector;
