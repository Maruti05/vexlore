//! Logging, crash reports and the panic hook.
//!
//! * Logs: `%LOCALAPPDATA%\Vexlore\logs\vexlore.log.YYYY-MM-DD` (daily rotation).
//! * Crash reports: `%LOCALAPPDATA%\Vexlore\crashes\crash-<time>.txt`, written
//!   locally only. Nothing is ever uploaded (see PRIVACY.md).

use std::fs;
use std::panic;
use std::path::PathBuf;

use tracing_appender::non_blocking::WorkerGuard;

#[must_use]
pub fn data_dir() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("Vexlore")
}

#[must_use]
pub fn log_dir() -> PathBuf {
    data_dir().join("logs")
}

#[must_use]
pub fn crash_dir() -> PathBuf {
    data_dir().join("crashes")
}

/// Sets up logging and the panic hook. Keep the returned guard alive for the
/// whole run, otherwise buffered log lines may be lost on exit.
#[must_use]
pub fn init() -> Option<WorkerGuard> {
    let guard = if fs::create_dir_all(log_dir()).is_ok() {
        let appender = tracing_appender::rolling::daily(log_dir(), "vexlore.log");
        let (writer, guard) = tracing_appender::non_blocking(appender);
        let _ = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::INFO)
            .with_writer(writer)
            .with_ansi(false)
            .try_init();
        Some(guard)
    } else {
        None
    };
    install_panic_hook();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "Vexlore starting");
    guard
}

fn install_panic_hook() {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let location =
            info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let message = if let Some(text) = info.payload().downcast_ref::<&str>() {
            (*text).to_owned()
        } else if let Some(text) = info.payload().downcast_ref::<String>() {
            text.clone()
        } else {
            "unknown panic payload".to_owned()
        };
        let backtrace = std::backtrace::Backtrace::force_capture();
        tracing::error!(%location, %message, "panic");
        write_crash_report(&location, &message, &backtrace.to_string());
        previous(info);
    }));
}

fn write_crash_report(location: &str, message: &str, backtrace: &str) {
    if fs::create_dir_all(crash_dir()).is_err() {
        return;
    }
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let path = crash_dir().join(format!("crash-{stamp}.txt"));
    let content = format!(
        "Vexlore {version}\nLocation: {location}\nMessage: {message}\n\nBacktrace:\n{backtrace}\n",
        version = env!("CARGO_PKG_VERSION"),
    );
    if let Err(err) = fs::write(&path, content) {
        tracing::warn!(error = %err, "could not write crash report");
    }
}
