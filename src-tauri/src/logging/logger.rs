use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::Layer;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;


pub fn init_logging() {
    // Console layer: respects RUST_LOG env var, defaults to "info"
    let console_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));
    let fmt_layer = tracing_subscriber::fmt::layer()
        .with_target(false)
        .with_filter(console_filter);

    // File layer: captures ALL events (debug+) when enabled — no filtering
    // The DebugFileLayer checks DEBUG_ENABLED internally
    let file_filter = EnvFilter::new("debug");

    tracing_subscriber::registry()
        .with(fmt_layer)
        .with(DebugFileLayer.with_filter(file_filter))
        .init();
}

// ===== Debug File Logger (tracing layer) =====

static DEBUG_ENABLED: AtomicBool = AtomicBool::new(false);
static DEBUG_WRITER: Mutex<Option<DebugFileWriter>> = Mutex::new(None);

struct DebugFileWriter {
    writer: std::io::BufWriter<std::fs::File>,
    bytes_written: u64,
    path: PathBuf,
}

const MAX_DEBUG_LOG_SIZE: u64 = 5 * 1024 * 1024; // 5 MB

/// The log before the current one, kept when debug.log fills up.
const PREVIOUS_DEBUG_LOG: &str = "debug.old.log";

/// Opens debug.log for appending. A full one is moved to debug.old.log first
/// (replacing the one before), so the log always has room: a full log used to
/// stop it for good, across restarts too.
fn open_debug_log(path: &std::path::Path) -> Option<DebugFileWriter> {
    let full = std::fs::metadata(path).is_ok_and(|m| m.len() >= MAX_DEBUG_LOG_SIZE);
    if full {
        let previous = path.with_file_name(PREVIOUS_DEBUG_LOG);
        let _ = std::fs::remove_file(&previous);
        let _ = std::fs::rename(path, &previous);
    }
    let file = crate::platform::atomic_file::private(std::fs::OpenOptions::new().create(true).append(true)).open(path).ok()?;
    let bytes_written = file.metadata().map(|m| m.len()).unwrap_or(0);
    Some(DebugFileWriter { writer: std::io::BufWriter::new(file), bytes_written, path: path.to_path_buf() })
}

/// Custom tracing layer that writes debug+ events to debug.log when enabled.
struct DebugFileLayer;

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for DebugFileLayer {
    fn on_event(
        &self,
        event: &tracing::Event<'_>,
        _ctx: tracing_subscriber::layer::Context<'_, S>,
    ) {
        if !DEBUG_ENABLED.load(Ordering::Relaxed) {
            return;
        }
        // Use try_lock to avoid deadlock if tracing is called while we hold the lock
        let mut guard = match DEBUG_WRITER.try_lock() {
            Some(g) => g,
            None => return,
        };
        if guard.as_ref().is_some_and(|l| l.bytes_written >= MAX_DEBUG_LOG_SIZE) {
            let path = guard.as_ref().map(|l| l.path.clone()).unwrap_or_default();
            *guard = None; // closed before it is moved
            *guard = open_debug_log(&path);
        }
        let logger = match guard.as_mut() {
            Some(l) => l,
            None => return,
        };

        let now = chrono::Local::now().format("%H:%M:%S%.3f");
        let level = match *event.metadata().level() {
            tracing::Level::ERROR => "ERROR",
            tracing::Level::WARN => "WARN",
            tracing::Level::INFO => "INFO",
            tracing::Level::DEBUG => "DEBUG",
            tracing::Level::TRACE => "TRACE",
        };
        let module = event.metadata().module_path().unwrap_or("");
        // Extract short module name (last segment)
        let short_module = module.rsplit("::").next().unwrap_or(module);

        let mut visitor = MessageVisitor(String::new());
        event.record(&mut visitor);

        let msg = shorten(visitor.0);

        let line = format!("{} {} {} - {}\n", now, level, short_module, msg);
        let len = line.len() as u64;
        if logger.writer.write_all(line.as_bytes()).is_ok() {
            logger.bytes_written += len;
            let _ = logger.writer.flush();
        }
    }
}

struct MessageVisitor(String);

impl tracing::field::Visit for MessageVisitor {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.0 = format!("{:?}", value);
        } else if !self.0.is_empty() {
            self.0.push_str(&format!(" {}={:?}", field.name(), value));
        } else {
            self.0 = format!("{}={:?}", field.name(), value);
        }
    }

    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        if field.name() == "message" {
            self.0 = value.to_string();
        } else if !self.0.is_empty() {
            self.0.push_str(&format!(" {}={}", field.name(), value));
        } else {
            self.0 = format!("{}={}", field.name(), value);
        }
    }
}

pub fn set_debug_enabled(enabled: bool, log_dir: &std::path::Path) {
    let prev = DEBUG_ENABLED.swap(enabled, Ordering::SeqCst);
    if enabled && !prev {
        let path = log_dir.join("debug.log");
        if let Some(writer) = open_debug_log(&path) {
            {
                let mut guard = DEBUG_WRITER.lock();
                *guard = Some(writer);
            } // guard dropped before tracing
            tracing::info!("Debug file logging started: {}", path.display());
        }
    } else if !enabled && prev {
        {
            let mut guard = DEBUG_WRITER.lock();
            *guard = None;
        } // guard dropped before tracing
        tracing::info!("Debug file logging stopped");
    }
}

pub fn is_debug_enabled() -> bool {
    DEBUG_ENABLED.load(Ordering::Relaxed)
}

/// Cut a long message to 240 bytes like the Kotlin version, on a character
/// boundary: names and chat in Korean are three bytes a character.
fn shorten(msg: String) -> String {
    if msg.len() <= 240 {
        return msg;
    }
    let mut cut = 237;
    while !msg.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}...", &msg[..cut])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_messages_are_cut_on_a_character_boundary() {
        let msg = "가".repeat(200);
        let short = shorten(msg.clone());
        assert!(short.len() <= 240 && short.ends_with("..."));
        assert_eq!(shorten("short".into()), "short");
    }
}
