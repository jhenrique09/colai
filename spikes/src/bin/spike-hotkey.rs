//! Spike 1: interceptar ⌘V com `RegisterEventHotKey` só enquanto um app monitorado
//! está em foco, e re-postar ⌘V com `CGEventPost`.
//!
//! Uso:
//!   spike-hotkey [--targets id1,id2] [--transform] [--rereg-delay-ms 30] [--exit-after 60]
//!
//! `--transform` troca o texto do clipboard pela versão em caixa alta antes do
//! re-post (simula a conversão). O original NÃO é restaurado neste spike.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::time::Instant;

use block2::RcBlock;
use colai_spikes::{AppInfo, Args, after_ms, ffi, log};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSPasteboard, NSPasteboardTypeString,
    NSRunningApplication, NSWorkspace, NSWorkspaceApplicationKey,
    NSWorkspaceDidActivateApplicationNotification,
};
use objc2_foundation::{MainThreadMarker, NSNotification, NSOperationQueue, NSString};

const DEFAULT_TARGETS: &str = "com.microsoft.teams2,net.whatsapp.WhatsApp,com.google.Chrome";
const HOTKEY_SIGNATURE: u32 = u32::from_be_bytes(*b"CLAI");

struct State {
    targets: Vec<String>,
    transform: bool,
    rereg_delay_ms: u64,
    keycode_v: u16,
    trusted: bool,
    hotkey: Option<ffi::EventHotKeyRef>,
    front: Option<AppInfo>,
    in_flight: bool,
    presses: u32,
    latencies_ms: Vec<f64>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| f(s.borrow_mut().as_mut().expect("state not initialized")))
}

fn register(state: &mut State) {
    if state.hotkey.is_some() {
        return;
    }
    let mut out: ffi::EventHotKeyRef = std::ptr::null_mut();
    let status = unsafe {
        ffi::RegisterEventHotKey(
            state.keycode_v as u32,
            ffi::cmdKey,
            ffi::EventHotKeyID {
                signature: HOTKEY_SIGNATURE,
                id: 1,
            },
            ffi::GetApplicationEventTarget(),
            0,
            &mut out,
        )
    };
    if status == ffi::noErr {
        state.hotkey = Some(out);
        log!("hotkey ⌘V REGISTRADA (keycode {})", state.keycode_v);
    } else {
        log!("ERRO RegisterEventHotKey: OSStatus {status}");
    }
}

fn unregister(state: &mut State) {
    if let Some(hk) = state.hotkey.take() {
        let status = unsafe { ffi::UnregisterEventHotKey(hk) };
        if status == ffi::noErr {
            log!("hotkey ⌘V desregistrada");
        } else {
            log!("ERRO UnregisterEventHotKey: OSStatus {status}");
        }
    }
}

/// Decide se a hotkey deve estar registrada para o app em foco atual.
fn update_registration(state: &mut State) {
    if state.in_flight {
        return; // o re-registro acontece no fim do ciclo de paste
    }
    let bundle = state.front.as_ref().map(|a| a.bundle().to_string());
    let matches = bundle
        .as_deref()
        .is_some_and(|b| state.targets.iter().any(|t| t == b));
    let secure = colai_spikes::secure_input_enabled();
    let want = matches && state.trusted && !secure;
    if matches && !state.trusted {
        log!("app monitorado em foco, mas sem Acessibilidade: NÃO intercepta");
    }
    if matches && secure {
        log!("app monitorado em foco, mas secure input ativo: NÃO intercepta");
    }
    if want {
        register(state);
    } else {
        unregister(state);
    }
}

fn on_front_changed(app: AppInfo) {
    with_state(|state| {
        log!(
            "app em foco: {} ({}) pid {}",
            app.bundle(),
            app.name.as_deref().unwrap_or("?"),
            app.pid
        );
        state.front = Some(app);
        update_registration(state);
    });
}

/// Simula a conversão: troca o texto do clipboard pela versão em caixa alta.
fn transform_pasteboard() {
    let start = Instant::now();
    let pb = NSPasteboard::generalPasteboard();
    let ty = unsafe { NSPasteboardTypeString };
    let Some(text) = pb.stringForType(ty) else {
        log!("transform: clipboard sem texto, nada a fazer");
        return;
    };
    let original = text.to_string();
    let upper = original.to_uppercase();
    pb.clearContents();
    let ok = pb.setString_forType(&NSString::from_str(&upper), ty);
    log!(
        "transform: {} → {} chars, ok={ok}, {:.2} ms",
        original.chars().count(),
        upper.chars().count(),
        start.elapsed().as_secs_f64() * 1000.0
    );
}

extern "C" fn hotkey_handler(
    _call: ffi::EventHandlerCallRef,
    _event: ffi::EventRef,
    _user: *mut c_void,
) -> ffi::OSStatus {
    let t0 = Instant::now();
    let (transform, keycode, delay) = with_state(|state| {
        state.presses += 1;
        if state.in_flight {
            log!("⚠️  REENTRANTE: hotkey disparou durante um ciclo em andamento");
        }
        state.in_flight = true;
        log!(
            "⌘V interceptado #{} (app {})",
            state.presses,
            state.front.as_ref().map(|a| a.bundle()).unwrap_or("?")
        );
        (state.transform, state.keycode_v, state.rereg_delay_ms)
    });

    let secure = colai_spikes::secure_input_enabled();
    if secure {
        log!("secure input ativo no momento do ⌘V: pass-through sem converter");
    } else if transform {
        transform_pasteboard();
    }

    with_state(unregister);
    colai_spikes::post_cmd_key(keycode);
    let latency = t0.elapsed().as_secs_f64() * 1000.0;
    with_state(|state| {
        state.latencies_ms.push(latency);
        let n = state.latencies_ms.len() as f64;
        let avg = state.latencies_ms.iter().sum::<f64>() / n;
        let max = state.latencies_ms.iter().cloned().fold(0.0, f64::max);
        log!("⌘V re-postado: latência {latency:.2} ms (média {avg:.2}, máx {max:.2}, n={n})");
    });

    after_ms(delay, || {
        with_state(|state| {
            state.in_flight = false;
            update_registration(state);
        });
    });
    ffi::noErr
}

fn main() {
    let args = Args::from_env();
    if args.flag("--help") || args.flag("-h") {
        println!(
            "spike-hotkey [--targets id1,id2] [--transform] [--rereg-delay-ms 30] [--exit-after <s>]\n\
             padrão de --targets: {DEFAULT_TARGETS}"
        );
        return;
    }
    let targets: Vec<String> = args
        .value("--targets")
        .unwrap_or_else(|| DEFAULT_TARGETS.to_string())
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let transform = args.flag("--transform");
    let rereg_delay_ms: u64 = args.parse("--rereg-delay-ms", 30);
    let exit_after: Option<u64> = args.value("--exit-after").and_then(|v| v.parse().ok());

    let mtm = MainThreadMarker::new().expect("precisa rodar na main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let trusted = colai_spikes::ax_trusted(true);
    log!(
        "Acessibilidade: {}",
        if trusted {
            "OK"
        } else {
            "NEGADA (conceda ao terminal em Ajustes > Privacidade > Acessibilidade e rode de novo)"
        }
    );
    let keycode_v = match colai_spikes::keycode_for_char('v') {
        Some(code) => {
            log!("layout atual: 'v' = keycode {code}");
            code
        }
        None => {
            log!("layout sem dados Unicode; usando kVK_ANSI_V ({})", ffi::kVK_ANSI_V);
            ffi::kVK_ANSI_V
        }
    };
    log!("apps monitorados: {}", targets.join(", "));
    log!("transform: {transform}, atraso de re-registro: {rereg_delay_ms} ms");

    STATE.with(|s| {
        *s.borrow_mut() = Some(State {
            targets,
            transform,
            rereg_delay_ms,
            keycode_v,
            trusted,
            hotkey: None,
            front: None,
            in_flight: false,
            presses: 0,
            latencies_ms: Vec::new(),
        })
    });

    let spec = ffi::EventTypeSpec {
        event_class: ffi::kEventClassKeyboard,
        event_kind: ffi::kEventHotKeyPressed,
    };
    let status = unsafe {
        ffi::InstallEventHandler(
            ffi::GetApplicationEventTarget(),
            hotkey_handler,
            1,
            &spec,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if status != ffi::noErr {
        log!("ERRO InstallEventHandler: OSStatus {status}");
        std::process::exit(1);
    }

    let ws = NSWorkspace::sharedWorkspace();
    let center = ws.notificationCenter();
    let block = RcBlock::new(|notif: NonNull<NSNotification>| {
        let notif = unsafe { notif.as_ref() };
        let from_info = notif.userInfo().and_then(|info| {
            let key: &AnyObject = unsafe { NSWorkspaceApplicationKey }.as_ref();
            info.objectForKey(key)
                .and_then(|obj| obj.downcast::<NSRunningApplication>().ok())
        });
        let app: Option<Retained<NSRunningApplication>> =
            from_info.or_else(|| NSWorkspace::sharedWorkspace().frontmostApplication());
        if let Some(app) = app {
            on_front_changed(AppInfo::from_running(&app));
        }
    });
    let _token = unsafe {
        center.addObserverForName_object_queue_usingBlock(
            Some(NSWorkspaceDidActivateApplicationNotification),
            None,
            Some(&NSOperationQueue::mainQueue()),
            &block,
        )
    };

    if let Some(front) = colai_spikes::frontmost_app() {
        on_front_changed(front);
    }

    if let Some(secs) = exit_after {
        after_ms(secs * 1000, || {
            log!("--exit-after atingido, saindo");
            with_state(unregister);
            std::process::exit(0);
        });
    }

    log!("rodando; Ctrl+C para sair");
    app.run();
}
