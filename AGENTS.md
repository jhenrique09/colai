# Agent guidelines

This file defines the working rules for automated contributors. Human contributors
should read [CONTRIBUTING.md](CONTRIBUTING.md), which covers the same invariants.

Read [docs/PLAN.md](docs/PLAN.md) (the design and the phases) before changing
behavior, and [docs/fidelity-matrix.md](docs/fidelity-matrix.md) before changing a
renderer or a preset.

## Language

- Write all source code, identifiers, comments, configuration keys, filenames,
  commit messages, and documentation in English.
- User-facing strings live in `locales/{en,pt-BR}/*.ftl`, never hard-coded; both
  languages always have the same keys.
- Conversation with the project owner may be in Portuguese.

## Current scope

- macOS 13 or later only. The `Platform` trait keeps other backends possible;
  Windows notes are in Appendix A of `docs/PLAN.md`. Do not add partial
  implementations of future work.
- Phases 0 to 5 of `docs/PLAN.md` are done; ideas go under "Future" there.

## Invariants

- **The user's ⌘V never breaks.** Every intercepted ⌘V ends in exactly one paste:
  the conversion, or the original on any error, panic or after the 300 ms
  watchdog (`crates/colai-engine/src/engine.rs`).
- **Never log, store, show or send clipboard contents or window titles.** Logs and
  the diagnostics keep app names, rule names, outcomes, sizes and timings. Window
  titles carry people's names and e-mail addresses.
- No telemetry. The only network access is the updater's anonymous request to the
  GitHub releases API (`app/src-tauri/src/updater.rs`); nothing else goes online.
- ⌘V is intercepted only while a monitored app is in front, with a hotkey; never
  install a keyboard event tap.
- The engine is single-threaded and `!Send`: it lives on the main thread. Tauri
  commands that reach it stay synchronous (Tauri runs those on the main thread).
- `colai-core` does no I/O and never panics on any input (`proptest` checks it).
- Use neutral paths in tracked files (`~`, `$HOME`), made-up text in fixtures and
  screenshots, and `example.com` addresses.
- `app/src/lib/api.ts` and `app/src-tauri/src/commands.rs` are one contract: change
  both together.

## Validation

Every commit must pass `tools/check.sh`. The project uses no Git hooks, so run it
yourself before each commit and do not commit while it fails. A change in behavior
comes with tests in the same commit.

What needs a real Mac, real apps and the Accessibility permission (pasting into
Teams or WhatsApp) is an owner action, listed in `docs/test-matrix.md`. An agent
may run the app with `COLAI_CONFIG` pointing to a temporary file, never against
the owner's real configuration, and may capture only Colaí's own window.

## Commits

- **Every change gets its own commit**, together with its tests and
  documentation, once `tools/check.sh` passes. Unrelated changes never share a
  commit; a fix found while working on something else is committed separately,
  first.
- English, imperative subject line under 72 characters, a body that says why.
- Do not push, tag, or rewrite published history unless the owner asks.
