//! Global shortcuts via Carbon `RegisterEventHotKey`.
//!
//! No permission is needed and nothing observes the keyboard as a whole: the OS only
//! tells us about the exact combinations we registered. ⌘V is registered only while a
//! monitored app is in front (the engine decides) and is suspended around the synthetic
//! ⌘V we post, so it isn't intercepted again.

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

use super::{emit, ffi, keyboard, with_state};
use crate::{Accelerator, Error, HotkeyId, PlatformEvent};

const SIGNATURE: u32 = u32::from_be_bytes(*b"CLAI");
const PASTE: Accelerator = Accelerator::cmd('v');

#[derive(Default)]
pub(crate) struct Hotkeys {
    registered: BTreeMap<HotkeyId, (Accelerator, ffi::EventHotKeyRef)>,
    pub(crate) paste_wanted: bool,
    paste_suspended: bool,
}

/// The Carbon handler is process-wide and is installed once.
pub(crate) fn install_handler() -> Result<(), Error> {
    static INSTALLED: AtomicBool = AtomicBool::new(false);
    if INSTALLED.load(Ordering::Acquire) {
        return Ok(());
    }
    let spec = ffi::EventTypeSpec {
        event_class: ffi::kEventClassKeyboard,
        event_kind: ffi::kEventHotKeyPressed,
    };
    let status = unsafe {
        ffi::InstallEventHandler(
            ffi::GetApplicationEventTarget(),
            handler,
            1,
            &spec,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if status != ffi::noErr {
        return Err(Error::Os(status));
    }
    INSTALLED.store(true, Ordering::Release);
    Ok(())
}

extern "C" fn handler(
    _call: ffi::EventHandlerCallRef,
    event: ffi::EventRef,
    _user: *mut c_void,
) -> ffi::OSStatus {
    let mut id = ffi::EventHotKeyID::default();
    let status = unsafe {
        ffi::GetEventParameter(
            event,
            ffi::kEventParamDirectObject,
            ffi::typeEventHotKeyID,
            std::ptr::null_mut(),
            std::mem::size_of::<ffi::EventHotKeyID>(),
            std::ptr::null_mut(),
            (&raw mut id).cast(),
        )
    };
    if status != ffi::noErr || id.signature != SIGNATURE {
        return ffi::eventNotHandledErr;
    }
    emit(PlatformEvent::Hotkey(HotkeyId(id.id)));
    ffi::noErr
}

fn carbon_modifiers(a: &Accelerator) -> u32 {
    let mut m = 0;
    if a.cmd {
        m |= ffi::cmdKey;
    }
    if a.ctrl {
        m |= ffi::controlKey;
    }
    if a.alt {
        m |= ffi::optionKey;
    }
    if a.shift {
        m |= ffi::shiftKey;
    }
    m
}

fn keycode(key: char) -> Result<u16, Error> {
    keyboard::keycode_for_char(key)
        .or(match key {
            'v' => Some(ffi::kVK_ANSI_V),
            'z' => Some(ffi::kVK_ANSI_Z),
            _ => None,
        })
        .ok_or(Error::KeyNotInLayout(key))
}

fn do_register(hk: &mut Hotkeys, id: HotkeyId, acc: Accelerator) -> Result<(), Error> {
    do_unregister(hk, id);
    let code = keycode(acc.key)?;
    let mut out: ffi::EventHotKeyRef = std::ptr::null_mut();
    let status = unsafe {
        ffi::RegisterEventHotKey(
            u32::from(code),
            carbon_modifiers(&acc),
            ffi::EventHotKeyID {
                signature: SIGNATURE,
                id: id.0,
            },
            ffi::GetApplicationEventTarget(),
            0,
            &mut out,
        )
    };
    match status {
        ffi::noErr => {
            hk.registered.insert(id, (acc, out));
            Ok(())
        }
        ffi::eventHotKeyExistsErr => Err(Error::HotkeyTaken(acc)),
        other => Err(Error::Os(other)),
    }
}

fn do_unregister(hk: &mut Hotkeys, id: HotkeyId) {
    if let Some((_, r)) = hk.registered.remove(&id) {
        unsafe { ffi::UnregisterEventHotKey(r) };
    }
}

pub(crate) fn register(id: HotkeyId, acc: Accelerator) -> Result<(), Error> {
    with_state(|s| do_register(&mut s.hotkeys, id, acc)).unwrap_or(Err(Error::NotMainThread))
}

pub(crate) fn unregister(id: HotkeyId) {
    with_state(|s| do_unregister(&mut s.hotkeys, id));
}

pub(crate) fn set_paste_wanted(on: bool) -> Result<(), Error> {
    with_state(|s| {
        let hk = &mut s.hotkeys;
        hk.paste_wanted = on;
        if hk.paste_suspended {
            return Ok(()); // applied by resume_paste
        }
        match (on, hk.registered.contains_key(&HotkeyId::PASTE)) {
            (true, false) => do_register(hk, HotkeyId::PASTE, PASTE),
            (false, true) => {
                do_unregister(hk, HotkeyId::PASTE);
                Ok(())
            }
            _ => Ok(()),
        }
    })
    .unwrap_or(Err(Error::NotMainThread))
}

pub(crate) fn suspend_paste() {
    with_state(|s| {
        s.hotkeys.paste_suspended = true;
        do_unregister(&mut s.hotkeys, HotkeyId::PASTE);
    });
}

pub(crate) fn resume_paste() {
    with_state(|s| {
        let hk = &mut s.hotkeys;
        hk.paste_suspended = false;
        if hk.paste_wanted {
            // Can only fail if another app grabbed ⌘V in these 30 ms; the next
            // set_paste_intercept(true) retries.
            let _ = do_register(hk, HotkeyId::PASTE, PASTE);
        }
    });
}

/// Re-registers everything with the keycodes of the current layout.
pub(crate) fn reregister_all() {
    with_state(|s| {
        let current: Vec<(HotkeyId, Accelerator)> = s
            .hotkeys
            .registered
            .iter()
            .map(|(id, (acc, _))| (*id, *acc))
            .collect();
        for (id, acc) in current {
            let _ = do_register(&mut s.hotkeys, id, acc);
        }
    });
}

pub(crate) fn unregister_everything() {
    with_state(|s| {
        let ids: Vec<HotkeyId> = s.hotkeys.registered.keys().copied().collect();
        for id in ids {
            do_unregister(&mut s.hotkeys, id);
        }
        s.hotkeys.paste_wanted = false;
    });
}
