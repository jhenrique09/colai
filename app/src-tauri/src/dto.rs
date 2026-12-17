//! JSON shapes sent to the UI. Mirrors `app/src/lib/api.ts`; keep both in sync.

use std::time::{SystemTime, UNIX_EPOCH};

use colai_engine::{Config, Decision, Outcome, PassReason, PauseState, Status};
use serde::Serialize;

fn epoch_ms(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusDto {
    pub pause: &'static str,
    pub paused_until_ms: Option<u64>,
    pub rule: Option<String>,
    pub intercepting: bool,
    pub accessibility: bool,
}

impl From<&Status> for StatusDto {
    fn from(s: &Status) -> Self {
        let (pause, paused_until_ms) = match s.pause {
            PauseState::Active => ("active", None),
            PauseState::Paused => ("paused", None),
            PauseState::PausedUntil(t) => ("paused_until", Some(epoch_ms(t))),
        };
        StatusDto {
            pause,
            paused_until_ms,
            rule: s.rule.clone(),
            intercepting: s.intercepting,
            accessibility: s.accessibility,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AppStateDto {
    pub status: StatusDto,
    pub config: Config,
    pub config_path: String,
    pub language: &'static str,
    pub onboarded: bool,
    pub version: String,
    pub update: crate::updater::UpdateState,
    /// The app can replace itself (a release build, installed in a writable folder).
    pub can_self_update: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunningAppDto {
    pub bundle_id: Option<String>,
    pub name: String,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FocusedAppDto {
    pub bundle_id: Option<String>,
    pub name: Option<String>,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PreviewDto {
    pub plain: String,
    pub html: Option<String>,
    pub score: f32,
    pub is_markdown: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DecisionDto {
    pub id: u64,
    pub at_ms: u64,
    pub app: Option<String>,
    pub rule: Option<String>,
    pub outcome: &'static str,
    pub detail: Option<String>,
    pub score: Option<f32>,
    pub input_chars: usize,
    pub output_bytes: usize,
    pub total_ms: f64,
    pub reads: u32,
    pub restored: Option<bool>,
}

fn reason(r: PassReason) -> &'static str {
    match r {
        PassReason::Paused => "paused",
        PassReason::NoRule => "no_rule",
        PassReason::SecureInput => "secure_input",
        PassReason::NoText => "no_text",
        PassReason::Sensitive => "sensitive",
        PassReason::AlreadyConverted => "already_converted",
        PassReason::HasRichText => "has_rich_text",
        PassReason::NotMarkdown => "not_markdown",
        PassReason::PassthroughProfile => "passthrough_profile",
        PassReason::Watchdog => "watchdog",
        PassReason::ConverterPanicked => "converter_panicked",
    }
}

impl From<&Decision> for DecisionDto {
    fn from(d: &Decision) -> Self {
        let (outcome, detail) = match &d.outcome {
            Outcome::Converted { profile } => ("converted", Some(profile.clone())),
            Outcome::PassedThrough(r) => ("passed_through", Some(reason(*r).to_owned())),
            Outcome::PastedRaw => ("pasted_raw", None),
            Outcome::Undone => ("undone", None),
            Outcome::NothingToUndo => ("nothing_to_undo", None),
        };
        DecisionDto {
            id: d.id,
            at_ms: epoch_ms(d.at),
            app: d.app.clone(),
            rule: d.rule.clone(),
            outcome,
            detail,
            score: d.score,
            input_chars: d.input_chars,
            output_bytes: d.output_bytes,
            total_ms: d.total_ms,
            reads: d.reads,
            restored: d.restored,
        }
    }
}
