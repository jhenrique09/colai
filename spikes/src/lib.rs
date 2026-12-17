//! Código compartilhado pelos spikes da Fase 0: FFI mínimo (Carbon, CoreGraphics,
//! Accessibility, CoreFoundation, libdispatch), log com horário e helpers.
//!
//! Regra dos spikes: nunca logar conteúdo do clipboard, só tamanhos e tipos.

pub mod ffi;

use std::ffi::c_void;

use objc2::rc::Retained;
use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_foundation::{NSDictionary, NSNumber, NSString};

/// Horário local `HH:MM:SS.mmm`.
pub fn timestamp() -> String {
    unsafe {
        let mut tv: libc::timeval = std::mem::zeroed();
        libc::gettimeofday(&mut tv, std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        let secs = tv.tv_sec;
        libc::localtime_r(&secs, &mut tm);
        format!(
            "{:02}:{:02}:{:02}.{:03}",
            tm.tm_hour,
            tm.tm_min,
            tm.tm_sec,
            tv.tv_usec / 1000
        )
    }
}

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => {
        println!("{} {}", $crate::timestamp(), format!($($arg)*))
    };
}

/// Agenda `f` na main queue depois de `ms` milissegundos.
pub fn after_ms<F: FnOnce() + 'static>(ms: u64, f: F) {
    extern "C" fn trampoline(ctx: *mut c_void) {
        let f = unsafe { Box::from_raw(ctx as *mut Box<dyn FnOnce()>) };
        f();
    }
    let boxed: Box<Box<dyn FnOnce()>> = Box::new(Box::new(f));
    unsafe {
        let when = ffi::dispatch_time(ffi::DISPATCH_TIME_NOW, (ms as i64) * 1_000_000);
        ffi::dispatch_after_f(
            when,
            ffi::main_queue(),
            Box::into_raw(boxed) as *mut c_void,
            trampoline,
        );
    }
}

/// Verifica a permissão de Acessibilidade; com `prompt`, o macOS mostra o pedido.
pub fn ax_trusted(prompt: bool) -> bool {
    unsafe {
        let key: &NSString = &*(ffi::kAXTrustedCheckOptionPrompt as *const NSString);
        let value = NSNumber::new_bool(prompt);
        let dict = NSDictionary::<NSString, NSNumber>::from_slices(&[key], &[&*value]);
        let ptr = Retained::as_ptr(&dict) as ffi::CFDictionaryRef;
        ffi::AXIsProcessTrustedWithOptions(ptr) != 0
    }
}

pub fn secure_input_enabled() -> bool {
    unsafe { ffi::IsSecureEventInputEnabled() != 0 }
}

/// Informações do app em foco.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppInfo {
    pub bundle_id: Option<String>,
    pub name: Option<String>,
    pub pid: i32,
}

impl AppInfo {
    pub fn from_running(app: &NSRunningApplication) -> Self {
        AppInfo {
            bundle_id: app.bundleIdentifier().map(|s| s.to_string()),
            name: app.localizedName().map(|s| s.to_string()),
            pid: app.processIdentifier(),
        }
    }

    pub fn bundle(&self) -> &str {
        self.bundle_id.as_deref().unwrap_or("?")
    }
}

pub fn frontmost_app() -> Option<AppInfo> {
    let ws = NSWorkspace::sharedWorkspace();
    ws.frontmostApplication().map(|a| AppInfo::from_running(&a))
}

/// Título da janela em foco de `pid` via AX (precisa de Acessibilidade).
pub fn focused_window_title(pid: i32) -> Result<Option<String>, i32> {
    unsafe {
        let app = ffi::AXUIElementCreateApplication(pid);
        if app.is_null() {
            return Err(-1);
        }
        let attr_window = NSString::from_str("AXFocusedWindow");
        let mut window: ffi::CFTypeRef = std::ptr::null();
        let err = ffi::AXUIElementCopyAttributeValue(
            app,
            Retained::as_ptr(&attr_window) as ffi::CFStringRef,
            &mut window,
        );
        ffi::CFRelease(app);
        if err != 0 || window.is_null() {
            return Err(err);
        }
        let attr_title = NSString::from_str("AXTitle");
        let mut title: ffi::CFTypeRef = std::ptr::null();
        let err = ffi::AXUIElementCopyAttributeValue(
            window,
            Retained::as_ptr(&attr_title) as ffi::CFStringRef,
            &mut title,
        );
        ffi::CFRelease(window);
        if err != 0 || title.is_null() {
            return if err == 0 { Ok(None) } else { Err(err) };
        }
        let result = if ffi::CFGetTypeID(title) == ffi::CFStringGetTypeID() {
            let s: &NSString = &*(title as *const NSString);
            Some(s.to_string())
        } else {
            None
        };
        ffi::CFRelease(title);
        Ok(result)
    }
}

/// Keycode que produz `target` no layout de teclado atual (via `UCKeyTranslate`).
/// Retorna `None` se o layout não tiver dados Unicode ou o caractere não existir.
pub fn keycode_for_char(target: char) -> Option<u16> {
    unsafe {
        let source = ffi::TISCopyCurrentKeyboardLayoutInputSource();
        if source.is_null() {
            return None;
        }
        let data =
            ffi::TISGetInputSourceProperty(source, ffi::kTISPropertyUnicodeKeyLayoutData);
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

/// Posta ⌘+`keycode` (down + up) no HID event tap.
pub fn post_cmd_key(keycode: u16) {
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

/// Parser de CLI mínimo: `--flag` e `--opt valor`.
pub struct Args {
    args: Vec<String>,
}

impl Args {
    pub fn from_env() -> Self {
        Args {
            args: std::env::args().skip(1).collect(),
        }
    }

    pub fn flag(&self, name: &str) -> bool {
        self.args.iter().any(|a| a == name)
    }

    pub fn value(&self, name: &str) -> Option<String> {
        let pos = self.args.iter().position(|a| a == name)?;
        self.args.get(pos + 1).cloned()
    }

    pub fn parse<T: std::str::FromStr>(&self, name: &str, default: T) -> T {
        match self.value(name) {
            Some(v) => v.parse().unwrap_or_else(|_| {
                eprintln!("valor inválido para {name}: {v}");
                std::process::exit(2);
            }),
            None => default,
        }
    }
}
