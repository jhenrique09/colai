//! macOS backend: AppKit + Carbon hotkeys + Accessibility + CoreGraphics.
//!
//! Every callback the OS makes (Carbon hotkey handler, AX observer, pasteboard data
//! provider, notifications, timers) arrives on the main thread and reaches the single
//! [`MacPlatform`] instance through a thread-local. Internal state is never borrowed while
//! the engine's event handler runs, so the handler can call back into the platform.

mod apps;
mod ffi;
mod foreground;
mod hotkey;
mod keyboard;
mod pasteboard;

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{
    MainThreadMarker, NSDictionary, NSDistributedNotificationCenter, NSNotification, NSNumber,
    NSOperationQueue, NSString, NSURL,
};

use crate::{
    Accelerator, AppInfo, ClipPeek, ClipSnapshot, Error, EventHandler, ForegroundInfo, HotkeyId,
    Output, Permissions, Platform, PlatformEvent, RestoreOutcome,
};

/// How long the paste shortcut stays unregistered after posting the synthetic ⌘V.
/// The spike showed 30 ms is enough even for bursts of ⌘V ~150 ms apart.
const REREGISTER_DELAY: Duration = Duration::from_millis(30);

const ACCESSIBILITY_SETTINGS_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";

pub(crate) struct Shared {
    state: RefCell<State>,
    handler: RefCell<Option<EventHandler>>,
}

pub(crate) struct State {
    pub(crate) foreground: Option<ForegroundInfo>,
    pub(crate) hotkeys: hotkey::Hotkeys,
    pub(crate) clip: pasteboard::ClipState,
    pub(crate) ax: Option<foreground::AxWatch>,
}

thread_local! {
    static SHARED: RefCell<Option<Rc<Shared>>> = const { RefCell::new(None) };
}

pub(crate) fn shared() -> Option<Rc<Shared>> {
    SHARED.with(|s| s.borrow().clone())
}

/// Runs `f` with the platform state, if the platform exists.
pub(crate) fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    let shared = shared()?;
    let mut state = shared.state.borrow_mut();
    Some(f(&mut state))
}

/// Delivers an event to the engine. Must not be called while the state is borrowed.
pub(crate) fn emit(event: PlatformEvent) {
    let handler = shared().and_then(|s| s.handler.borrow().clone());
    if let Some(handler) = handler {
        handler(event);
    }
}

/// Schedules `f` on the main queue after `delay`.
pub(crate) fn after(delay: Duration, f: Box<dyn FnOnce()>) {
    extern "C" fn trampoline(ctx: *mut c_void) {
        let f = unsafe { Box::from_raw(ctx as *mut Box<dyn FnOnce()>) };
        f();
    }
    let boxed: Box<Box<dyn FnOnce()>> = Box::new(f);
    let nanos = i64::try_from(delay.as_nanos()).unwrap_or(i64::MAX);
    unsafe {
        let when = ffi::dispatch_time(ffi::DISPATCH_TIME_NOW, nanos);
        ffi::dispatch_after_f(
            when,
            ffi::main_queue(),
            Box::into_raw(boxed) as *mut c_void,
            trampoline,
        );
    }
}

pub(crate) fn ax_trusted(prompt: bool) -> bool {
    unsafe {
        let key: &NSString = &*(ffi::kAXTrustedCheckOptionPrompt as *const NSString);
        let value = NSNumber::new_bool(prompt);
        let dict = NSDictionary::<NSString, NSNumber>::from_slices(&[key], &[&*value]);
        ffi::AXIsProcessTrustedWithOptions(Retained::as_ptr(&dict) as ffi::CFDictionaryRef) != 0
    }
}

/// The macOS [`Platform`]. Create it once, on the main thread, after `NSApplication`
/// exists (Tauri: in `setup`). Dropping it releases every hotkey and observer.
pub struct MacPlatform {
    shared: Rc<Shared>,
    _mtm: MainThreadMarker,
    workspace_observers: Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
    distributed_observers: Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
}

impl MacPlatform {
    pub fn new(mtm: MainThreadMarker) -> Result<Self, Error> {
        if shared().is_some() {
            return Err(Error::AlreadyCreated);
        }
        hotkey::install_handler()?;
        let shared = Rc::new(Shared {
            state: RefCell::new(State {
                foreground: None,
                hotkeys: hotkey::Hotkeys::default(),
                clip: pasteboard::ClipState::default(),
                ax: None,
            }),
            handler: RefCell::new(None),
        });
        SHARED.with(|s| *s.borrow_mut() = Some(shared.clone()));

        // Frontmost app changes (no permission needed).
        let workspace_center = NSWorkspace::sharedWorkspace().notificationCenter();
        let block = RcBlock::new(|_: NonNull<NSNotification>| foreground::on_activation());
        let workspace_observers = vec![unsafe {
            workspace_center.addObserverForName_object_queue_usingBlock(
                Some(objc2_app_kit::NSWorkspaceDidActivateApplicationNotification),
                None,
                Some(&NSOperationQueue::mainQueue()),
                &block,
            )
        }];

        // Keyboard layout changes: the key that types "v" may move (Dvorak, etc.).
        let distributed = NSDistributedNotificationCenter::defaultCenter();
        let name =
            NSString::from_str("com.apple.Carbon.TISNotifySelectedKeyboardInputSourceChanged");
        let block = RcBlock::new(|_: NonNull<NSNotification>| {
            hotkey::reregister_all();
            emit(PlatformEvent::KeyboardLayoutChanged);
        });
        let distributed_observers = vec![unsafe {
            distributed.addObserverForName_object_queue_usingBlock(
                Some(&name),
                None,
                Some(&NSOperationQueue::mainQueue()),
                &block,
            )
        }];

        foreground::refresh(false);
        Ok(MacPlatform {
            shared,
            _mtm: mtm,
            workspace_observers,
            distributed_observers,
        })
    }
}

impl Drop for MacPlatform {
    fn drop(&mut self) {
        let workspace_center = NSWorkspace::sharedWorkspace().notificationCenter();
        let distributed = NSDistributedNotificationCenter::defaultCenter();
        for token in self.workspace_observers.drain(..) {
            let token: &AnyObject = token.as_ref();
            unsafe { workspace_center.removeObserver(token) };
        }
        for token in self.distributed_observers.drain(..) {
            let token: &AnyObject = token.as_ref();
            unsafe { distributed.removeObserver(token) };
        }
        hotkey::unregister_everything();
        if let Some(ax) = self.shared.state.borrow_mut().ax.take() {
            ax.detach();
        }
        SHARED.with(|s| *s.borrow_mut() = None);
    }
}

impl Platform for MacPlatform {
    fn set_event_handler(&self, handler: EventHandler) {
        *self.shared.handler.borrow_mut() = Some(handler);
    }

    fn foreground(&self) -> Option<ForegroundInfo> {
        self.shared.state.borrow().foreground.clone()
    }

    fn set_paste_intercept(&self, on: bool) -> Result<(), Error> {
        hotkey::set_paste_wanted(on)
    }

    fn paste_intercept_wanted(&self) -> bool {
        self.shared.state.borrow().hotkeys.paste_wanted
    }

    fn register_hotkey(&self, id: HotkeyId, accelerator: Accelerator) -> Result<(), Error> {
        hotkey::register(id, accelerator)
    }

    fn unregister_hotkey(&self, id: HotkeyId) {
        hotkey::unregister(id);
    }

    fn clipboard_peek(&self) -> ClipPeek {
        pasteboard::peek()
    }

    fn clipboard_snapshot(&self) -> ClipSnapshot {
        pasteboard::snapshot()
    }

    fn clipboard_write_lazy(&self, out: &Output) -> i64 {
        pasteboard::write_lazy(out)
    }

    fn clipboard_restore(&self, snapshot: &ClipSnapshot, guard: i64) -> RestoreOutcome {
        pasteboard::restore(snapshot, guard)
    }

    fn clipboard_change_count(&self) -> i64 {
        pasteboard::change_count()
    }

    fn post_paste(&self) {
        hotkey::suspend_paste();
        keyboard::post_cmd_key(keyboard::keycode_or('v', ffi::kVK_ANSI_V));
        after(REREGISTER_DELAY, Box::new(hotkey::resume_paste));
    }

    fn post_undo(&self) {
        keyboard::post_cmd_key(keyboard::keycode_or('z', ffi::kVK_ANSI_Z));
    }

    fn running_apps(&self, with_icons: bool) -> Vec<AppInfo> {
        apps::running(with_icons)
    }

    fn permissions(&self) -> Permissions {
        Permissions {
            accessibility: ax_trusted(false),
        }
    }

    fn request_accessibility(&self) -> bool {
        ax_trusted(true)
    }

    fn open_accessibility_settings(&self) {
        if let Some(url) = NSURL::URLWithString(&NSString::from_str(ACCESSIBILITY_SETTINGS_URL)) {
            NSWorkspace::sharedWorkspace().openURL(&url);
        }
    }

    fn secure_input_active(&self) -> bool {
        unsafe { ffi::IsSecureEventInputEnabled() != 0 }
    }

    fn schedule(&self, delay: Duration, task: Box<dyn FnOnce()>) {
        after(delay, task);
    }
}
