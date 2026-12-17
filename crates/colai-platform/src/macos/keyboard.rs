//! Keyboard layout lookups and synthetic key events.

use std::ffi::c_void;

use super::ffi;

/// Virtual keycode that types `target` (lowercase) in the current keyboard layout, via
/// `UCKeyTranslate`. `None` if the layout has no Unicode data or no such key.
pub(crate) fn keycode_for_char(target: char) -> Option<u16> {
    unsafe {
        let source = ffi::TISCopyCurrentKeyboardLayoutInputSource();
        if source.is_null() {
            return None;
        }
        let data = ffi::TISGetInputSourceProperty(source, ffi::kTISPropertyUnicodeKeyLayoutData);
        if data.is_null() {
            ffi::CFRelease(source);
            return None;
        }
        let layout = ffi::CFDataGetBytePtr(data) as *const c_void;
        let kbd_type = ffi::LMGetKbdType() as u32;
        let mut found = None;
        for code in 0u16..128 {
            let mut dead: u32 = 0;
            let mut buf = [0u16; 4];
            let mut len: usize = 0;
            let status = ffi::UCKeyTranslate(
                layout,
                code,
                ffi::kUCKeyActionDisplay,
                0,
                kbd_type,
                ffi::kUCKeyTranslateNoDeadKeysMask,
                &mut dead,
                buf.len(),
                &mut len,
                buf.as_mut_ptr(),
            );
            if status == 0
                && len == 1
                && let Some(c) = char::from_u32(buf[0] as u32)
                && c.to_ascii_lowercase() == target
            {
                found = Some(code);
                break;
            }
        }
        ffi::CFRelease(source);
        found
    }
}

/// Like [`keycode_for_char`], falling back to the ANSI position.
pub(crate) fn keycode_or(target: char, ansi: u16) -> u16 {
    keycode_for_char(target).unwrap_or(ansi)
}

/// Posts ⌘+`keycode` (down + up) at the HID level. The flags are set explicitly, so
/// other modifiers the user may still be holding (e.g. ⌥⇧ from a "paste raw" shortcut)
/// don't leak into the event.
pub(crate) fn post_cmd_key(keycode: u16) {
    unsafe {
        let src = ffi::CGEventSourceCreate(ffi::kCGEventSourceStateHIDSystemState);
        for down in [true, false] {
            let ev = ffi::CGEventCreateKeyboardEvent(src, keycode, down);
            if ev.is_null() {
                continue;
            }
            ffi::CGEventSetFlags(ev, ffi::kCGEventFlagMaskCommand);
            ffi::CGEventPost(ffi::kCGHIDEventTap, ev);
            ffi::CFRelease(ev as ffi::CFTypeRef);
        }
        if !src.is_null() {
            ffi::CFRelease(src as ffi::CFTypeRef);
        }
    }
}
