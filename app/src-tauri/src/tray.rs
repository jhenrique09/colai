//! The menu bar icon and its menu.

use std::cell::{Cell, RefCell};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use colai_engine::{PauseState, Status};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Wry};

use crate::i18n::{t, t_args};
use crate::shell;
use crate::updater::UpdateState;

const TRAY_ID: &str = "colai";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IconKind {
    Active,
    Paused,
    Attention,
}

impl IconKind {
    fn of(status: &Status) -> IconKind {
        if !status.accessibility {
            IconKind::Attention
        } else if status.pause == PauseState::Active {
            IconKind::Active
        } else {
            IconKind::Paused
        }
    }

    fn image(self) -> Image<'static> {
        let bytes: &'static [u8] = match self {
            IconKind::Active => include_bytes!("../tray/active.png"),
            IconKind::Paused => include_bytes!("../tray/paused.png"),
            IconKind::Attention => include_bytes!("../tray/attention.png"),
        };
        Image::from_bytes(bytes).expect("bundled tray icons are valid PNGs")
    }
}

struct Items {
    status: MenuItem<Wry>,
    pause_15: MenuItem<Wry>,
    pause_60: MenuItem<Wry>,
    pause_forever: MenuItem<Wry>,
    resume: MenuItem<Wry>,
    update: MenuItem<Wry>,
}

thread_local! {
    static ITEMS: RefCell<Option<Items>> = const { RefCell::new(None) };
    static ICON: Cell<Option<IconKind>> = const { Cell::new(None) };
}

pub fn create(app: &AppHandle, status: &Status) -> tauri::Result<()> {
    let menu = build_menu(app)?;
    let kind = IconKind::of(status);
    TrayIconBuilder::with_id(TRAY_ID)
        .icon_templated(kind.image())
        .tooltip(t("app-name"))
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| on_menu(app, event.id().as_ref()))
        .build(app)?;
    ICON.with(|c| c.set(Some(kind)));
    update(app, status);
    Ok(())
}

/// Rebuilds the menu in the current language.
pub fn relocalize(app: &AppHandle, status: &Status) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    match build_menu(app) {
        Ok(menu) => {
            let _ = tray.set_menu(Some(menu));
            let _ = tray.set_tooltip(Some(t("app-name")));
        }
        Err(e) => tracing::error!("could not rebuild the menu: {e}"),
    }
    update(app, status);
    set_update(app, &crate::updater::state());
}

/// The update line: "Check for updates", "Update to 0.2.0", "Updating… 40%".
pub fn set_update(_app: &AppHandle, state: &UpdateState) {
    let (text, enabled) = match state {
        UpdateState::Checking => (t("tray-update-checking"), false),
        UpdateState::Available { version, .. } => (
            t_args("tray-update-available", &[("version", version.clone())]),
            true,
        ),
        UpdateState::Installing { fraction, .. } => (
            t_args(
                "tray-update-installing",
                &[(
                    "percent",
                    fraction.map_or(String::new(), |f| format!(" {:.0}%", f * 100.0)),
                )],
            ),
            false,
        ),
        _ => (t("tray-update-check"), true),
    };
    ITEMS.with(|items| {
        if let Some(items) = items.borrow().as_ref() {
            let _ = items.update.set_text(text);
            let _ = items.update.set_enabled(enabled);
        }
    });
}

pub fn update(app: &AppHandle, status: &Status) {
    ITEMS.with(|items| {
        let items = items.borrow();
        let Some(items) = items.as_ref() else { return };
        let active = status.pause == PauseState::Active;
        let _ = items.status.set_text(status_text(status));
        // Without the permission the status line is a shortcut to the fix.
        let _ = items.status.set_enabled(!status.accessibility);
        let _ = items.pause_15.set_enabled(active);
        let _ = items.pause_60.set_enabled(active);
        let _ = items.pause_forever.set_enabled(active);
        let _ = items.resume.set_enabled(!active);
    });
    let kind = IconKind::of(status);
    if ICON.with(|c| c.replace(Some(kind))) != Some(kind)
        && let Some(tray) = app.tray_by_id(TRAY_ID)
    {
        let _ = tray.set_icon_templated(Some(kind.image()));
    }
}

fn status_text(status: &Status) -> String {
    if !status.accessibility {
        return t("tray-status-no-permission");
    }
    match status.pause {
        PauseState::Paused => t("tray-status-paused"),
        PauseState::PausedUntil(until) => {
            t_args("tray-status-paused-until", &[("time", local_hh_mm(until))])
        }
        PauseState::Active => match &status.rule {
            Some(rule) => t_args("tray-status-active-rule", &[("rule", rule.clone())]),
            None => t("tray-status-active"),
        },
    }
}

fn local_hh_mm(at: SystemTime) -> String {
    let secs = at
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs() as libc::time_t;
    // SAFETY: localtime_r only writes into `tm`, which outlives the call.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&secs, &mut tm).is_null() {
            return String::new();
        }
        format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
    }
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let item = |id: &str, key: &str| MenuItem::with_id(app, id, t(key), true, None::<&str>);
    let status = MenuItem::with_id(app, "status", "", false, None::<&str>)?;
    let pause_15 = item("pause-15", "tray-pause-15")?;
    let pause_60 = item("pause-60", "tray-pause-60")?;
    let pause_forever = item("pause-forever", "tray-pause-indefinitely")?;
    let resume = item("resume", "tray-resume")?;
    let undo = item("undo", "tray-undo")?;
    let update = item("update", "tray-update-check")?;
    let settings = item("settings", "tray-settings")?;
    let quit = item("quit", "tray-quit")?;
    let menu = Menu::with_items(
        app,
        &[
            &status,
            &PredefinedMenuItem::separator(app)?,
            &pause_15,
            &pause_60,
            &pause_forever,
            &resume,
            &PredefinedMenuItem::separator(app)?,
            &undo,
            &PredefinedMenuItem::separator(app)?,
            &settings,
            &update,
            &quit,
        ],
    )?;
    ITEMS.with(|items| {
        *items.borrow_mut() = Some(Items {
            status,
            pause_15,
            pause_60,
            pause_forever,
            resume,
            update,
        })
    });
    Ok(menu)
}

fn on_menu(app: &AppHandle, id: &str) {
    let engine = shell::engine();
    match (id, engine) {
        ("status", _) => shell::open_settings(app, Some("permissions")),
        ("settings", _) => shell::open_settings(app, None),
        ("quit", _) => app.exit(0),
        ("update", _) => match crate::updater::state() {
            UpdateState::Available { .. } => crate::updater::install(app),
            _ => crate::updater::check(app, true),
        },
        ("pause-15", Ok(e)) => e.pause(Some(Duration::from_secs(15 * 60))),
        ("pause-60", Ok(e)) => e.pause(Some(Duration::from_secs(60 * 60))),
        ("pause-forever", Ok(e)) => e.pause(None),
        ("resume", Ok(e)) => e.resume(),
        // The menu doesn't take focus away from the app in front, so ⌘Z lands there.
        ("undo", Ok(e)) => e.undo_last(),
        _ => {}
    }
}
