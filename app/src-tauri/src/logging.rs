//! Log files in `~/Library/Logs/Colai/`, one per day, the last 7 kept.
//!
//! **Never log clipboard contents or window titles** (Teams titles carry participant
//! names and the account e-mail). Log app names, rule names, outcomes, sizes and
//! timings only.

use std::path::PathBuf;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{Builder, Rotation};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::writer::MakeWriterExt;

const KEEP_FILES: usize = 7;

pub fn log_dir() -> Option<PathBuf> {
    #[allow(deprecated)]
    std::env::home_dir().map(|h| h.join("Library/Logs/Colai"))
}

/// Starts logging; keep the guard alive for the whole run (it flushes on drop).
/// `COLAI_LOG` sets the filter (default `info`). Debug builds also log to stderr.
pub fn init() -> Option<WorkerGuard> {
    let filter = EnvFilter::try_from_env("COLAI_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let appender = log_dir().and_then(|dir| {
        Builder::new()
            .rotation(Rotation::DAILY)
            .filename_prefix("colai")
            .filename_suffix("log")
            .max_log_files(KEEP_FILES)
            .build(dir)
            .ok()
    });
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false);
    match appender {
        Some(appender) => {
            let (file, guard) = tracing_appender::non_blocking(appender);
            if cfg!(debug_assertions) {
                builder
                    .with_ansi(false)
                    .with_writer(file.and(std::io::stderr))
                    .init();
            } else {
                builder.with_ansi(false).with_writer(file).init();
            }
            Some(guard)
        }
        None => {
            builder.with_writer(std::io::stderr).init();
            None
        }
    }
}
