# Contributing

## Setup

```bash
cd app && pnpm install     # once
pnpm tauri dev             # the app; the settings UI reloads live
pnpm dev                   # the settings UI alone, in a browser, against a mock backend
tools/check.sh             # before every commit
```

You need Rust stable (the version is pinned by `rust-toolchain.toml`), Node.js
20.19 or later, pnpm 10 and python3. The checks run on a fresh clone; on Linux
they skip the macOS app crate, on a Mac they cover everything.

`tools/check.sh` runs the repository guard and its tests, a syntax check of every
shell script, the UI's type check, build and translation check, `cargo fmt
--check`, `cargo clippy -D warnings` and the full test suite. The project uses no
Git hooks: run it yourself before every commit, and do not commit while it fails.

## Where things are

| Path | Contents |
| --- | --- |
| `crates/colai-core` | Pure Rust, no I/O: the markdown parser, detection, and the HTML, WhatsApp and plain-text renderers, with golden tests |
| `crates/colai-platform` | The `Platform` trait and its macOS backend: focused app and window title, the scoped ⌘V hotkey, the lazy clipboard |
| `crates/colai-engine` | Rules, the paste pipeline and its safety invariants, clipboard restore, undo, pause, `config.toml`; tested against a fake platform |
| `app/src-tauri` | The Tauri app: menu bar, notifications, the commands the UI calls, logs |
| `app/src` | The settings window (Svelte 5); `app/src/lib/api.ts` is the contract with `commands.rs` |
| `locales/` | Every user-facing string, in English and Brazilian Portuguese (Fluent) |
| `spikes/` | The throwaway programs that answered the go/no-go questions of Phase 0 |
| `tools/` | The check suite, the repository guard, packaging |
| `docs/` | The design, the measurements, the manual test matrix; `docs/README.md` is the index |

## What a change needs

- Tests for every change in behavior, in the same commit. A renderer change
  updates the golden files (`cargo insta review`); a detection change keeps the
  corpus in `crates/colai-core/tests/corpus` at 100%.
- User-facing text in both `locales/en` and `locales/pt-BR`, with the same keys
  (`pnpm check-i18n` checks).
- English everywhere else: code, comments, documentation, commit messages.
- A record under `docs/` when the change rests on how an app behaves: what was
  pasted, into which app and version, and what it showed. Use made-up text.
- For a change to what gets pasted, a manual pass over the affected rows of
  [docs/test-matrix.md](docs/test-matrix.md).

## What never goes in

- Clipboard contents or window titles in logs, the diagnostics, error messages or
  test fixtures taken from real use. Colaí's promise is that what people copy
  stays theirs.
- Network access beyond the updater's request to GitHub's releases API.
- Credentials, signing certificates, real home paths, real names or e-mail
  addresses, screenshots of real conversations.

The repository guard (`tools/repo_guard.py`) rejects secrets, home paths and
e-mail addresses mechanically.

## Pull requests

1. For anything larger than a small fix, open an issue or a discussion first, so
   that the approach is agreed on before the work.
2. Fork the repository and work on a branch named for the change.
3. Run `tools/check.sh` before each commit. The same suite runs on every pull
   request and must pass before a merge.
4. Open the pull request and fill in its template. Every pull request is reviewed
   by the maintainer; `main` takes no direct pushes from contributors and no force
   pushes.
5. Answer the review with new commits; resolve every conversation. Pull requests
   are merged by rebase, which keeps each commit, or squashed when they hold one
   change.

Good places to begin are the issues labelled
[good first issue](https://github.com/jhenrique09/colai/labels/good%20first%20issue)
and [help wanted](https://github.com/jhenrique09/colai/labels/help%20wanted). A new
app preset, or a fidelity report for an app you use, is a welcome first
contribution. Taking part means following the [code of conduct](CODE_OF_CONDUCT.md).
Report a security problem privately, as [SECURITY.md](SECURITY.md) says, never in
an issue.

## Commits

Every change gets its own commit: each feature, fix, refactor, or documentation
change is committed once it is complete and `tools/check.sh` passes, together with
its tests. Unrelated changes never share a commit.

```
Add a preset for Telegram Desktop

Telegram renders pasted HTML bold and italics but drops tables, so the
preset uses monospace tables (tested with Telegram 12.1, see the
fidelity matrix).
```

An imperative subject line under 72 characters, and a body that says why.

## Releases

Maintainers release by pushing a tag `v<version>` (`v0.2.0`, `v0.3.0-beta.1`). The
release workflow builds the universal app on a GitHub-hosted Mac, runs the
checks, and publishes the `.dmg`, a `.zip` of the app and their checksums. A
branch `ci/<anything>` runs the same build without publishing.
