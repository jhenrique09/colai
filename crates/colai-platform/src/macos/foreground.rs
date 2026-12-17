//! Frontmost app (NSWorkspace, no permission) and focused window title (Accessibility).
//!
//! On every app switch an `AXObserver` is attached to the new app for focused-window,
//! main-window and title changes, so switching browser tabs (WhatsApp Web ↔ another
//! site) updates the title right away. The title is never logged.

use std::ffi::c_void;

use objc2::rc::Retained;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::NSString;

use super::{ax_trusted, emit, ffi, shared, with_state};
use crate::{ForegroundInfo, PlatformEvent, normalize_label};

const NOTIFICATIONS: [&str; 3] = [
    "AXFocusedWindowChanged",
    "AXMainWindowChanged",
    "AXTitleChanged",
];

/// AX observer attached to the frontmost app.
pub(crate) struct AxWatch {
    pid: i32,
    observer: ffi::AXObserverRef,
    app: ffi::AXUIElementRef,
    source: ffi::CFRunLoopSourceRef,
}

impl AxWatch {
    fn attach(pid: i32) -> Option<AxWatch> {
        unsafe {
            let mut observer: ffi::AXObserverRef = std::ptr::null();
            if ffi::AXObserverCreate(pid, ax_callback, &mut observer) != ffi::kAXErrorSuccess
                || observer.is_null()
            {
                return None;
            }
            let app = ffi::AXUIElementCreateApplication(pid);
            if app.is_null() {
                ffi::CFRelease(observer);
                return None;
            }
            for name in NOTIFICATIONS {
                let name = NSString::from_str(name);
                // Fails for apps still launching or without AX support; the title is then
                // only refreshed on app switches, which is still correct for most apps.
                let _ = ffi::AXObserverAddNotification(
                    observer,
                    app,
                    Retained::as_ptr(&name) as ffi::CFStringRef,
                    std::ptr::null_mut(),
                );
            }
            let source = ffi::AXObserverGetRunLoopSource(observer);
            if !source.is_null() {
                ffi::CFRunLoopAddSource(
                    ffi::CFRunLoopGetMain(),
                    source,
                    ffi::kCFRunLoopCommonModes,
                );
            }
            Some(AxWatch {
                pid,
                observer,
                app,
                source,
            })
        }
    }

    pub(crate) fn detach(self) {
        unsafe {
            if !self.source.is_null() {
                ffi::CFRunLoopRemoveSource(
                    ffi::CFRunLoopGetMain(),
                    self.source,
                    ffi::kCFRunLoopCommonModes,
                );
            }
            ffi::CFRelease(self.app);
            ffi::CFRelease(self.observer);
        }
    }
}

extern "C" fn ax_callback(
    _observer: ffi::AXObserverRef,
    _element: ffi::AXUIElementRef,
    _notification: ffi::CFStringRef,
    _refcon: *mut c_void,
) {
    // Whatever changed, re-read the focused window title of the frontmost app.
    refresh(true);
}

/// Called on `NSWorkspaceDidActivateApplicationNotification`.
pub(crate) fn on_activation() {
    refresh(true);
}

/// Re-reads the frontmost app and its window title, (re)attaches the AX observer when the
/// app changed and emits [`PlatformEvent::Foreground`] if anything differs.
pub(crate) fn refresh(notify: bool) {
    if shared().is_none() {
        return;
    }
    let Some(app) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
        return;
    };
    let pid = app.processIdentifier();
    let trusted = ax_trusted(false);
    let info = ForegroundInfo {
        bundle_id: app.bundleIdentifier().map(|s| s.to_string()),
        name: app.localizedName().map(|s| normalize_label(&s.to_string())),
        pid,
        title: if trusted {
            focused_window_title(pid).map(|t| normalize_label(&t))
        } else {
            None
        },
    };

    let changed = with_state(|s| {
        let watching = s.ax.as_ref().map(|w| w.pid);
        if trusted && watching != Some(pid) {
            if let Some(old) = s.ax.take() {
                old.detach();
            }
            s.ax = AxWatch::attach(pid);
        } else if !trusted && let Some(old) = s.ax.take() {
            old.detach();
        }
        if s.foreground.as_ref() == Some(&info) {
            false
        } else {
            s.foreground = Some(info.clone());
            true
        }
    })
    .unwrap_or(false);

    if changed && notify {
        emit(PlatformEvent::Foreground(info));
    }
}

/// Title of the focused window of `pid` (needs Accessibility).
fn focused_window_title(pid: i32) -> Option<String> {
    unsafe {
        let app = ffi::AXUIElementCreateApplication(pid);
        if app.is_null() {
            return None;
        }
        let window = copy_attribute(app, "AXFocusedWindow");
        ffi::CFRelease(app);
        let window = window?;
        let title = copy_attribute(window, "AXTitle");
        ffi::CFRelease(window);
        let title = title?;
        let result = if ffi::CFGetTypeID(title) == ffi::CFStringGetTypeID() {
            let s: &NSString = &*(title as *const NSString);
            Some(s.to_string())
        } else {
            None
        };
        ffi::CFRelease(title);
        result.filter(|t| !t.is_empty())
    }
}

/// `AXUIElementCopyAttributeValue`; the caller releases the result.
unsafe fn copy_attribute(element: ffi::AXUIElementRef, name: &str) -> Option<ffi::CFTypeRef> {
    let attr = NSString::from_str(name);
    let mut value: ffi::CFTypeRef = std::ptr::null();
    let err = unsafe {
        ffi::AXUIElementCopyAttributeValue(
            element,
            Retained::as_ptr(&attr) as ffi::CFStringRef,
            &mut value,
        )
    };
    (err == ffi::kAXErrorSuccess && !value.is_null()).then_some(value)
}
