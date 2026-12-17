//! Colaí engine: rule matching, the paste pipeline with its safety invariants, clipboard
//! restore, undo, pause and the `config.toml` (schema, presets, live reload).
//!
//! Generic over [`colai_platform::Platform`], so it runs against the real macOS backend
//! in the app and against [`fake::FakePlatform`] in tests.

pub mod config;
mod engine;
#[cfg(any(test, feature = "fake"))]
pub mod fake;

pub use config::{Config, ConfigError, NotifyPolicy};
pub use engine::{
    Decision, Engine, EngineEvent, EngineListener, HOTKEY_PASTE_RAW, HOTKEY_TOGGLE_PAUSE,
    HOTKEY_UNDO, Outcome, PassReason, PauseState, RESTORE_CAP, RESTORE_DEBOUNCE, Status, WATCHDOG,
};
