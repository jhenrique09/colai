//! Commands for the settings UI. Mirrors `app/src/lib/api.ts`; keep both in sync.
//!
//! All of them are sync, so Tauri runs them on the main thread, where the engine lives.
//! None returns clipboard contents.

use std::collections::HashSet;
use std::time::Duration;

use base64::Engine as _;
use colai_core::{convert, detect};
use colai_engine::config::Profile;
use colai_engine::{Config, ConfigError};
use colai_platform::Platform;
use tauri::AppHandle;

use crate::dto::{AppStateDto, DecisionDto, FocusedAppDto, PreviewDto, RunningAppDto, StatusDto};
use crate::i18n;
use crate::shell::{self, engine};
use crate::updater;

const OWN_BUNDLE_ID: &str = "dev.colai.app";
/// Larger texts are not previewed (the UI has a textarea, not a file picker).
const PREVIEW_LIMIT: usize = 256 * 1024;

#[tauri::command]
pub fn get_state(app: AppHandle) -> Result<AppStateDto, String> {
    let engine = engine()?;
    Ok(AppStateDto {
        status: StatusDto::from(&engine.status()),
        config: engine.config(),
        config_path: shell::config_path().display().to_string(),
        language: i18n::lang().tag(),
        onboarded: shell::onboarded(),
        version: app.package_info().version.to_string(),
        update: updater::state(),
        can_self_update: updater::can_self_update(),
    })
}

fn issues(e: ConfigError) -> Vec<String> {
    match e {
        ConfigError::Invalid(list) => list,
        other => vec![other.to_string()],
    }
}

/// Validates, writes `config.toml` and applies it. Rejects with the list of problems.
#[tauri::command]
pub fn save_config(config: Config) -> Result<(), Vec<String>> {
    let engine = engine().map_err(|e| vec![e])?;
    config.validate().map_err(issues)?;
    config.save(&shell::config_path()).map_err(issues)?;
    // Emits ConfigReloaded → `colai://config`; the file watcher then sees an identical
    // config and does nothing.
    engine.set_config(config).map_err(issues)
}

#[tauri::command]
pub fn default_config() -> Config {
    Config::default()
}

#[tauri::command]
pub fn running_apps() -> Result<Vec<RunningAppDto>, String> {
    let engine = engine()?;
    let mut seen = HashSet::new();
    let mut apps: Vec<RunningAppDto> = engine
        .platform()
        .running_apps(true)
        .into_iter()
        .filter(|a| a.bundle_id.as_deref() != Some(OWN_BUNDLE_ID))
        .filter(|a| seen.insert(a.bundle_id.clone().unwrap_or_else(|| a.name.clone())))
        .map(|a| RunningAppDto {
            icon: a.icon_png.map(|png| {
                format!(
                    "data:image/png;base64,{}",
                    base64::engine::general_purpose::STANDARD.encode(png)
                )
            }),
            bundle_id: a.bundle_id,
            name: a.name,
        })
        .collect();
    apps.sort_by_key(|a| a.name.to_lowercase());
    Ok(apps)
}

/// The app in front, or `None` when it is Colaí itself. The title is only shown to the
/// user (to build a title rule); it is never stored or logged.
#[tauri::command]
pub fn focused_app() -> Result<Option<FocusedAppDto>, String> {
    let engine = engine()?;
    let Some(fg) = engine.platform().foreground() else {
        return Ok(None);
    };
    if fg.pid == std::process::id() as i32 || fg.bundle_id.as_deref() == Some(OWN_BUNDLE_ID) {
        return Ok(None);
    }
    Ok(Some(FocusedAppDto {
        bundle_id: fg.bundle_id,
        name: fg.name,
        title: fg.title,
    }))
}

#[tauri::command]
pub fn preview(markdown: String, profile: Profile) -> Result<PreviewDto, String> {
    let engine = engine()?;
    if markdown.len() > PREVIEW_LIMIT {
        return Err(format!(
            "text too long to preview (max {} KB)",
            PREVIEW_LIMIT / 1024
        ));
    }
    let format = profile.to_format()?;
    let out = convert(&markdown, &format, &shell::labels());
    let score = detect(&markdown);
    Ok(PreviewDto {
        plain: out.plain,
        html: out.html,
        score: score.value,
        is_markdown: score.is_markdown(engine.config().sensitivity),
    })
}

#[tauri::command]
pub fn timeline() -> Result<Vec<DecisionDto>, String> {
    Ok(engine()?.timeline().iter().map(DecisionDto::from).collect())
}

#[tauri::command]
pub fn pause(minutes: Option<u64>) -> Result<(), String> {
    engine()?.pause(minutes.map(|m| Duration::from_secs(m * 60)));
    Ok(())
}

#[tauri::command]
pub fn resume() -> Result<(), String> {
    engine()?.resume();
    Ok(())
}

#[tauri::command]
pub fn undo_last() -> Result<(), String> {
    engine()?.undo_last();
    Ok(())
}

#[tauri::command]
pub fn accessibility() -> Result<bool, String> {
    let engine = engine()?;
    // Re-check so the tray and ⌘V interception follow a fresh grant right away.
    engine.refresh();
    Ok(engine.platform().permissions().accessibility)
}

#[tauri::command]
pub fn request_accessibility() -> Result<bool, String> {
    let engine = engine()?;
    let granted = engine.platform().request_accessibility();
    engine.refresh();
    Ok(granted)
}

#[tauri::command]
pub fn open_accessibility_settings() -> Result<(), String> {
    engine()?.platform().open_accessibility_settings();
    Ok(())
}

fn reveal(dir: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::process::Command::new("/usr/bin/open")
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_config_folder() -> Result<(), String> {
    let path = shell::config_path();
    reveal(path.parent().ok_or("the config has no folder")?)
}

/// `~/Library/Logs/Colai`: content-free logs to attach to a bug report.
#[tauri::command]
pub fn open_logs_folder() -> Result<(), String> {
    reveal(&crate::logging::log_dir().ok_or("no home folder")?)
}

#[tauri::command]
pub fn finish_onboarding() -> Result<(), String> {
    shell::finish_onboarding()
}

#[tauri::command]
pub fn update_state() -> updater::UpdateState {
    updater::state()
}

/// Looks for a new release now; the result arrives as `colai://update`.
#[tauri::command]
pub fn check_update(app: AppHandle) {
    updater::check(&app, true);
}

/// Installs the available release and restarts (or opens its page when this copy
/// can't replace itself).
#[tauri::command]
pub fn install_update(app: AppHandle) {
    updater::install(&app);
}

#[tauri::command]
pub fn open_release_page(app: AppHandle) {
    updater::open_release_page(&app);
}
