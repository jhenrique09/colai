//! Glue between the engine and Tauri: startup, engine events → UI/tray/notifications,
//! the settings window, launch at login.
//!
//! Everything here runs on the main thread (the engine is `!Send`): setup, tray menu
//! events, sync commands and the engine's own callbacks all do. Borrows of the
//! thread-locals are kept short so engine callbacks may re-enter.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;

use colai_core::Labels;
use colai_engine::{Config, Engine, EngineEvent};
use colai_platform::{Accelerator, MacPlatform, Platform};
use tauri::{
    ActivationPolicy, AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_notification::NotificationExt;

use crate::dto::{DecisionDto, StatusDto};
use crate::i18n::{self, Lang, t, t_args};
use crate::tray;

pub const SETTINGS: &str = "settings";
/// Passed by the login item, so a start at login stays in the menu bar.
pub const AUTOSTART_ARG: &str = "--autostart";
const ACCESSIBILITY_POLL: Duration = Duration::from_secs(2);

static APP: OnceLock<AppHandle> = OnceLock::new();

thread_local! {
    static ENGINE: RefCell<Option<Engine<MacPlatform>>> = const { RefCell::new(None) };
    static SHORTCUT_ERRORS: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static LAST_ACCESSIBILITY: Cell<Option<bool>> = const { Cell::new(None) };
}

pub fn app() -> Option<&'static AppHandle> {
    APP.get()
}

/// The engine, from the main thread.
pub fn engine() -> Result<Engine<MacPlatform>, String> {
    ENGINE
        .with(|e| e.borrow().clone())
        .ok_or_else(|| "the Colaí engine is only reachable from the main thread".to_owned())
}

/// `~/Library/Application Support/Colai/config.toml`, or `$COLAI_CONFIG` (handy for
/// trying things without touching the real config).
pub fn config_path() -> PathBuf {
    std::env::var_os("COLAI_CONFIG")
        .map(PathBuf::from)
        .or_else(Config::default_path)
        .unwrap_or_else(|| PathBuf::from("config.toml"))
}

fn onboarded_marker() -> PathBuf {
    config_path().with_file_name("onboarded")
}

pub fn onboarded() -> bool {
    onboarded_marker().exists()
}

pub fn finish_onboarding() -> Result<(), String> {
    std::fs::write(onboarded_marker(), b"").map_err(|e| e.to_string())
}

pub fn labels() -> Labels {
    Labels {
        image: t("label-image"),
    }
}

pub fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    app.set_activation_policy(ActivationPolicy::Accessory);
    let handle = app.handle().clone();
    let _ = APP.set(handle.clone());

    let path = config_path();
    let (config, load_error) = match Config::load_or_create(&path) {
        Ok(c) => (c, None),
        // Keep running with the defaults; the file is left alone so nothing the user
        // wrote is lost, and it is picked up again once fixed.
        Err(e) => (Config::default(), Some(e.to_string())),
    };
    i18n::set_lang(Lang::resolve(config.language));

    let mtm = objc2::MainThreadMarker::new().ok_or("setup must run on the main thread")?;
    let platform = Rc::new(MacPlatform::new(mtm)?);
    let engine = Engine::new(platform, config, labels())?;
    ENGINE.with(|e| *e.borrow_mut() = Some(engine.clone()));
    engine.set_listener(Rc::new(on_engine_event));
    engine.watch_config_file(path);

    let status = engine.status();
    tracing::info!(
        version = %app.package_info().version,
        language = i18n::lang().tag(),
        accessibility = status.accessibility,
        "started"
    );
    LAST_ACCESSIBILITY.with(|c| c.set(Some(status.accessibility)));
    tray::create(&handle, &status)?;
    sync_autostart(&handle, &engine.config());
    schedule_accessibility_poll();

    crate::updater::announce_if_updated(&handle);
    crate::updater::schedule_automatic(crate::updater::FIRST_AUTO_CHECK);

    if let Some(error) = load_error {
        tracing::error!("config not loaded, using the defaults: {error}");
        notify(
            &handle,
            &t("notify-config-error-title"),
            &t("notify-config-error-body"),
        );
    }
    if let Some(screen) = startup_screen(onboarded(), status.accessibility) {
        open_settings(&handle, screen.as_deref());
    }
    Ok(())
}

fn on_engine_event(event: EngineEvent) {
    let Some(app) = APP.get() else { return };
    match event {
        EngineEvent::Decision(d) => {
            let dto = DecisionDto::from(&d);
            // Content-free: app and rule names, outcome, sizes, timings.
            if d.reads == 0 || d.restored.is_some() {
                tracing::info!(
                    id = dto.id,
                    app = dto.app.as_deref().unwrap_or("-"),
                    rule = dto.rule.as_deref().unwrap_or("-"),
                    outcome = dto.outcome,
                    detail = dto.detail.as_deref().unwrap_or("-"),
                    score = dto.score,
                    input_chars = dto.input_chars,
                    output_bytes = dto.output_bytes,
                    total_ms = dto.total_ms,
                    reads = dto.reads,
                    restored = dto.restored,
                    "paste"
                );
            }
            let _ = app.emit("colai://decision", dto);
        }
        EngineEvent::StatusChanged(status) => {
            LAST_ACCESSIBILITY.with(|c| c.set(Some(status.accessibility)));
            tray::update(app, &status);
            let _ = app.emit("colai://status", StatusDto::from(&status));
        }
        EngineEvent::ConfigReloaded => {
            let Ok(engine) = engine() else { return };
            let config = engine.config();
            apply_language(app, &engine, &config);
            sync_autostart(app, &config);
            SHORTCUT_ERRORS.with(|s| s.borrow_mut().clear());
            let _ = app.emit("colai://config", &config);
        }
        EngineEvent::ConfigError(message) => {
            tracing::warn!("config change rejected: {message}");
            let _ = app.emit("colai://config-error", &message);
            notify(
                app,
                &t("notify-config-error-title"),
                &t("notify-config-error-body"),
            );
        }
        EngineEvent::Converted {
            rule, notify: true, ..
        } => {
            let undo = engine()
                .ok()
                .map(|e| shortcut_label(&e.config().shortcuts.undo_last))
                .unwrap_or_default();
            let body = if undo.is_empty() {
                t_args("notify-converted-body-no-undo", &[("rule", rule)])
            } else {
                t_args("notify-converted-body", &[("rule", rule), ("undo", undo)])
            };
            notify(app, &t("notify-converted-title"), &body);
        }
        EngineEvent::ShortcutError { shortcut, error } => {
            let key = format!("{shortcut}\u{0}{error}");
            if !SHORTCUT_ERRORS.with(|s| s.borrow_mut().insert(key)) {
                return; // already told the user
            }
            tracing::warn!("shortcut {shortcut} unavailable: {error}");
            let label = match shortcut {
                "paste" => "⌘V".to_owned(),
                name => engine()
                    .ok()
                    .map(|e| {
                        let config = e.config();
                        let s = &config.shortcuts;
                        let value = match name {
                            "paste_raw" => &s.paste_raw,
                            "undo_last" => &s.undo_last,
                            _ => &s.toggle_pause,
                        };
                        shortcut_label(value)
                    })
                    .unwrap_or_else(|| name.to_owned()),
            };
            notify(
                app,
                &t("notify-shortcut-error-title"),
                &t_args("notify-shortcut-error-body", &[("shortcut", label)]),
            );
        }
        EngineEvent::Converted { .. } | EngineEvent::Undone => {}
    }
}

/// `CmdOrCtrl+Alt+Z` → `⌥⌘Z`; empty stays empty.
fn shortcut_label(value: &str) -> String {
    if value.is_empty() {
        return String::new();
    }
    value
        .parse::<Accelerator>()
        .map_or_else(|_| value.to_owned(), |a| a.to_string())
}

fn apply_language(app: &AppHandle, engine: &Engine<MacPlatform>, config: &Config) {
    let lang = Lang::resolve(config.language);
    if lang == i18n::lang() {
        return;
    }
    i18n::set_lang(lang);
    engine.set_labels(labels());
    tray::relocalize(app, &engine.status());
    if let Some(w) = app.get_webview_window(SETTINGS) {
        let _ = w.set_title(&t("app-name"));
    }
}

pub fn notify(app: &AppHandle, title: &str, body: &str) {
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        tracing::warn!("could not show a notification: {e}");
    }
}

/// Mirrors `launch_at_login` into a LaunchAgent. Skipped in debug builds, which would
/// register `target/debug/colai` to start at login.
/// Which screen to show at start, if any (`Some(None)`: the default one). Opening
/// Colaí by hand always shows the window, so it never seems not to start; only the
/// login item and the restart after an update stay in the menu bar, unless something
/// needs the user.
fn startup_screen(onboarded: bool, accessibility: bool) -> Option<Option<String>> {
    if !onboarded {
        return Some(Some("onboarding".into()));
    }
    if !accessibility {
        return Some(Some("permissions".into()));
    }
    if let Ok(screen) = std::env::var("COLAI_OPEN") {
        // For screenshots and manual tests: `COLAI_OPEN=diagnostics`.
        return Some(Some(screen));
    }
    let quiet = std::env::args().any(|a| a == AUTOSTART_ARG || a == "--after-update");
    (!quiet).then_some(None)
}

fn sync_autostart(app: &AppHandle, config: &Config) {
    if cfg!(debug_assertions) {
        return;
    }
    use tauri_plugin_autostart::ManagerExt;
    let launcher = app.autolaunch();
    // enable() rewrites the login item, so one made by an older version gets the
    // current path and arguments.
    let result = match launcher.is_enabled() {
        _ if config.launch_at_login => launcher.enable(),
        Ok(true) => launcher.disable(),
        Ok(false) => Ok(()),
        Err(e) => Err(e),
    };
    if let Err(e) = result {
        tracing::warn!("launch at login: {e}");
    }
}

/// Picks up an Accessibility grant (or revocation) without a restart.
fn schedule_accessibility_poll() {
    let Ok(e) = engine() else { return };
    e.platform().schedule(
        ACCESSIBILITY_POLL,
        Box::new(|| {
            if let Ok(engine) = engine() {
                let now = engine.platform().permissions().accessibility;
                if LAST_ACCESSIBILITY.with(|c| c.get()) != Some(now) {
                    LAST_ACCESSIBILITY.with(|c| c.set(Some(now)));
                    engine.refresh();
                }
            }
            schedule_accessibility_poll();
        }),
    );
}

/// Shows the settings window (creating it if needed) on `screen`.
pub fn open_settings(app: &AppHandle, screen: Option<&str>) {
    // A regular app while the window is open: Dock icon, ⌘Tab, Edit menu shortcuts.
    let _ = app.set_activation_policy(ActivationPolicy::Regular);
    if let Some(w) = app.get_webview_window(SETTINGS) {
        if let Some(screen) = screen {
            let _ = w.emit("colai://navigate", screen);
        }
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    } else {
        let url = WebviewUrl::App(format!("index.html#{}", screen.unwrap_or("")).into());
        let built = WebviewWindowBuilder::new(app, SETTINGS, url)
            .title(t("app-name"))
            .inner_size(780.0, 560.0)
            .min_inner_size(680.0, 460.0)
            .center()
            .focused(true)
            .build();
        match built {
            Ok(w) => {
                w.on_window_event(|event| {
                    if let WindowEvent::Destroyed = event
                        && let Some(app) = APP.get()
                    {
                        let _ = app.set_activation_policy(ActivationPolicy::Accessory);
                    }
                });
                let _ = w.set_focus();
            }
            Err(e) => tracing::error!("could not open the settings window: {e}"),
        }
    }
    activate();
}

fn activate() {
    if let Some(mtm) = objc2::MainThreadMarker::new() {
        #[allow(deprecated)]
        objc2_app_kit::NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
    }
}
