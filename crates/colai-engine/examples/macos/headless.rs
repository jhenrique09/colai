//! Colaí without the UI: the real engine + macOS platform + `config.toml`.
//!
//! ```sh
//! cargo run -p colai-engine --example headless
//! ```
//!
//! Uses `~/Library/Application Support/Colai/config.toml` (created on first run) and
//! reloads it live. Like the app, it never prints clipboard contents or window titles.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use colai_core::Labels;
use colai_engine::{Config, Engine, EngineEvent};
use colai_platform::{MacPlatform, Platform};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use objc2_foundation::MainThreadMarker;

/// Prints each new diagnostics decision once, every 300 ms.
fn print_decisions(engine: Engine<MacPlatform>, seen: Rc<Cell<u64>>, start: Instant) {
    for d in engine.timeline().into_iter().filter(|d| d.id > seen.get()) {
        seen.set(d.id);
        println!(
            "[{:>8.3}s] #{} {:?} · app={} regra={} · score={} · {} chars → {} B · {:.2} ms · leituras={} · restaurado={:?}",
            start.elapsed().as_secs_f64(),
            d.id,
            d.outcome,
            d.app.as_deref().unwrap_or("?"),
            d.rule.as_deref().unwrap_or("—"),
            d.score.map_or_else(|| "—".into(), |s| format!("{s:.1}")),
            d.input_chars,
            d.output_bytes,
            d.total_ms,
            d.reads,
            d.restored,
        );
    }
    let platform = engine.platform();
    platform.schedule(
        Duration::from_millis(300),
        Box::new(move || print_decisions(engine, seen, start)),
    );
}

pub fn main() {
    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let path = Config::default_path().expect("home dir");
    let config = Config::load_or_create(&path).unwrap_or_else(|e| {
        eprintln!(
            "{e}\n(corrija {} ou apague o arquivo para recriar o padrão)",
            path.display()
        );
        std::process::exit(1);
    });
    let platform = Rc::new(MacPlatform::new(mtm).expect("platform"));
    let engine = Engine::new(
        platform,
        config,
        Labels {
            image: "imagem".into(),
        },
    )
    .expect("engine");
    engine.watch_config_file(path.clone());

    let start = Instant::now();
    engine.set_listener(Rc::new(move |event| {
        let t = start.elapsed().as_secs_f64();
        match event {
            EngineEvent::StatusChanged(s) => println!(
                "[{t:>8.3}s] status: regra={} · interceptando={} · pausa={:?} · acessibilidade={}",
                s.rule.as_deref().unwrap_or("—"),
                s.intercepting,
                s.pause,
                s.accessibility
            ),
            EngineEvent::Converted { rule, notify, .. } => {
                println!(
                    "[{t:>8.3}s] 🔔 convertido ({rule}){}",
                    if notify { "" } else { " · sem notificação" }
                )
            }
            other => println!("[{t:>8.3}s] {other:?}"),
        }
    }));

    let s = engine.status();
    println!("Colaí (headless) · config: {}", path.display());
    println!(
        "status: regra={} · interceptando={} · acessibilidade={}",
        s.rule.as_deref().unwrap_or("—"),
        s.intercepting,
        s.accessibility
    );
    println!("atalhos: ⌥⇧⌘V cola sem converter · ⌥⌘Z desfaz a última conversão · ⌥⌘P pausa/retoma");
    println!("Ctrl+C para sair.");
    print_decisions(engine, Rc::new(Cell::new(0)), start);
    app.run();
}
