//! In-memory [`Platform`] for tests: a clipboard model, a virtual clock for `schedule`,
//! and a target app that reads the clipboard 20 ms after each synthetic ⌘V.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};
use std::time::Duration;

use colai_platform::{
    Accelerator, AppInfo, ClipFlavor, ClipItem, ClipPeek, ClipSnapshot, Error, EventHandler,
    ForegroundInfo, HotkeyId, Output, Permissions, Platform, PlatformEvent, RestoreOutcome,
};

pub const TEXT: &str = "public.utf8-plain-text";
pub const HTML: &str = "public.html";
const RICH: &[&str] = &["public.html", "public.rtf"];

/// How long after a synthetic ⌘V the fake app reads the clipboard.
pub const APP_READ_DELAY: Duration = Duration::from_millis(20);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Clip {
    Items(Vec<ClipItem>),
    /// Our lazy write.
    Lazy(Output),
}

/// What the fake target app received on each paste.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pasted {
    pub text: Option<String>,
    pub html: Option<String>,
}

/// `(due, sequence, task)`.
type Timer = (Duration, u64, Box<dyn FnOnce()>);

pub struct FakeState {
    pub foreground: Option<ForegroundInfo>,
    pub accessibility: bool,
    pub secure_input: bool,
    pub paste_wanted: bool,
    pub hotkeys: BTreeMap<HotkeyId, Accelerator>,
    /// Shortcuts "owned by another app".
    pub taken: Vec<Accelerator>,
    pub clip: Clip,
    pub change_count: i64,
    pub undos: u32,
    pub pasted: Vec<Pasted>,
    pub now: Duration,
    timers: Vec<Timer>,
    seq: u64,
}

pub struct FakePlatform {
    pub state: RefCell<FakeState>,
    handler: RefCell<Option<EventHandler>>,
    me: Weak<FakePlatform>,
}

impl FakePlatform {
    pub fn new() -> Rc<Self> {
        Rc::new_cyclic(|me| FakePlatform {
            state: RefCell::new(FakeState {
                foreground: None,
                accessibility: true,
                secure_input: false,
                paste_wanted: false,
                hotkeys: BTreeMap::new(),
                taken: Vec::new(),
                clip: Clip::Items(Vec::new()),
                change_count: 1,
                undos: 0,
                pasted: Vec::new(),
                now: Duration::ZERO,
                timers: Vec::new(),
                seq: 0,
            }),
            handler: RefCell::new(None),
            me: me.clone(),
        })
    }

    pub fn emit(&self, event: PlatformEvent) {
        let handler = self.handler.borrow().clone();
        if let Some(h) = handler {
            h(event);
        }
    }

    /// Simulates the user copying plain text.
    pub fn copy_text(&self, text: &str) {
        self.copy(vec![(TEXT, text.as_bytes())]);
    }

    pub fn copy(&self, entries: Vec<(&str, &[u8])>) {
        let mut s = self.state.borrow_mut();
        s.clip = Clip::Items(vec![ClipItem {
            entries: entries
                .into_iter()
                .map(|(t, d)| (t.to_owned(), d.to_vec()))
                .collect(),
        }]);
        s.change_count += 1;
    }

    /// Brings an app to the front and tells the engine.
    pub fn focus(&self, bundle: &str, title: Option<&str>) {
        let info = ForegroundInfo {
            bundle_id: Some(bundle.into()),
            name: Some(bundle.rsplit('.').next().unwrap_or(bundle).into()),
            pid: 42,
            title: title.map(Into::into),
        };
        self.state.borrow_mut().foreground = Some(info.clone());
        self.emit(PlatformEvent::Foreground(info));
    }

    /// The user presses a registered shortcut. Returns false if it isn't registered (the
    /// key press then goes to the app, which for ⌘V means a plain paste).
    pub fn press(&self, id: HotkeyId) -> bool {
        let registered = self.state.borrow().hotkeys.contains_key(&id);
        if registered {
            self.emit(PlatformEvent::Hotkey(id));
        } else if id == HotkeyId::PASTE {
            self.app_reads();
        }
        registered
    }

    /// Advances the virtual clock, running due timers in order.
    pub fn advance(&self, by: Duration) {
        let end = self.state.borrow().now + by;
        loop {
            let next = {
                let mut s = self.state.borrow_mut();
                let idx = s
                    .timers
                    .iter()
                    .enumerate()
                    .filter(|(_, (due, _, _))| *due <= end)
                    .min_by_key(|(_, (due, seq, _))| (*due, *seq))
                    .map(|(i, _)| i);
                idx.map(|i| {
                    let (due, _, task) = s.timers.remove(i);
                    s.now = due;
                    task
                })
            };
            match next {
                Some(task) => task(),
                None => break,
            }
        }
        self.state.borrow_mut().now = end;
    }

    pub fn advance_ms(&self, ms: u64) {
        self.advance(Duration::from_millis(ms));
    }

    pub fn clipboard_text(&self) -> Option<String> {
        match &self.state.borrow().clip {
            Clip::Lazy(o) => Some(o.plain.clone()),
            Clip::Items(items) => items.first().and_then(|i| entry(i, TEXT)),
        }
    }

    pub fn last_pasted(&self) -> Option<Pasted> {
        self.state.borrow().pasted.last().cloned()
    }

    pub fn paste_count(&self) -> usize {
        self.state.borrow().pasted.len()
    }

    /// The target app reads the clipboard (as on a real ⌘V).
    fn app_reads(&self) {
        let (pasted, lazy_cc) = {
            let s = self.state.borrow();
            match &s.clip {
                Clip::Lazy(o) => (
                    Pasted {
                        text: Some(o.plain.clone()),
                        html: o.html.clone(),
                    },
                    Some(s.change_count),
                ),
                Clip::Items(items) => (
                    Pasted {
                        text: items.first().and_then(|i| entry(i, TEXT)),
                        html: items.first().and_then(|i| entry(i, HTML)),
                    },
                    None,
                ),
            }
        };
        let has_html = pasted.html.is_some();
        self.state.borrow_mut().pasted.push(pasted);
        if let Some(change_count) = lazy_cc {
            self.emit(PlatformEvent::ClipboardRead {
                flavor: ClipFlavor::Text,
                change_count,
            });
            if has_html {
                self.emit(PlatformEvent::ClipboardRead {
                    flavor: ClipFlavor::Html,
                    change_count,
                });
            }
        }
    }

    fn push_timer(&self, delay: Duration, task: Box<dyn FnOnce()>) {
        let mut s = self.state.borrow_mut();
        let due = s.now + delay;
        s.seq += 1;
        let seq = s.seq;
        s.timers.push((due, seq, task));
    }
}

fn entry(item: &ClipItem, ty: &str) -> Option<String> {
    item.entries
        .iter()
        .find(|(t, _)| t == ty)
        .map(|(_, d)| String::from_utf8_lossy(d).into_owned())
}

impl Platform for FakePlatform {
    fn set_event_handler(&self, handler: EventHandler) {
        *self.handler.borrow_mut() = Some(handler);
    }

    fn foreground(&self) -> Option<ForegroundInfo> {
        self.state.borrow().foreground.clone()
    }

    fn set_paste_intercept(&self, on: bool) -> Result<(), Error> {
        let mut s = self.state.borrow_mut();
        s.paste_wanted = on;
        if on {
            s.hotkeys.insert(HotkeyId::PASTE, Accelerator::cmd('v'));
        } else {
            s.hotkeys.remove(&HotkeyId::PASTE);
        }
        Ok(())
    }

    fn paste_intercept_wanted(&self) -> bool {
        self.state.borrow().paste_wanted
    }

    fn register_hotkey(&self, id: HotkeyId, accelerator: Accelerator) -> Result<(), Error> {
        let mut s = self.state.borrow_mut();
        if s.taken.contains(&accelerator) {
            return Err(Error::HotkeyTaken(accelerator));
        }
        s.hotkeys.insert(id, accelerator);
        Ok(())
    }

    fn unregister_hotkey(&self, id: HotkeyId) {
        self.state.borrow_mut().hotkeys.remove(&id);
    }

    fn clipboard_peek(&self) -> ClipPeek {
        let s = self.state.borrow();
        match &s.clip {
            Clip::Lazy(o) => ClipPeek {
                change_count: s.change_count,
                types: vec![HTML.into(), TEXT.into()],
                text: Some(o.plain.clone()),
                has_rich: o.html.is_some(),
                sensitive: false,
                ours: true,
            },
            Clip::Items(items) => {
                let types: Vec<String> = items
                    .iter()
                    .flat_map(|i| i.entries.iter().map(|(t, _)| t.clone()))
                    .collect();
                ClipPeek {
                    change_count: s.change_count,
                    text: items.first().and_then(|i| entry(i, TEXT)),
                    has_rich: types.iter().any(|t| RICH.contains(&t.as_str())),
                    sensitive: types.iter().any(|t| t == "org.nspasteboard.ConcealedType"),
                    ours: false,
                    types,
                }
            }
        }
    }

    fn clipboard_snapshot(&self) -> ClipSnapshot {
        let s = self.state.borrow();
        match &s.clip {
            Clip::Items(items) => ClipSnapshot {
                change_count: s.change_count,
                items: items.clone(),
            },
            Clip::Lazy(_) => ClipSnapshot {
                change_count: s.change_count,
                items: Vec::new(),
            },
        }
    }

    fn clipboard_write_lazy(&self, out: &Output) -> i64 {
        let mut s = self.state.borrow_mut();
        s.clip = Clip::Lazy(out.clone());
        s.change_count += 1;
        s.change_count
    }

    fn clipboard_restore(&self, snapshot: &ClipSnapshot, guard: i64) -> RestoreOutcome {
        let mut s = self.state.borrow_mut();
        if s.change_count != guard {
            return RestoreOutcome::SkippedChanged;
        }
        s.clip = Clip::Items(snapshot.items.clone());
        s.change_count += 1;
        RestoreOutcome::Restored {
            change_count: s.change_count,
        }
    }

    fn clipboard_change_count(&self) -> i64 {
        self.state.borrow().change_count
    }

    fn post_paste(&self) {
        // Like the real platform: the paste shortcut is suspended around the synthetic
        // ⌘V, and the app reads the clipboard a little later.
        let me = self.me.clone();
        self.push_timer(
            APP_READ_DELAY,
            Box::new(move || {
                if let Some(me) = me.upgrade() {
                    me.app_reads();
                }
            }),
        );
    }

    fn post_undo(&self) {
        self.state.borrow_mut().undos += 1;
    }

    fn running_apps(&self, _with_icons: bool) -> Vec<AppInfo> {
        Vec::new()
    }

    fn permissions(&self) -> Permissions {
        Permissions {
            accessibility: self.state.borrow().accessibility,
        }
    }

    fn request_accessibility(&self) -> bool {
        self.state.borrow().accessibility
    }

    fn open_accessibility_settings(&self) {}

    fn secure_input_active(&self) -> bool {
        self.state.borrow().secure_input
    }

    fn schedule(&self, delay: Duration, task: Box<dyn FnOnce()>) {
        self.push_timer(delay, task);
    }
}
