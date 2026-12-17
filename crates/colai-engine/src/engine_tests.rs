use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use colai_core::Labels;
use colai_platform::{Accelerator, HotkeyId, Platform};

use super::*;
use crate::config::Config;
use crate::fake::{FakePlatform, HTML, TEXT};

const TEAMS: &str = "com.microsoft.teams2";
const WHATSAPP: &str = "net.whatsapp.WhatsApp";
const CHROME: &str = "com.google.Chrome";
const MD: &str = "## Resumo\n\n**Prazo:** sexta\n\n- um\n- dois\n";

struct Harness {
    fake: Rc<FakePlatform>,
    engine: Engine<FakePlatform>,
    events: Rc<RefCell<Vec<EngineEvent>>>,
}

fn setup_with(config: Config) -> Harness {
    let fake = FakePlatform::new();
    let engine = Engine::new(fake.clone(), config, Labels::default()).unwrap();
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    engine.set_listener(Rc::new(move |e| sink.borrow_mut().push(e)));
    Harness {
        fake,
        engine,
        events,
    }
}

fn setup() -> Harness {
    setup_with(Config::default())
}

impl Harness {
    fn last_outcome(&self) -> Outcome {
        self.engine
            .timeline()
            .last()
            .expect("a decision")
            .outcome
            .clone()
    }

    fn intercepting(&self) -> bool {
        self.fake
            .state
            .borrow()
            .hotkeys
            .contains_key(&HotkeyId::PASTE)
    }

    /// ⌘V + the app reading it + the restore debounce.
    fn paste_and_settle(&self) {
        self.fake.press(HotkeyId::PASTE);
        self.fake.advance_ms(20 + 150 + 1);
    }

    fn converted_events(&self) -> Vec<bool> {
        self.events
            .borrow()
            .iter()
            .filter_map(|e| match e {
                EngineEvent::Converted { notify, .. } => Some(*notify),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn converts_in_monitored_app_and_restores_original() {
    let h = setup();
    h.fake.focus(TEAMS, Some("Chat | Fulano"));
    assert!(h.intercepting());
    h.fake.copy_text(MD);

    h.fake.press(HotkeyId::PASTE);
    assert_eq!(
        h.fake.clipboard_text().as_deref(),
        Some("Resumo\n\nPrazo: sexta\n\n- um\n- dois")
    );
    h.fake.advance_ms(20);
    let pasted = h.fake.last_pasted().unwrap();
    let html = pasted.html.expect("teams gets html");
    assert!(html.contains("<p><strong>Resumo</strong></p>"), "{html}");
    assert!(html.contains("<li>um</li>"));

    // Not restored while reads may still come…
    h.fake.advance_ms(100);
    assert_ne!(h.fake.clipboard_text().as_deref(), Some(MD));
    // …and restored after the debounce.
    h.fake.advance_ms(60);
    assert_eq!(h.fake.clipboard_text().as_deref(), Some(MD));

    let d = h.engine.timeline().pop().unwrap();
    assert_eq!(
        d.outcome,
        Outcome::Converted {
            profile: "teams".into()
        }
    );
    assert_eq!(
        (d.reads, d.restored, d.rule.as_deref()),
        (2, Some(true), Some("Teams"))
    );
    assert_eq!(d.app.as_deref(), Some(TEAMS));
    assert_eq!(h.fake.paste_count(), 1, "exactly one synthetic paste");
    assert_eq!(h.converted_events(), vec![true]);
}

#[test]
fn whatsapp_web_by_tab_title() {
    let h = setup();
    h.fake
        .focus(CHROME, Some("Asaas - Criar Cobrança - Google Chrome"));
    assert!(!h.intercepting());
    h.fake.focus(CHROME, Some("(2) WhatsApp - Google Chrome"));
    assert!(h.intercepting());
    assert_eq!(h.engine.status().rule.as_deref(), Some("WhatsApp Web"));

    h.fake.copy_text(MD);
    h.paste_and_settle();
    let pasted = h.fake.state.borrow().pasted[0].clone();
    assert_eq!(pasted.html, None);
    assert_eq!(
        pasted.text.as_deref(),
        Some("*Resumo*\n\n*Prazo:* sexta\n\n- um\n- dois")
    );
}

#[test]
fn outside_monitored_apps_cmd_v_is_untouched() {
    let h = setup();
    h.fake.focus("dev.zed.Zed", Some("colai"));
    assert!(!h.intercepting());
    h.fake.copy_text(MD);
    assert!(
        !h.fake.press(HotkeyId::PASTE),
        "⌘V goes straight to the app"
    );
    assert_eq!(h.fake.last_pasted().unwrap().text.as_deref(), Some(MD));
    assert!(h.engine.timeline().is_empty());
}

#[test]
fn pass_through_reasons_always_paste_the_original() {
    let h = setup();
    h.fake.focus(TEAMS, None);
    type Entries<'a> = Vec<(&'a str, &'a [u8])>;
    let cases: Vec<(Entries, PassReason)> = vec![
        (
            vec![(TEXT, b"oi, tudo bem? te ligo depois")],
            PassReason::NotMarkdown,
        ),
        (
            vec![(TEXT, MD.as_bytes()), (HTML, b"<b>x</b>")],
            PassReason::HasRichText,
        ),
        (
            vec![
                (TEXT, MD.as_bytes()),
                ("org.nspasteboard.ConcealedType", b""),
            ],
            PassReason::Sensitive,
        ),
        (vec![("public.png", b"\x89PNG")], PassReason::NoText),
    ];
    for (i, (entries, reason)) in cases.into_iter().enumerate() {
        h.fake.copy(entries);
        let before = h.fake.clipboard_change_count();
        h.paste_and_settle();
        assert_eq!(h.last_outcome(), Outcome::PassedThrough(reason));
        assert_eq!(h.fake.paste_count(), i + 1);
        assert_eq!(
            h.fake.clipboard_change_count(),
            before,
            "clipboard untouched"
        );
    }
}

#[test]
fn second_cmd_v_on_our_conversion_pastes_it_again() {
    let h = setup();
    h.fake.focus(TEAMS, None);
    h.fake.copy_text(MD);
    h.fake.press(HotkeyId::PASTE);
    h.fake.advance_ms(30);
    h.fake.press(HotkeyId::PASTE);
    h.fake.advance_ms(30);
    assert_eq!(
        h.last_outcome(),
        Outcome::PassedThrough(PassReason::AlreadyConverted)
    );
    let pasted = h.fake.state.borrow().pasted.clone();
    assert_eq!(pasted.len(), 2);
    assert_eq!(pasted[0], pasted[1]);
    h.fake.advance_ms(200);
    assert_eq!(h.fake.clipboard_text().as_deref(), Some(MD));
}

#[test]
fn copying_during_the_cycle_is_never_overwritten() {
    let h = setup();
    h.fake.focus(TEAMS, None);
    h.fake.copy_text(MD);
    h.fake.press(HotkeyId::PASTE);
    h.fake.advance_ms(25);
    h.fake.copy_text("algo novo");
    h.fake.advance_ms(3000);
    assert_eq!(h.fake.clipboard_text().as_deref(), Some("algo novo"));
    assert_eq!(h.engine.timeline().pop().unwrap().restored, Some(false));
}

#[test]
fn restore_can_be_disabled_per_profile() {
    let mut config = Config::default();
    config.profiles.get_mut("teams").unwrap().restore_clipboard = false;
    let h = setup_with(config);
    h.fake.focus(TEAMS, None);
    h.fake.copy_text(MD);
    h.paste_and_settle();
    h.fake.advance_ms(3000);
    assert!(h.fake.clipboard_peek().ours, "converted content stays");
    assert_eq!(h.engine.timeline().pop().unwrap().restored, None);
}

#[test]
fn always_convert_skips_detection() {
    let mut config = Config::default();
    config.rules[0].always_convert = true;
    let h = setup_with(config);
    h.fake.focus(TEAMS, None);
    h.fake.copy_text("texto simples");
    h.paste_and_settle();
    assert!(matches!(h.last_outcome(), Outcome::Converted { .. }));
    assert_eq!(h.engine.timeline().pop().unwrap().score, None);
}

#[test]
fn pause_for_a_while_then_resume_automatically() {
    let h = setup();
    h.fake.focus(TEAMS, None);
    h.engine.pause(Some(Duration::from_secs(15 * 60)));
    assert!(!h.intercepting());
    assert!(matches!(
        h.engine.status().pause,
        PauseState::PausedUntil(_)
    ));
    h.fake.advance(Duration::from_secs(15 * 60));
    assert_eq!(h.engine.status().pause, PauseState::Active);
    assert!(h.intercepting());
}

#[test]
fn toggle_pause_shortcut_and_stale_timer() {
    let h = setup();
    h.fake.focus(TEAMS, None);
    h.engine.pause(Some(Duration::from_secs(60)));
    // Pausing indefinitely afterwards must not be undone by the first timer.
    h.engine.pause(None);
    h.fake.advance(Duration::from_secs(120));
    assert_eq!(h.engine.status().pause, PauseState::Paused);
    assert!(h.fake.press(HOTKEY_TOGGLE_PAUSE));
    assert_eq!(h.engine.status().pause, PauseState::Active);
    assert!(h.intercepting());
}

#[test]
fn paste_raw_pastes_original_even_in_monitored_app() {
    let h = setup();
    h.fake.focus(TEAMS, None);
    h.fake.copy_text(MD);
    assert!(h.fake.press(HOTKEY_PASTE_RAW));
    h.fake.advance_ms(30);
    assert_eq!(h.fake.last_pasted().unwrap().text.as_deref(), Some(MD));
    assert_eq!(h.last_outcome(), Outcome::PastedRaw);
}

#[test]
fn undo_replaces_conversion_with_original() {
    let h = setup();
    h.fake.focus(TEAMS, None);
    h.fake.copy_text(MD);
    h.paste_and_settle();
    assert!(h.fake.press(HOTKEY_UNDO));
    assert_eq!(h.fake.state.borrow().undos, 1);
    h.fake.advance_ms(80 + 20);
    assert_eq!(
        h.fake.last_pasted().unwrap(),
        crate::fake::Pasted {
            text: Some(MD.into()),
            html: None
        }
    );
    assert_eq!(h.last_outcome(), Outcome::Undone);
    // Only one undo per conversion.
    h.fake.press(HOTKEY_UNDO);
    assert_eq!(h.last_outcome(), Outcome::NothingToUndo);
    assert_eq!(h.fake.state.borrow().undos, 1);
}

#[test]
fn undo_after_copying_something_else_gives_it_back() {
    let h = setup();
    h.fake.focus(TEAMS, None);
    h.fake.copy_text(MD);
    h.paste_and_settle();
    h.fake.copy_text("outra coisa");
    h.engine.undo_last();
    h.fake.advance_ms(80 + 20);
    assert_eq!(h.fake.last_pasted().unwrap().text.as_deref(), Some(MD));
    h.fake.advance_ms(500);
    assert_eq!(h.fake.clipboard_text().as_deref(), Some("outra coisa"));
}

#[test]
fn undo_right_after_paste_finishes_the_cycle_first() {
    let h = setup();
    h.fake.focus(TEAMS, None);
    h.fake.copy_text(MD);
    h.fake.press(HotkeyId::PASTE);
    h.fake.advance_ms(25); // read happened, restore not yet
    h.engine.undo_last();
    h.fake.advance_ms(100);
    assert_eq!(h.fake.last_pasted().unwrap().text.as_deref(), Some(MD));
    assert_eq!(h.fake.clipboard_text().as_deref(), Some(MD));
}

#[test]
fn no_interception_without_permission_or_with_secure_input() {
    let h = setup();
    h.fake.state.borrow_mut().accessibility = false;
    h.fake.focus(TEAMS, None);
    assert!(!h.intercepting());
    assert!(!h.engine.status().accessibility);

    h.fake.state.borrow_mut().accessibility = true;
    h.engine.refresh();
    assert!(h.intercepting());

    h.fake.state.borrow_mut().secure_input = true;
    h.fake.focus(TEAMS, Some("x"));
    assert!(!h.intercepting());
}

#[test]
fn notify_first_per_app() {
    let config = Config {
        notify: NotifyPolicy::FirstPerApp,
        ..Default::default()
    };
    let h = setup_with(config);
    for app in [TEAMS, TEAMS, WHATSAPP] {
        h.fake.focus(app, None);
        h.fake.copy_text(MD);
        h.paste_and_settle();
    }
    assert_eq!(h.converted_events(), vec![true, false, true]);
}

#[test]
fn taken_shortcut_is_reported() {
    let fake = FakePlatform::new();
    fake.state
        .borrow_mut()
        .taken
        .push("CmdOrCtrl+Alt+Z".parse::<Accelerator>().unwrap());
    let engine = Engine::new(fake.clone(), Config::default(), Labels::default()).unwrap();
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    engine.set_listener(Rc::new(move |e| sink.borrow_mut().push(e)));
    engine.set_config(Config::default()).unwrap();
    assert!(events.borrow().iter().any(|e| matches!(
        e,
        EngineEvent::ShortcutError {
            shortcut: "undo_last",
            ..
        }
    )));
    assert!(fake.state.borrow().hotkeys.contains_key(&HOTKEY_PASTE_RAW));
}

#[test]
fn set_config_applies_live() {
    let h = setup();
    h.fake.focus(TEAMS, None);
    assert!(h.intercepting());
    let mut config = Config::default();
    config.rules[0].enabled = false;
    config.shortcuts.toggle_pause = String::new();
    h.engine.set_config(config).unwrap();
    assert!(!h.intercepting());
    assert!(
        !h.fake
            .state
            .borrow()
            .hotkeys
            .contains_key(&HOTKEY_TOGGLE_PAUSE)
    );
    assert!(h.events.borrow().contains(&EngineEvent::ConfigReloaded));
}

#[test]
fn config_file_is_reloaded_and_bad_edits_are_rejected() {
    let dir = std::env::temp_dir().join(format!("colai-engine-{}", std::process::id()));
    let path = dir.join("config.toml");
    let _ = std::fs::remove_dir_all(&dir);
    let config = Config::load_or_create(&path).unwrap();
    let h = setup_with(config);
    h.fake.focus(TEAMS, None);
    h.engine.watch_config_file(path.clone());

    let text = std::fs::read_to_string(&path).unwrap();
    std::thread::sleep(Duration::from_millis(20)); // distinct mtime
    std::fs::write(
        &path,
        text.replace("name = \"Teams\"\n", "name = \"Teams\"\nenabled = false\n"),
    )
    .unwrap();
    h.fake.advance(Duration::from_secs(2));
    assert!(h.events.borrow().contains(&EngineEvent::ConfigReloaded));
    assert!(!h.intercepting());

    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(&path, "schema = 1\nsensitivity = \"extreme\"\n").unwrap();
    h.fake.advance(Duration::from_secs(2));
    assert!(
        h.events
            .borrow()
            .iter()
            .any(|e| matches!(e, EngineEvent::ConfigError(_)))
    );
    assert_eq!(
        h.engine.config().rules.len(),
        Config::default().rules.len(),
        "kept the previous config"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn status_events_follow_focus() {
    let h = setup();
    h.fake.focus(TEAMS, None);
    h.fake.focus("dev.zed.Zed", None);
    let statuses: Vec<(Option<String>, bool)> = h
        .events
        .borrow()
        .iter()
        .filter_map(|e| match e {
            EngineEvent::StatusChanged(s) => Some((s.rule.clone(), s.intercepting)),
            _ => None,
        })
        .collect();
    assert_eq!(statuses, vec![(Some("Teams".into()), true), (None, false)]);
}

#[test]
fn decision_events_are_sent_and_updated() {
    let h = setup();
    h.fake.focus(TEAMS, None);
    h.fake.copy_text(MD);
    h.paste_and_settle();
    let updates: Vec<(u64, u32, Option<bool>)> = h
        .events
        .borrow()
        .iter()
        .filter_map(|e| match e {
            EngineEvent::Decision(d) => Some((d.id, d.reads, d.restored)),
            _ => None,
        })
        .collect();
    assert_eq!(
        updates,
        vec![(1, 0, None), (1, 1, None), (1, 2, None), (1, 2, Some(true))]
    );
}
