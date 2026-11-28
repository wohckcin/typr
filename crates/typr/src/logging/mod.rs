//! Where typr writes down what went wrong and what happened at runtime.
//!
//! Uses `tracing` + `tracing-subscriber` (`EnvFilter`) layered to both stderr and daily rolling
//! log files under the application's logs folder via `tracing-appender::non_blocking`, so the UI
//! thread never blocks on file writes.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// Default filter when `TYPR_LOG` and `RUST_LOG` are unset or unreadable.
pub const DEFAULT_FILTER: &str = "typr=warn";

/// Maximum number of daily rolling log files retained in the logs folder.
pub const MAX_LOG_FILES: usize = 7;

static INSTALLED: OnceLock<PathBuf> = OnceLock::new();
static GUARD: Mutex<Option<WorkerGuard>> = Mutex::new(None);

/// Install the tracing subscriber for the rest of the process, writing to stderr and daily
/// rolling files inside `logs`.
///
/// Calling it twice installs nothing the second time and returns the existing logs directory so
/// tests that start the app multiple times in one process stay idempotent.
pub fn install(logs: &Path, filter: EnvFilter) -> std::io::Result<PathBuf> {
    if let Some(existing) = INSTALLED.get() {
        return Ok(existing.clone());
    }
    std::fs::create_dir_all(logs)?;
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("typr")
        .filename_suffix("log")
        .max_log_files(MAX_LOG_FILES)
        .build(logs)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    let (file_writer, guard) = tracing_appender::non_blocking(appender);

    let subscriber = tracing_subscriber::registry()
        .with(filter)
        .with(
            tracing_subscriber::fmt::layer()
                .compact()
                .with_writer(std::io::stderr),
        )
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(file_writer),
        );

    match subscriber.try_init() {
        Ok(()) => {
            *GUARD
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(guard);
            #[expect(
                clippy::let_underscore_must_use,
                reason = "a second concurrent install keeps the first logs path"
            )]
            let _ = INSTALLED.set(logs.to_path_buf());
        }
        Err(error) => {
            drop(guard);
            tracing::warn!(
                %error,
                "a tracing subscriber was already installed, so typr's log file stays empty"
            );
        }
    }
    Ok(logs.to_path_buf())
}

/// The `EnvFilter` read from `TYPR_LOG`, falling back to `RUST_LOG` and defaulting to
/// [`DEFAULT_FILTER`].
pub fn filter_from_env() -> EnvFilter {
    let raw = std::env::var("TYPR_LOG")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| std::env::var("RUST_LOG").ok());
    filter_from(raw.as_deref())
}

/// Parse an `EnvFilter` directive from `value`, scoping bare levels (`info`, `debug`, etc.) to
/// `typr` so dependency logs stay quiet unless explicitly targeted.
pub(crate) fn directive_from(value: Option<&str>) -> String {
    let Some(text) = value.map(str::trim).filter(|text| !text.is_empty()) else {
        return DEFAULT_FILTER.to_owned();
    };
    if text.contains('=') || text.contains(',') {
        return if EnvFilter::try_new(text).is_ok() {
            text.to_owned()
        } else {
            DEFAULT_FILTER.to_owned()
        };
    }
    match text.to_ascii_lowercase().as_str() {
        level @ ("off" | "error" | "warn" | "info" | "debug" | "trace") => {
            format!("typr={level}")
        }
        _ => DEFAULT_FILTER.to_owned(),
    }
}

pub(crate) fn filter_from(value: Option<&str>) -> EnvFilter {
    EnvFilter::try_new(directive_from(value)).unwrap_or_else(|_| EnvFilter::new(DEFAULT_FILTER))
}

/// Every cause beneath an error, in order, on one line.
pub fn describe(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        text.push_str(": ");
        text.push_str(&error.to_string());
        cause = error.source();
    }
    text
}

/// Flush buffered non-blocking log records before process exit by dropping the appender guard.
pub fn shutdown() {
    drop(
        GUARD
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take(),
    );
}

#[cfg(test)]
mod tests;
