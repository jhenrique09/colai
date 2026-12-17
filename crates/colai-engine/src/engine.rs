//! The paste pipeline (docs/PLAN.md §2.3).
//!
//! **Safety invariant: the user's ⌘V never breaks.** Every intercepted ⌘V ends in exactly
//! one synthetic ⌘V: with the conversion when everything went right, with the original
//! clipboard otherwise (any error, a panic in the converter, or more than 300 ms before
//! the write). The shortcut is only registered when the paste can be re-posted
//! (Accessibility granted, no secure input).

use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant, SystemTime};

use colai_core::{Format, Labels, convert, detect};
use colai_platform::{
    Accelerator, ClipFlavor, ClipSnapshot, ForegroundInfo, HotkeyId, Platform, PlatformEvent,
    RestoreOutcome,
};

use crate::config::{CompiledRule, Config, ConfigError, NotifyPolicy, compile_rules};

pub const HOTKEY_PASTE_RAW: HotkeyId = HotkeyId(2);
pub const HOTKEY_UNDO: HotkeyId = HotkeyId(3);
pub const HOTKEY_TOGGLE_PAUSE: HotkeyId = HotkeyId(4);

/// Quiet time after the target app's last read before restoring (spike: Teams reads its
/// two types ~2 ms apart).
pub const RESTORE_DEBOUNCE: Duration = Duration::from_millis(150);
/// Restore no later than this after the write, even if the app keeps reading.
pub const RESTORE_CAP: Duration = Duration::from_secs(2);
/// Budget from the intercepted ⌘V to the lazy write.
pub const WATCHDOG: Duration = Duration::from_millis(300);
const UNDO_PASTE_DELAY: Duration = Duration::from_millis(80);
const UNDO_RESTORE_DELAY: Duration = Duration::from_millis(500);
const CONFIG_POLL: Duration = Duration::from_secs(2);
const TIMELINE_LEN: usize = 200;

/// Why an intercepted ⌘V pasted the original.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassReason {
    Paused,
    NoRule,
    SecureInput,
    NoText,
    Sensitive,
    AlreadyConverted,
    HasRichText,
    NotMarkdown,
    PassthroughProfile,
    Watchdog,
    ConverterPanicked,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Converted { profile: String },
    PassedThrough(PassReason),
    PastedRaw,
    Undone,
    NothingToUndo,
}

/// One line of the diagnostics timeline. Never holds clipboard content or window titles.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    pub id: u64,
    pub at: SystemTime,
    pub app: Option<String>,
    pub rule: Option<String>,
    pub outcome: Outcome,
    pub score: Option<f32>,
    pub input_chars: usize,
    pub output_bytes: usize,
    /// From the intercepted key press to the synthetic ⌘V.
    pub total_ms: f64,
    /// Reads of the converted clipboard by the target app.
    pub reads: u32,
    /// `Some(true)` restored, `Some(false)` skipped (the user copied something else).
    pub restored: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseState {
    Active,
    PausedUntil(SystemTime),
    Paused,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub pause: PauseState,
    /// Rule matching the app in front.
    pub rule: Option<String>,
    /// ⌘V is currently intercepted.
    pub intercepting: bool,
    pub accessibility: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EngineEvent {
    /// A decision was added to the timeline, or updated (reads, restore). Same `id` = update.
    Decision(Decision),
    Converted {
        rule: String,
        app: Option<String>,
        notify: bool,
    },
    Undone,
    StatusChanged(Status),
    ConfigReloaded,
    ConfigError(String),
    ShortcutError {
        shortcut: &'static str,
        error: String,
    },
}

pub type EngineListener = Rc<dyn Fn(EngineEvent)>;

struct Cycle {
    guard: i64,
    snapshot: ClipSnapshot,
    restore: bool,
    generation: u32,
    decision: u64,
}

struct LastConversion {
    original: ClipSnapshot,
    /// Change count after the original was put back, if it was.
    restored_change: Option<i64>,
}

struct Inner<P: Platform + 'static> {
    platform: Rc<P>,
    me: Weak<RefCell<Inner<P>>>,
    config: Config,
    rules: Vec<CompiledRule>,
    labels: Labels,
    foreground: Option<ForegroundInfo>,
    rule: Option<usize>,
    pause: PauseState,
    pause_generation: u32,
    intercepting: bool,
    cycle: Option<Cycle>,
    last: Option<LastConversion>,
    timeline: VecDeque<Decision>,
    next_id: u64,
    notified_apps: HashSet<String>,
    listener: Option<EngineListener>,
    outbox: Vec<EngineEvent>,
    config_file: Option<(PathBuf, Option<SystemTime>)>,
    last_status: Option<Status>,
}

/// The Colaí engine. Single-threaded: create and use it on the platform's event-loop
/// thread. Cheap to clone (shared handle).
pub struct Engine<P: Platform + 'static> {
    inner: Rc<RefCell<Inner<P>>>,
}

impl<P: Platform + 'static> Clone for Engine<P> {
    fn clone(&self) -> Self {
        Engine {
            inner: self.inner.clone(),
        }
    }
}

/// Runs `f` on the engine, then delivers queued events with nothing borrowed, so
/// listeners may call back into the engine.
fn run<P: Platform + 'static, R>(
    cell: &Rc<RefCell<Inner<P>>>,
    f: impl FnOnce(&mut Inner<P>) -> R,
) -> R {
    let (result, events, listener) = {
        let mut inner = cell.borrow_mut();
        let result = f(&mut inner);
        inner.emit_status_if_changed();
        (
            result,
            std::mem::take(&mut inner.outbox),
            inner.listener.clone(),
        )
    };
    if let Some(listener) = listener {
        for event in events {
            listener(event);
        }
    }
    result
}

fn run_weak<P: Platform + 'static>(weak: &Weak<RefCell<Inner<P>>>, f: impl FnOnce(&mut Inner<P>)) {
    if let Some(cell) = weak.upgrade() {
        run(&cell, f);
    }
}

impl<P: Platform + 'static> Engine<P> {
    pub fn new(platform: Rc<P>, config: Config, labels: Labels) -> Result<Self, ConfigError> {
        config.validate()?;
        let inner = Rc::new_cyclic(|me| {
            RefCell::new(Inner {
                platform: platform.clone(),
                me: me.clone(),
                rules: compile_rules(&config),
                config,
                labels,
                foreground: None,
                rule: None,
                pause: PauseState::Active,
                pause_generation: 0,
                intercepting: false,
                cycle: None,
                last: None,
                timeline: VecDeque::new(),
                next_id: 1,
                notified_apps: HashSet::new(),
                listener: None,
                outbox: Vec::new(),
                config_file: None,
                last_status: None,
            })
        });
        let weak = Rc::downgrade(&inner);
        platform.set_event_handler(Rc::new(move |event| run_weak(&weak, |e| e.handle(event))));
        run(&inner, |e| {
            e.register_shortcuts();
            e.foreground = e.platform.foreground();
            e.reevaluate();
        });
        Ok(Engine { inner })
    }

    /// Events for the UI (tray, notifications). Replaces any previous listener.
    pub fn set_listener(&self, listener: EngineListener) {
        self.inner.borrow_mut().listener = Some(listener);
    }

    /// Localised words for the converters (e.g. after a language change).
    pub fn set_labels(&self, labels: Labels) {
        self.inner.borrow_mut().labels = labels;
    }

    pub fn platform(&self) -> Rc<P> {
        self.inner.borrow().platform.clone()
    }

    pub fn config(&self) -> Config {
        self.inner.borrow().config.clone()
    }

    /// Applies a new configuration (already parsed). Invalid configs are rejected and
    /// the current one is kept.
    pub fn set_config(&self, config: Config) -> Result<(), ConfigError> {
        config.validate()?;
        run(&self.inner, |e| e.apply_config(config));
        Ok(())
    }

    /// Reloads `path` whenever it changes on disk (polled every 2 s).
    pub fn watch_config_file(&self, path: PathBuf) {
        let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        run(&self.inner, |e| {
            e.config_file = Some((path, mtime));
            e.schedule_config_poll();
        });
    }

    /// Pauses for `duration`, or until [`Engine::resume`] when `None`.
    pub fn pause(&self, duration: Option<Duration>) {
        run(&self.inner, |e| e.pause(duration));
    }

    pub fn resume(&self) {
        run(&self.inner, |e| e.resume());
    }

    pub fn toggle_pause(&self) {
        run(&self.inner, |e| e.toggle_pause());
    }

    /// Undoes the last conversion in the app in front and pastes the original instead.
    pub fn undo_last(&self) {
        run(&self.inner, |e| e.undo_last());
    }

    /// Re-checks permissions and the app in front (e.g. after Accessibility was granted).
    pub fn refresh(&self) {
        run(&self.inner, |e| {
            e.foreground = e.platform.foreground();
            e.reevaluate();
        });
    }

    pub fn status(&self) -> Status {
        self.inner.borrow().status()
    }

    /// Latest decisions, oldest first.
    pub fn timeline(&self) -> Vec<Decision> {
        self.inner.borrow().timeline.iter().cloned().collect()
    }
}

impl<P: Platform + 'static> Inner<P> {
    fn handle(&mut self, event: PlatformEvent) {
        match event {
            PlatformEvent::Foreground(fg) => {
                self.foreground = Some(fg);
                self.reevaluate();
            }
            PlatformEvent::Hotkey(HotkeyId::PASTE) => self.on_paste(),
            PlatformEvent::Hotkey(HOTKEY_PASTE_RAW) => self.paste_raw(),
            PlatformEvent::Hotkey(HOTKEY_UNDO) => self.undo_last(),
            PlatformEvent::Hotkey(HOTKEY_TOGGLE_PAUSE) => self.toggle_pause(),
            PlatformEvent::Hotkey(_) => {}
            PlatformEvent::ClipboardRead {
                flavor,
                change_count,
            } => self.on_read(flavor, change_count),
            PlatformEvent::KeyboardLayoutChanged => {}
        }
    }

    fn status(&self) -> Status {
        Status {
            pause: self.pause,
            rule: self.rule.map(|i| self.rules[i].name.clone()),
            intercepting: self.intercepting,
            accessibility: self.platform.permissions().accessibility,
        }
    }

    fn emit_status_if_changed(&mut self) {
        let status = self.status();
        if self.last_status.as_ref() != Some(&status) {
            self.last_status = Some(status.clone());
            self.outbox.push(EngineEvent::StatusChanged(status));
        }
    }

    /// Re-matches the rule for the app in front and (un)registers ⌘V accordingly.
    fn reevaluate(&mut self) {
        self.rule = self
            .foreground
            .as_ref()
            .and_then(|fg| self.rules.iter().position(|r| r.matches(fg)));
        let want = self.pause == PauseState::Active
            && self.rule.is_some()
            && self.platform.permissions().accessibility
            && !self.platform.secure_input_active();
        match self.platform.set_paste_intercept(want) {
            Ok(()) => self.intercepting = want,
            Err(e) => {
                self.intercepting = false;
                self.outbox.push(EngineEvent::ShortcutError {
                    shortcut: "paste",
                    error: e.to_string(),
                });
            }
        }
    }

    fn register_shortcuts(&mut self) {
        let list = self.config.shortcut_list();
        for ((name, value), id) in
            list.into_iter()
                .zip([HOTKEY_PASTE_RAW, HOTKEY_UNDO, HOTKEY_TOGGLE_PAUSE])
        {
            self.platform.unregister_hotkey(id);
            if value.is_empty() {
                continue;
            }
            let result = value
                .parse::<Accelerator>()
                .and_then(|acc| self.platform.register_hotkey(id, acc));
            if let Err(e) = result {
                self.outbox.push(EngineEvent::ShortcutError {
                    shortcut: name,
                    error: e.to_string(),
                });
            }
        }
    }

    fn apply_config(&mut self, config: Config) {
        self.rules = compile_rules(&config);
        self.config = config;
        self.register_shortcuts();
        self.reevaluate();
        self.outbox.push(EngineEvent::ConfigReloaded);
    }

    fn schedule_config_poll(&mut self) {
        let weak = self.me.clone();
        self.platform.schedule(
            CONFIG_POLL,
            Box::new(move || run_weak(&weak, |e| e.poll_config())),
        );
    }

    fn poll_config(&mut self) {
        let Some((path, seen)) = self.config_file.clone() else {
            return;
        };
        let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        if mtime != seen {
            self.config_file = Some((path.clone(), mtime));
            match std::fs::read_to_string(&path)
                .map_err(|e| ConfigError::Io(e.to_string()))
                .and_then(|text| Config::parse(&text))
            {
                Ok(config) if config != self.config => self.apply_config(config),
                Ok(_) => {}
                Err(e) => self.outbox.push(EngineEvent::ConfigError(e.to_string())),
            }
        }
        self.schedule_config_poll();
    }

    // ----- pause -----

    fn pause(&mut self, duration: Option<Duration>) {
        self.pause_generation += 1;
        self.pause = match duration {
            Some(d) => {
                let generation = self.pause_generation;
                let weak = self.me.clone();
                self.platform.schedule(
                    d,
                    Box::new(move || {
                        run_weak(&weak, |e| {
                            if e.pause_generation == generation {
                                e.resume();
                            }
                        })
                    }),
                );
                PauseState::PausedUntil(SystemTime::now() + d)
            }
            None => PauseState::Paused,
        };
        self.reevaluate();
    }

    fn resume(&mut self) {
        self.pause_generation += 1;
        self.pause = PauseState::Active;
        self.reevaluate();
    }

    fn toggle_pause(&mut self) {
        if self.pause == PauseState::Active {
            self.pause(None)
        } else {
            self.resume()
        }
    }

    // ----- paste pipeline -----

    fn record(
        &mut self,
        outcome: Outcome,
        start: Option<Instant>,
        fill: impl FnOnce(&mut Decision),
    ) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let mut d = Decision {
            id,
            at: SystemTime::now(),
            app: self.foreground.as_ref().and_then(|f| f.bundle_id.clone()),
            rule: self.rule.map(|i| self.rules[i].name.clone()),
            outcome,
            score: None,
            input_chars: 0,
            output_bytes: 0,
            total_ms: start.map_or(0.0, |s| s.elapsed().as_secs_f64() * 1000.0),
            reads: 0,
            restored: None,
        };
        fill(&mut d);
        if self.timeline.len() == TIMELINE_LEN {
            self.timeline.pop_front();
        }
        self.outbox.push(EngineEvent::Decision(d.clone()));
        self.timeline.push_back(d);
        id
    }

    fn decision_mut(&mut self, id: u64) -> Option<&mut Decision> {
        self.timeline.iter_mut().rev().find(|d| d.id == id)
    }

    fn pass(&mut self, reason: PassReason, start: Instant, score: Option<f32>, chars: usize) {
        self.platform.post_paste();
        self.record(Outcome::PassedThrough(reason), Some(start), |d| {
            d.score = score;
            d.input_chars = chars;
        });
    }

    fn on_paste(&mut self) {
        let start = Instant::now();
        let Some(rule) = self.rule.map(|i| self.rules[i].clone()) else {
            return self.pass(PassReason::NoRule, start, None, 0);
        };
        if self.pause != PauseState::Active {
            return self.pass(PassReason::Paused, start, None, 0);
        }
        if self.platform.secure_input_active() {
            return self.pass(PassReason::SecureInput, start, None, 0);
        }
        let peek = self.platform.clipboard_peek();
        let reason = match &peek.text {
            None => Some(PassReason::NoText),
            Some(_) if peek.sensitive => Some(PassReason::Sensitive),
            Some(_) if peek.ours => Some(PassReason::AlreadyConverted),
            Some(_) if peek.has_rich => Some(PassReason::HasRichText),
            Some(_) if matches!(rule.format, Format::Passthrough) => {
                Some(PassReason::PassthroughProfile)
            }
            Some(_) => None,
        };
        let text = match (reason, peek.text) {
            (None, Some(text)) => text,
            (reason, text) => {
                let chars = text.map_or(0, |t| t.chars().count());
                return self.pass(reason.unwrap_or(PassReason::NoText), start, None, chars);
            }
        };
        let chars = text.chars().count();
        let score = if rule.always_convert {
            None
        } else {
            let s = detect(&text);
            if !s.is_markdown(self.config.sensitivity) {
                return self.pass(PassReason::NotMarkdown, start, Some(s.value), chars);
            }
            Some(s.value)
        };

        let snapshot = self.platform.clipboard_snapshot();
        let labels = &self.labels;
        let Ok(out) = catch_unwind(AssertUnwindSafe(|| convert(&text, &rule.format, labels)))
        else {
            return self.pass(PassReason::ConverterPanicked, start, score, chars);
        };
        if start.elapsed() > WATCHDOG {
            return self.pass(PassReason::Watchdog, start, score, chars);
        }

        // A previous cycle still pending can't restore anymore (its guard is stale).
        self.cycle = None;
        let guard = self.platform.clipboard_write_lazy(&out);
        self.platform.post_paste();

        let output_bytes = out.plain.len() + out.html.as_ref().map_or(0, String::len);
        let decision = self.record(
            Outcome::Converted {
                profile: rule.profile.clone(),
            },
            Some(start),
            |d| {
                d.score = score;
                d.input_chars = chars;
                d.output_bytes = output_bytes;
            },
        );
        self.last = Some(LastConversion {
            original: snapshot.clone(),
            restored_change: None,
        });
        self.cycle = Some(Cycle {
            guard,
            snapshot,
            restore: rule.restore_clipboard,
            generation: 0,
            decision,
        });

        let weak = self.me.clone();
        self.platform.schedule(
            RESTORE_CAP,
            Box::new(move || run_weak(&weak, |e| e.finish(guard))),
        );

        let app = self.foreground.as_ref().and_then(|f| f.bundle_id.clone());
        let notify = match self.config.notify {
            NotifyPolicy::Every => true,
            NotifyPolicy::Never => false,
            NotifyPolicy::FirstPerApp => self.notified_apps.insert(app.clone().unwrap_or_default()),
        };
        self.outbox.push(EngineEvent::Converted {
            rule: rule.name,
            app,
            notify,
        });
    }

    fn on_read(&mut self, _flavor: ClipFlavor, change_count: i64) {
        let Some(cycle) = self.cycle.as_mut().filter(|c| c.guard == change_count) else {
            return;
        };
        cycle.generation += 1;
        let (generation, guard, decision) = (cycle.generation, cycle.guard, cycle.decision);
        if let Some(d) = self.decision_mut(decision) {
            d.reads += 1;
            let d = d.clone();
            self.outbox.push(EngineEvent::Decision(d));
        }
        let weak = self.me.clone();
        self.platform.schedule(
            RESTORE_DEBOUNCE,
            Box::new(move || {
                run_weak(&weak, |e| {
                    if e.cycle
                        .as_ref()
                        .is_some_and(|c| c.guard == guard && c.generation == generation)
                    {
                        e.finish(guard);
                    }
                })
            }),
        );
    }

    /// Ends the conversion cycle `guard`: puts the original back (if the profile says so
    /// and the user hasn't copied anything since).
    fn finish(&mut self, guard: i64) {
        let Some(cycle) = self.cycle.take_if(|c| c.guard == guard) else {
            return;
        };
        if !cycle.restore {
            return;
        }
        let restored = match self
            .platform
            .clipboard_restore(&cycle.snapshot, cycle.guard)
        {
            RestoreOutcome::Restored { change_count } => {
                if let Some(last) = &mut self.last {
                    last.restored_change = Some(change_count);
                }
                true
            }
            RestoreOutcome::SkippedChanged => false,
        };
        if let Some(d) = self.decision_mut(cycle.decision) {
            d.restored = Some(restored);
            let d = d.clone();
            self.outbox.push(EngineEvent::Decision(d));
        }
    }

    fn paste_raw(&mut self) {
        let start = Instant::now();
        // If our conversion is still on the clipboard, put the original back first.
        if let Some(guard) = self.cycle.as_ref().map(|c| c.guard) {
            self.finish(guard);
        }
        self.platform.post_paste();
        self.record(Outcome::PastedRaw, Some(start), |_| {});
    }

    fn undo_last(&mut self) {
        // Finish a pending cycle first so the original is back (and recorded as such).
        if let Some(guard) = self.cycle.as_ref().map(|c| c.guard) {
            self.finish(guard);
        }
        let Some(last) = self.last.take() else {
            self.record(Outcome::NothingToUndo, None, |_| {});
            return;
        };
        let change_count = self.platform.clipboard_change_count();
        self.platform.post_undo();
        if last.restored_change == Some(change_count) {
            // The original is what's on the clipboard: undo, then paste it.
            let platform = self.platform.clone();
            self.platform
                .schedule(UNDO_PASTE_DELAY, Box::new(move || platform.post_paste()));
        } else {
            // The user copied something else since: put the original on the clipboard
            // just for this paste, then give them back what they had.
            let current = self.platform.clipboard_snapshot();
            if let RestoreOutcome::Restored { change_count: ours } = self
                .platform
                .clipboard_restore(&last.original, change_count)
            {
                let platform = self.platform.clone();
                self.platform
                    .schedule(UNDO_PASTE_DELAY, Box::new(move || platform.post_paste()));
                let platform = self.platform.clone();
                self.platform.schedule(
                    UNDO_PASTE_DELAY + UNDO_RESTORE_DELAY,
                    Box::new(move || {
                        platform.clipboard_restore(&current, ours);
                    }),
                );
            }
        }
        self.record(Outcome::Undone, None, |_| {});
        self.outbox.push(EngineEvent::Undone);
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
