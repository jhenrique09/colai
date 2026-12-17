//! Spike 5: confirmar bundle ids e títulos reais.
//!
//! A cada segundo imprime o app em foco (bundle id, nome, pid), o título da
//! janela em foco (via AX) e, quando o clipboard muda, a lista de tipos dele.
//!
//! Uso: spike-inspect [--exit-after <s>]

use std::time::Instant;

use colai_spikes::{Args, log};
use objc2_app_kit::NSPasteboard;
use objc2_foundation::{NSDate, NSRunLoop};

fn main() {
    let args = Args::from_env();
    let exit_after: Option<u64> = args.value("--exit-after").and_then(|v| v.parse().ok());
    let trusted = colai_spikes::ax_trusted(true);
    log!(
        "Acessibilidade: {}",
        if trusted { "OK" } else { "NEGADA (títulos de janela indisponíveis)" }
    );

    let start = Instant::now();
    let pb = NSPasteboard::generalPasteboard();
    let mut last_change: Option<isize> = None;

    loop {
        if let Some(app) = colai_spikes::frontmost_app() {
            let title = if trusted {
                match colai_spikes::focused_window_title(app.pid) {
                    Ok(Some(t)) => format!("{t:?}"),
                    Ok(None) => "(sem título)".to_string(),
                    Err(code) => format!("(AX erro {code})"),
                }
            } else {
                "(sem permissão AX)".to_string()
            };
            log!(
                "bundle={} nome={:?} pid={} título={}",
                app.bundle(),
                app.name.as_deref().unwrap_or("?"),
                app.pid,
                title
            );
        } else {
            log!("nenhum app em foco");
        }

        let change = pb.changeCount();
        if last_change != Some(change) {
            last_change = Some(change);
            let types: Vec<String> = pb
                .types()
                .map(|arr| arr.iter().map(|t| t.to_string()).collect())
                .unwrap_or_default();
            log!("clipboard changeCount={change} tipos=[{}]", types.join(", "));
        }

        if exit_after.is_some_and(|s| start.elapsed().as_secs() >= s) {
            break;
        }
        // Roda o run loop por 1 s para o NSWorkspace atualizar o app em foco.
        let until = NSDate::dateWithTimeIntervalSinceNow(1.0);
        NSRunLoop::currentRunLoop().runUntilDate(&until);
    }
}
