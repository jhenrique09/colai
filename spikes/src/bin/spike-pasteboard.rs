//! Spike 2 (e ferramenta da matriz de fidelidade): grava um `NSPasteboardItem`
//! com *data provider* para `public.html` e/ou `public.utf8-plain-text`, mais
//! `org.nspasteboard.TransientType`, e loga cada leitura que os apps fazem.
//!
//! Depois que as leituras param (debounce, padrão 150 ms) ou atingem o teto
//! (padrão 2 s, contado a partir da 1ª leitura), restaura o texto anterior do
//! clipboard, mas só se o changeCount ainda for o nosso.
//!
//! Uso:
//!   spike-pasteboard --html sample.html [--text sample.txt]
//!                    [--debounce-ms 150] [--cap-ms 2000] [--no-restore] [--exit-after <s>]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::Instant;

use colai_spikes::{Args, after_ms, log};
use objc2::rc::Retained;
use objc2::runtime::{NSObject, ProtocolObject};
use objc2::{AnyThread, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSPasteboard, NSPasteboardItem,
    NSPasteboardItemDataProvider, NSPasteboardTypeHTML, NSPasteboardTypeString,
    NSPasteboardWriting,
};
use objc2_foundation::{MainThreadMarker, NSArray, NSData, NSObjectProtocol, NSString};

const TRANSIENT_TYPE: &str = "org.nspasteboard.TransientType";

struct State {
    html: Option<Vec<u8>>,
    text: Option<String>,
    previous_text: Option<String>,
    written_at: Instant,
    our_change: isize,
    reads: BTreeMap<String, u32>,
    first_read: Option<Instant>,
    last_read: Option<Instant>,
    debounce_ms: u64,
    cap_ms: u64,
    restore: bool,
    finished: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| f(s.borrow_mut().as_mut().expect("state not initialized")))
}

fn ms_since(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "ColaiSpikeProvider"]
    struct Provider;

    unsafe impl NSObjectProtocol for Provider {}

    unsafe impl NSPasteboardItemDataProvider for Provider {
        #[unsafe(method(pasteboard:item:provideDataForType:))]
        fn provide(
            &self,
            pasteboard: Option<&NSPasteboard>,
            item: &NSPasteboardItem,
            ty: &NSString,
        ) {
            on_provide(pasteboard, item, ty);
        }

        #[unsafe(method(pasteboardFinishedWithDataProvider:))]
        fn finished(&self, pasteboard: &NSPasteboard) {
            log!(
                "provider: pasteboardFinishedWithDataProvider (changeCount={})",
                pasteboard.changeCount()
            );
        }
    }
);

impl Provider {
    fn new() -> Retained<Self> {
        unsafe { msg_send![Self::alloc(), init] }
    }
}

fn on_provide(pasteboard: Option<&NSPasteboard>, item: &NSPasteboardItem, ty: &NSString) {
    let ty_str = ty.to_string();
    let html_ty = unsafe { NSPasteboardTypeHTML }.to_string();
    let text_ty = unsafe { NSPasteboardTypeString }.to_string();

    let (count, since_write, first) = with_state(|state| {
        let count = {
            let c = state.reads.entry(ty_str.clone()).or_insert(0);
            *c += 1;
            *c
        };
        let now = Instant::now();
        let first = state.first_read.is_none();
        if first {
            state.first_read = Some(now);
        }
        state.last_read = Some(now);
        (count, ms_since(state.written_at), first)
    });

    let (ok, len) = with_state(|state| {
        match (&state.html, &state.text) {
            (Some(html), _) if ty_str == html_ty => {
                let data = NSData::with_bytes(html);
                (item.setData_forType(&data, ty), html.len())
            }
            (_, Some(text)) if ty_str == text_ty => {
                (item.setString_forType(&NSString::from_str(text), ty), text.len())
            }
            _ => (false, 0),
        }
    });

    log!(
        "provider: leitura de {ty_str} #{count} em +{since_write:.1} ms → {len} bytes, ok={ok}, changeCount={}",
        pasteboard.map(|p| p.changeCount()).unwrap_or(-1)
    );

    let (debounce_ms, cap_ms) = with_state(|s| (s.debounce_ms, s.cap_ms));
    after_ms(debounce_ms, move || {
        let quiet = with_state(|s| {
            s.last_read
                .is_some_and(|t| t.elapsed().as_millis() as u64 >= debounce_ms)
        });
        if quiet {
            restore("debounce: leituras pararam");
        }
    });
    if first {
        after_ms(cap_ms, || restore("teto atingido"));
    }
}

fn restore(reason: &str) {
    let pb = NSPasteboard::generalPasteboard();
    with_state(|state| {
        if state.finished {
            return;
        }
        state.finished = true;
        let summary: Vec<String> = state
            .reads
            .iter()
            .map(|(t, c)| format!("{t}×{c}"))
            .collect();
        log!(
            "fim do ciclo ({reason}) em +{:.1} ms; leituras: [{}]",
            ms_since(state.written_at),
            summary.join(", ")
        );
        if !state.restore {
            log!("restauração desligada (--no-restore): mantendo o conteúdo convertido");
            return;
        }
        let now = pb.changeCount();
        if now != state.our_change {
            log!(
                "NÃO restaurado: changeCount mudou (nosso={}, atual={now}); o usuário copiou outra coisa",
                state.our_change
            );
            return;
        }
        pb.clearContents();
        match &state.previous_text {
            Some(prev) => {
                let ok = pb.setString_forType(
                    &NSString::from_str(prev),
                    unsafe { NSPasteboardTypeString },
                );
                log!(
                    "restaurado texto anterior ({} chars), ok={ok}, changeCount={}",
                    prev.chars().count(),
                    pb.changeCount()
                );
            }
            None => log!("restaurado: clipboard anterior não tinha texto, ficou vazio"),
        }
    });
}

fn read_file(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| {
        eprintln!("não consegui ler {path}: {e}");
        std::process::exit(2);
    })
}

fn main() {
    let args = Args::from_env();
    let html_path = args.value("--html");
    let text_path = args.value("--text");
    if args.flag("--help") || (html_path.is_none() && text_path.is_none()) {
        println!(
            "spike-pasteboard --html <arquivo> [--text <arquivo>] [--debounce-ms 150] \
             [--cap-ms 2000] [--no-restore] [--exit-after <s>]"
        );
        return;
    }

    let html = html_path.map(|p| {
        let mut bytes = b"<meta charset=\"utf-8\">".to_vec();
        bytes.extend(read_file(&p));
        bytes
    });
    let text = text_path.map(|p| String::from_utf8_lossy(&read_file(&p)).into_owned());
    let debounce_ms: u64 = args.parse("--debounce-ms", 150);
    let cap_ms: u64 = args.parse("--cap-ms", 2000);
    let restore = !args.flag("--no-restore");
    let exit_after: Option<u64> = args.value("--exit-after").and_then(|v| v.parse().ok());

    let mtm = MainThreadMarker::new().expect("precisa rodar na main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let pb = NSPasteboard::generalPasteboard();
    let text_ty = unsafe { NSPasteboardTypeString };
    let html_ty = unsafe { NSPasteboardTypeHTML };
    let previous_text = pb.stringForType(text_ty).map(|s| s.to_string());
    log!(
        "clipboard anterior: changeCount={}, texto={}",
        pb.changeCount(),
        previous_text
            .as_ref()
            .map(|t| format!("{} chars", t.chars().count()))
            .unwrap_or_else(|| "nenhum".into())
    );

    let provider = Provider::new();
    let item = NSPasteboardItem::new();
    let mut promised: Vec<&NSString> = Vec::new();
    if html.is_some() {
        promised.push(html_ty);
    }
    if text.is_some() {
        promised.push(text_ty);
    }
    let promised_names: Vec<String> = promised.iter().map(|t| t.to_string()).collect();
    let ok_provider = item.setDataProvider_forTypes(
        ProtocolObject::from_ref(&*provider),
        &NSArray::from_slice(&promised),
    );
    let ok_transient =
        item.setData_forType(&NSData::new(), &NSString::from_str(TRANSIENT_TYPE));

    pb.clearContents();
    let writable: Retained<ProtocolObject<dyn NSPasteboardWriting>> =
        ProtocolObject::from_retained(item);
    let ok_write = pb.writeObjects(&NSArray::from_retained_slice(&[writable]));
    let our_change = pb.changeCount();
    log!(
        "gravado: tipos sob demanda=[{}] + {TRANSIENT_TYPE}; provider={ok_provider} transient={ok_transient} write={ok_write}; changeCount={our_change}",
        promised_names.join(", ")
    );
    log!(
        "html={} bytes, texto={} bytes; debounce={debounce_ms} ms, teto={cap_ms} ms (a partir da 1ª leitura), restaurar={restore}",
        html.as_ref().map_or(0, |h| h.len()),
        text.as_ref().map_or(0, |t| t.len())
    );

    STATE.with(|s| {
        *s.borrow_mut() = Some(State {
            html,
            text,
            previous_text,
            written_at: Instant::now(),
            our_change,
            reads: BTreeMap::new(),
            first_read: None,
            last_read: None,
            debounce_ms,
            cap_ms,
            restore,
            finished: false,
        })
    });

    if let Some(secs) = exit_after {
        after_ms(secs * 1000, || {
            log!("--exit-after atingido, saindo");
            std::process::exit(0);
        });
    }

    log!("aguardando leituras; cole no app alvo. Ctrl+C para sair");
    // O provider precisa continuar vivo enquanto o item estiver no clipboard.
    let _keep = provider;
    app.run();
}
