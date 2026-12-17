//! Manual end-to-end check of the macOS platform layer (Phase 2), with a throwaway
//! mini-engine: real rules, real conversion (colai-core), lazy clipboard and restore.
//!
//! ```sh
//! cargo run -p colai-platform --example smoke            # sensitivity: medium
//! cargo run -p colai-platform --example smoke -- high
//! ```
//!
//! Copy markdown, press ⌘V in Teams / WhatsApp / a Chrome tab with WhatsApp Web, and
//! watch the log. Like the real app, it never prints clipboard contents or window titles.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use colai_core::{
    Format, HeadingStyle, HtmlOptions, Labels, Sensitivity, WhatsappOptions, convert, detect,
};
use colai_platform::{
    ClipSnapshot, ForegroundInfo, HotkeyId, MacPlatform, Platform, PlatformEvent, RestoreOutcome,
};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use objc2_foundation::MainThreadMarker;

const DEBOUNCE: Duration = Duration::from_millis(150);
const CAP: Duration = Duration::from_secs(2);
const WATCHDOG: Duration = Duration::from_millis(300);
const BROWSERS: &[&str] = &[
    "com.google.Chrome",
    "com.apple.Safari",
    "com.microsoft.edgemac",
    "company.thebrowser.Browser",
];

struct Rule {
    name: &'static str,
    bundles: &'static [&'static str],
    title_contains: Option<&'static str>,
    format: fn() -> Format,
}

fn teams_format() -> Format {
    Format::Html(HtmlOptions {
        headings: HeadingStyle::Bold,
        ..Default::default()
    })
}
fn whatsapp_format() -> Format {
    Format::Whatsapp(WhatsappOptions::default())
}

const RULES: &[Rule] = &[
    Rule {
        name: "Teams",
        bundles: &["com.microsoft.teams2"],
        title_contains: None,
        format: teams_format,
    },
    Rule {
        name: "WhatsApp",
        bundles: &["net.whatsapp.WhatsApp"],
        title_contains: None,
        format: whatsapp_format,
    },
    Rule {
        name: "Outlook",
        bundles: &["com.microsoft.Outlook"],
        title_contains: None,
        format: teams_format,
    },
    Rule {
        name: "WhatsApp Web",
        bundles: BROWSERS,
        title_contains: Some("WhatsApp"),
        format: whatsapp_format,
    },
    Rule {
        name: "Teams Web",
        bundles: BROWSERS,
        title_contains: Some("Microsoft Teams"),
        format: teams_format,
    },
];

fn matching_rule(fg: &ForegroundInfo) -> Option<&'static Rule> {
    let bundle = fg.bundle_id.as_deref()?;
    RULES.iter().find(|r| {
        r.bundles.contains(&bundle)
            && r.title_contains
                .is_none_or(|t| fg.title.as_deref().is_some_and(|title| title.contains(t)))
    })
}

struct Cycle {
    snapshot: ClipSnapshot,
    guard: i64,
    written: Instant,
    generation: u32,
    reads: Vec<String>,
}

struct Engine {
    platform: MacPlatform,
    start: Instant,
    sensitivity: Sensitivity,
    rule: Option<&'static Rule>,
    cycle: Option<Cycle>,
}

thread_local! {
    static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Engine) -> R) -> R {
    ENGINE.with(|e| f(e.borrow_mut().as_mut().expect("engine")))
}

macro_rules! log {
    ($e:expr, $($arg:tt)*) => {
        println!("[{:>8.3}s] {}", $e.start.elapsed().as_secs_f64(), format!($($arg)*))
    };
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn on_foreground(e: &mut Engine, fg: &ForegroundInfo) {
    e.rule = matching_rule(fg);
    let perms = e.platform.permissions();
    let secure = e.platform.secure_input_active();
    let want = e.rule.is_some() && perms.accessibility && !secure;
    let result = e.platform.set_paste_intercept(want);
    log!(
        e,
        "foco: {} (título: {}) → regra: {} · interceptar: {}{}{}",
        fg.bundle_id.as_deref().unwrap_or("?"),
        if fg.title.is_some() { "lido" } else { "—" },
        e.rule.map_or("nenhuma", |r| r.name),
        want,
        if secure && e.rule.is_some() {
            " (secure input ativo)"
        } else {
            ""
        },
        result
            .err()
            .map(|err| format!(" · ERRO: {err}"))
            .unwrap_or_default(),
    );
}

fn on_paste(e: &mut Engine) {
    let t0 = Instant::now();
    let rule = e.rule;
    let peek = e.platform.clipboard_peek();
    let reason = match (&peek.text, rule) {
        (_, None) => Some("sem regra"),
        _ if e.platform.secure_input_active() => Some("secure input"),
        (None, _) => Some("clipboard sem texto"),
        _ if peek.sensitive => Some("conteúdo sensível"),
        _ if peek.ours => Some("já é uma conversão do Colaí"),
        _ if peek.has_rich => Some("já tem HTML/RTF"),
        _ => None,
    };
    if let Some(reason) = reason {
        e.platform.post_paste();
        log!(
            e,
            "⌘V → original (motivo: {reason}) em {:.2} ms",
            ms(t0.elapsed())
        );
        return;
    }
    let text = peek.text.expect("checked");
    let score = detect(&text);
    if !score.is_markdown(e.sensitivity) {
        e.platform.post_paste();
        log!(
            e,
            "⌘V → original (score {:.1} < {:.1}) em {:.2} ms",
            score.value,
            e.sensitivity.threshold(),
            ms(t0.elapsed())
        );
        return;
    }
    let t_detect = t0.elapsed();
    let snapshot = e.platform.clipboard_snapshot();
    let t_snap = t0.elapsed();
    let rule = rule.expect("checked");
    let out = convert(
        &text,
        &(rule.format)(),
        &Labels {
            image: "imagem".into(),
        },
    );
    let t_conv = t0.elapsed();
    if t_conv > WATCHDOG {
        e.platform.post_paste();
        log!(e, "⌘V → original (watchdog: {:.1} ms > 300 ms)", ms(t_conv));
        return;
    }
    let guard = e.platform.clipboard_write_lazy(&out);
    e.platform.post_paste();
    let total = t0.elapsed();
    log!(
        e,
        "⌘V → convertido ({}; score {:.1}; {} chars → texto {} B{}; snapshot {} itens/{} B) · detect {:.2} · snapshot {:.2} · convert {:.2} · total {:.2} ms",
        rule.name,
        score.value,
        text.chars().count(),
        out.plain.len(),
        out.html
            .as_ref()
            .map(|h| format!(" + html {} B", h.len()))
            .unwrap_or_default(),
        snapshot.items.len(),
        snapshot.byte_len(),
        ms(t_detect),
        ms(t_snap - t_detect),
        ms(t_conv - t_snap),
        ms(total),
    );
    e.cycle = Some(Cycle {
        snapshot,
        guard,
        written: Instant::now(),
        generation: 0,
        reads: Vec::new(),
    });
    e.platform.schedule(
        CAP,
        Box::new(move || with(|e| finish(e, guard, "teto de 2 s"))),
    );
}

fn on_read(e: &mut Engine, flavor: colai_platform::ClipFlavor, change_count: i64) {
    let Some(cycle) = e.cycle.as_mut().filter(|c| c.guard == change_count) else {
        return;
    };
    cycle.generation += 1;
    cycle
        .reads
        .push(format!("{flavor:?}@{:.1}ms", ms(cycle.written.elapsed())));
    let (generation, guard) = (cycle.generation, cycle.guard);
    e.platform.schedule(
        DEBOUNCE,
        Box::new(move || {
            with(|e| {
                if e.cycle
                    .as_ref()
                    .is_some_and(|c| c.guard == guard && c.generation == generation)
                {
                    finish(e, guard, "debounce");
                }
            })
        }),
    );
}

fn finish(e: &mut Engine, guard: i64, why: &str) {
    let Some(cycle) = e.cycle.take_if(|c| c.guard == guard) else {
        return;
    };
    let outcome = e.platform.clipboard_restore(&cycle.snapshot, cycle.guard);
    let what = match outcome {
        RestoreOutcome::Restored { .. } => "original restaurado",
        RestoreOutcome::SkippedChanged => "NÃO restaurado (o usuário copiou outra coisa)",
    };
    log!(
        e,
        "fim do ciclo ({why}) em {:.1} ms · leituras: [{}] · {what}",
        ms(cycle.written.elapsed()),
        cycle.reads.join(", ")
    );
}

pub fn main() {
    let sensitivity = match std::env::args().nth(1).as_deref() {
        Some("high") => Sensitivity::High,
        Some("low") => Sensitivity::Low,
        _ => Sensitivity::Medium,
    };
    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let platform = MacPlatform::new(mtm).expect("platform");
    let start = Instant::now();
    let t = Instant::now();
    let apps = platform.running_apps(true);
    let with_icon = apps.iter().filter(|a| a.icon_png.is_some()).count();
    println!(
        "Acessibilidade: {} · sensibilidade: {sensitivity:?} · {} apps abertos ({} com ícone) em {:.1} ms",
        if platform.permissions().accessibility {
            "OK"
        } else {
            "NEGADA (conceda ao terminal e reabra)"
        },
        apps.len(),
        with_icon,
        ms(t.elapsed()),
    );
    let fg = platform.foreground();
    ENGINE.with(|e| {
        *e.borrow_mut() = Some(Engine {
            platform,
            start,
            sensitivity,
            rule: None,
            cycle: None,
        });
    });

    with(|e| {
        e.platform.set_event_handler(Rc::new(|event| {
            with(|e| match event {
                PlatformEvent::Foreground(fg) => on_foreground(e, &fg),
                PlatformEvent::Hotkey(HotkeyId::PASTE) => on_paste(e),
                PlatformEvent::Hotkey(other) => log!(e, "atalho {other:?}"),
                PlatformEvent::ClipboardRead {
                    flavor,
                    change_count,
                } => on_read(e, flavor, change_count),
                PlatformEvent::KeyboardLayoutChanged => {
                    log!(e, "layout do teclado mudou; atalhos registrados de novo")
                }
            })
        }));
        if let Some(fg) = fg {
            on_foreground(e, &fg);
        }
        log!(e, "rodando; Ctrl+C para sair");
    });
    app.run();
}
