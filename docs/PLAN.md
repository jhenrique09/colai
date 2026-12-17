# Design and implementation plan

> *Cola aí, do jeito certo.* / *Paste it right.*
>
> Menu-bar app (macOS) that intercepts Cmd+V in configured apps
> and converts markdown on the clipboard into the format that app understands (rich HTML for Teams/Outlook,
> its own syntax for WhatsApp, etc.), with a notification on every conversion.

## 1. Decisions made

| Topic | Decision |
|---|---|
| Platforms | **macOS only for now.** Windows and Linux come later; the `Platform` layer is isolated so other backends can be added (Windows first, X11 later). The Windows research notes are in Appendix A. |
| Language | Rust (workspace with several crates). |
| Settings UI | Tauri v2 + Svelte. The window only exists while it is open and is destroyed when closed. |
| Trigger | Intercept Cmd+V (option C), **scoped**: only while a monitored app is in focus. |
| Rules | By process (bundle id) **and** by window title (Teams/WhatsApp in the browser), already in v1. |
| Languages | pt-BR and en from the first commit (Fluent, a single catalog shared between Rust and Svelte). |
| Distribution | Open source (MIT) on GitHub. Releases are built by GitHub Actions on a GitHub-hosted Mac (universal `.app` + `.dmg`), signed ad hoc for now; the workflow signs with a Developer ID and notarizes as soon as the secrets exist. |
| Network | Only the update check: an anonymous request to this repository's GitHub releases (at start and every 6 h, can be turned off). No telemetry. Clipboard content never leaves the machine and never goes to the log. |
| Name | **Colaí**, always with the accent when shown to the user (so it is not read as "AI"). Technical identifiers without the accent: `colai`. |

### Identity

| Where | Form |
|---|---|
| Display name (`CFBundleDisplayName`, menu bar, notifications, window) | **Colaí** |
| Bundle id / Tauri identifier | `dev.colai.app` |
| Executable, crates, config folder, logs | `colai`, `colai-core`, `Colai/` |
| Local signing certificate | `Colai Dev` |
| Tagline | pt: "Cola aí, do jeito certo." / en: "Paste it right." |
| Icon (draft) | a markdown `*` turning into a drop of glue |

## 2. Architecture

```
colai/
├─ Cargo.toml                    # workspace
├─ crates/
│  ├─ colai-core/              # pure, no I/O: parse, detection, renderers
│  ├─ colai-platform/          # Platform trait + macos/ impl (other backends in the future)
│  └─ colai-engine/            # rules, paste pipeline, restore, config
├─ app/
│  ├─ src-tauri/                 # menu bar, notifications, IPC commands, i18n on the Rust side
│  └─ src/                       # Svelte: settings screens
├─ locales/
│  ├─ pt-BR/*.ftl
│  └─ en/*.ftl
└─ docs/ (test matrix, spike notes)
```

### 2.1 `colai-core`
- **Parser:** `pulldown-cmark` with GFM (tables, strikethrough, task lists).
- **Detection:** `detect(text) -> Score`. Scores structural events (headings, lists with 2 or more items, emphasis, code blocks, tables, links, blockquotes), weights by text length and compares against a threshold (sensitivity low/medium/high).
- **Renderers** (`trait Renderer { fn render(&Ast, &Options) -> Output }`):
  - `html`: "chat-safe" HTML, with options:
    - `headings: native | bold`
    - `tables: html | monospace`
    - `nested_lists: native | flatten`
    - `code: pre | inline-styled`
    - task list → ☐/☑
  - `whatsapp`:
    - `*negrito*`, `_itálico_`, `~riscado~`, `` `inline` ``, ```` ``` ```` for blocks, `> `, `- `, `1. `
    - heading → `*TÍTULO*` (optional uppercase)
    - link → `texto (url)`, or just the url when the text is the same as it
    - image → `[imagem: alt] url`
    - table → monospaced block aligned with `unicode-width`, or a `campo: valor` list
    - intraword emphasis is removed, because WhatsApp does not render it
    - literal `*` `_` `~` `` ` `` that could form a pair become look-alikes (`∗` `ˍ` `∼` `ˋ`). Invisible characters (U+200B) do **not** work: WhatsApp formats anyway (validated in the spike)
  - `plain`: strips the markdown and preserves the structure (list markers, line breaks).
  - `passthrough`: leaves the text untouched.
- `Output { plain: String, html: Option<String> }`. HTML always comes with a plain-text alternative.

### 2.2 `colai-platform`
```rust
trait Platform {
    fn foreground(&self) -> ForegroundInfo;              // process, bundle id, pid, title
    fn watch_foreground(&self, tx: Sender<FgEvent>);    // app switch + title change
    fn set_paste_intercept(&self, on: bool);            // registers/unregisters Cmd+V
    fn clipboard_snapshot(&self) -> ClipSnapshot;       // ALL types of all items (for restoring), text, sensitive flags
    fn clipboard_write_lazy(&self, out: Output, on_read: Callback); // on-demand provision
    fn clipboard_restore(&self, snap: ClipSnapshot, guard: SeqNo);
    fn post_paste(&self);                               // synthetic Cmd+V
    fn post_undo(&self);
    fn running_apps(&self) -> Vec<AppInfo>;             // for the picker in the UI (with icon)
    fn permissions(&self) -> PermissionState;
}
```

> **Implemented (Phase 2):** `crates/colai-platform`. Differences from the sketch above: clipboard reads, hotkeys and focus/title changes arrive as `PlatformEvent` in a single handler (on the main thread), instead of a `Sender`/callback per call; there is a `clipboard_peek` (cheap) separate from `clipboard_snapshot` (all types of all items); generic shortcuts via `register_hotkey(id, Accelerator)`; `schedule(delay, task)` for the engine timers. Manual test: `cargo run -p colai-platform --example smoke`.

The trait stays generic (no AppKit types in the signature) so a Windows backend can be added later without touching the engine.

**macOS** (`objc2`, `objc2-app-kit`, FFI to Carbon, AX and CoreGraphics):
- Focus: `NSWorkspace.didActivateApplicationNotification` (no permission needed).
- Title: `AXObserver` with `kAXFocusedWindowChangedNotification` + `kAXTitleChangedNotification` on the focused app (Accessibility). Before matching rules, strip bidi marks (U+200E/U+200F, U+202A–U+202E, U+2066–U+2069): WhatsApp Desktop prefixes its name and title with U+200E.
- Interception: `RegisterEventHotKey` for ⌘V **only while the focused app matches a rule** (a Carbon hotkey needs no permission). Before that, evaluate the `global-hotkey` crate (the same one Tauri uses), which already registers and unregisters dynamically.
- Re-post: `CGEventPost` of ⌘V (needs Accessibility).
- Clipboard: `NSPasteboardItem` with a *data provider* (the app only receives the data when it reads, and that produces the callback that triggers the restore). Also writes `org.nspasteboard.TransientType` so clipboard managers ignore the intermediate version.
- Keyboard layout: map the character "v" to a keycode via `UCKeyTranslate` and remap when the layout changes (Dvorak etc.).
- All Cocoa/Carbon work runs on the main thread (via Tauri's `run_on_main_thread`).

### 2.3 `colai-engine`
Pipeline on receiving the intercepted Cmd+V:

```
1. clipboard snapshot
2. pass-through (paste the original untouched) if:
   - paused | sensitive content | already has HTML/RTF | score below threshold
   - secure input active | no Accessibility permission
3. convert with the rule's profile (budget: < 5 ms for 100 KB)
4. write the Output on demand, marked as transient
5. unregister the hotkey → post_paste → register again
6. restore: 150 ms debounce after the app's last read, 2 s cap;
   only restore if the changeCount is still ours (don't overwrite a new copy by the user)
7. notification + store the "last conversion" (for undo)
```

**Safety invariant: the user's Cmd+V must never break.** Any error, or more than 300 ms in steps 2–4, aborts and pastes the original. The app never registers the interception if it cannot re-post the key (no Accessibility permission, or secure input active).

### 2.4 Configuration
TOML at `~/Library/Application Support/Colai/config.toml`, versioned (`schema = 1`, with migrations) and reloaded live (`notify`).

```toml
schema = 1
language = "auto"          # auto | pt-BR | en
sensitivity = "medium"
notify = "every"           # every | first-per-app | never
launch_at_login = true

[shortcuts]
paste_raw = "CmdOrCtrl+Alt+Shift+V"   # paste without converting
undo_last = "CmdOrCtrl+Alt+Z"         # undo in the app and paste the original
toggle_pause = "CmdOrCtrl+Alt+P"

[[rules]]
name = "Teams"
enabled = true
match = { mac_bundle = "com.microsoft.teams2" }
profile = "teams"

[[rules]]
name = "WhatsApp Web"
match = { process = ["Google Chrome", "Microsoft Edge", "Safari"], title_contains = "WhatsApp" }
profile = "whatsapp"

[profiles.teams]
format = "html"
options = { headings = "bold", tables = "html" }
restore_clipboard = true
```

Shortcuts use Tauri's accelerator syntax (`CmdOrCtrl`), which becomes ⌘ on macOS and keeps the config portable. The `mac_bundle` key has a platform prefix so a future `win_exe` can be added without a migration.

Built-in presets (bundle ids are confirmed in the spike): Teams, Teams Web, WhatsApp, WhatsApp Web, Outlook, Slack.

## 3. Interface

**Menu bar:**
- status (Active/Paused)
- Pause 15 min / 1 h / until resumed
- Undo last conversion
- Settings…
- Quit

The icon changes with the state. Runs as `ActivationPolicy::Accessory` (no Dock icon).

**Settings window (Svelte):**
1. **Monitored apps.** List of rules with a toggle, profile and edit button. There are two ways to add one:
   - **Pick from running apps**, in a list with icons.
   - **Capture focused app**: a 3 s countdown, you click the app (or the browser tab) and the rule is filled in with process and title.
   - Manual editing is also possible: process, title (contains/regex) and profile.
2. **Formats/profiles.** Options for each renderer, with a **live preview**: paste some markdown and see each profile's output, with a "copy result" button.
3. **General.** Language, launch at login, notifications, detection sensitivity, shortcuts.
4. **Permissions.** Accessibility status, a button that opens the right System Settings pane, and automatic polling until the permission is granted.
5. **Diagnostics.** Timeline of the latest interceptions (app, rule, decision, reason, timings, size). **Never shows the content or the window title** (the Teams title includes participant names and the account e-mail). Button to open the logs folder.

**Onboarding** on first run: language → permission → choose presets → guided test.

## 4. i18n
- Single source: `locales/{pt-BR,en}/*.ftl` (Fluent).
- Rust: `fluent-templates` (menu bar, notifications, errors). Svelte: `@fluent/bundle`, importing the same `.ftl` files via Vite.
- Language detected by `sys-locale`, falling back to `en`. Changing the language takes effect immediately (the menu-bar menu is rebuilt).
- A CI test ensures the pt-BR and en keys are the same. Hard-coded strings in code are forbidden (checked by lint/grep in CI).

## 5. How each limitation is handled

| # | Limitation | Solution |
|---|---|---|
| 1 | Windows and Linux | Out of scope for now. The `Platform` trait isolates the code and allows new backends (Windows first, then X11). Windows research preserved in Appendix A. |
| 2 | Teams/WhatsApp in the browser | Rule by process + title (contains/regex). The title comes via AX (same permission already required). PWAs are covered by the title. "Capture focused app" button. |
| 3 | False positives | Structural score via the parser (not regex) with configurable sensitivity. Ignores anything that already has HTML/RTF. Shortcut to paste without converting, shortcut to undo (Cmd+Z in the app + paste the original), pause from the menu bar, and a rule can be set to "always convert". Labeled corpus of examples to measure precision. |
| 4 | Passwords/sensitive content | Pass-through if the clipboard has `org.nspasteboard.ConcealedType`/`TransientType`/`AutoGeneratedType`. The intermediate write is marked as transient. Logs never contain content. No network permission in Tauri. |
| 5 | Signing | Releases are built in CI and signed ad hoc for now (the TCC permission is tied to the code signature, so it may have to be granted again after an update); a Developer ID fixes that and is wired into the release workflow. For local builds, a self-signed certificate in the Keychain ("Colai Dev") + the fixed bundle id keeps the permission across rebuilds. Permission tests always on the packaged `.app` (`tauri build --debug`), because under `tauri dev` the permission would go to the terminal. The release workflow signs with a Developer ID and notarizes when its secrets are set. |
| 6 | Fidelity in Teams | Fidelity matrix spike (Teams desktop/web, Outlook, WhatsApp desktop/web × each markdown construct). The HTML renderer has per-construct options, and the presets use whatever survived the test. Golden tests (`insta`) freeze the output. |
| 7 | Race when restoring the clipboard | On-demand provision (the `NSPasteboardItem` data provider) tells **when** the app read. Restores after the debounce, only if the `changeCount` is still ours, with a 2 s cap. Can be turned off per rule. |
| + | Keyboard monitoring / EDR | No CGEventTap: the hotkey is registered only while a monitored app is in focus. This way the app does not observe the whole keyboard. |
| + | Hook disabled by timeout | Does not apply to hotkeys. The pipeline has a 300 ms watchdog that falls back to pasting the original. |
| + | Secure input | Detected; the app does not intercept in that case, which avoids breaking paste. |

## 6. Phases

**Phase 0 — Spikes (go/no-go).** ✅ Throwaway binaries in `spikes/`:
1. ⌘V via scoped `RegisterEventHotKey` + `CGEventPost` in Teams, WhatsApp and Chrome. Measure latency. *Fallback, if it fails:* an active CGEventTap that rewrites the clipboard and lets the event through.
2. Timing of the `NSPasteboardItem` data provider when read by Teams, WhatsApp and Chrome.
3. Fidelity matrix: paste the test HTML and WhatsApp text into each app and record the results in [`fidelity-matrix.md`](fidelity-matrix.md).
4. Confirm the real bundle ids and titles (Teams, WhatsApp, Outlook).

**Phase 1 — `colai-core`.** ✅ Parser, detection, the 4 renderers, golden tests, `proptest` (no input causes a panic), detection corpus and benchmark.

**Phase 2 — macOS platform.** ✅ Focus/title, scoped interception, on-demand clipboard, permissions, running apps.

**Phase 3 — Engine + config.** ✅ *Implemented in `crates/colai-engine` (27 tests with `FakePlatform`). Hot reload by polling the mtime every 2 s (no `notify`: works with editors that replace the file). Manual test: `cargo run -p colai-engine --example headless`.* Rule matching, pipeline with invariants and watchdog, restore, undo, pause, TOML config with hot reload and migrations, presets.

**Phase 4 — Tauri app.** ✅ implemented (the full manual test is still pending). Backend in `app/src-tauri` (tray, notifications, the commands in `app/src/lib/api.ts`, a settings window that turns into a regular app while open, autostart only in release builds, `COLAI_CONFIG` for tests); Svelte UI in `app/src` with a mock mode for the browser; strings in `locales/*/{app,ui}.ftl`.
- Menu bar and notifications (`UNUserNotificationCenter` through `objc2-user-notifications`; `tauri-plugin-notification` posts through the deprecated `NSUserNotificationCenter`, which shows nothing on current macOS)
- autostart, single-instance (`tauri-plugin-autostart`, `tauri-plugin-single-instance`)
- Svelte screens, onboarding and complete i18n
- minimal capabilities and strict CSP

**Phase 5 — Hardening and packaging.** ✅ *Logs in `~/Library/Logs/Colai/` (`tracing`, daily files, 7 kept, content-free; "Open logs folder" in Diagnostics). `tools/check.sh` is the suite every commit passes; `.github/workflows/check.yml` runs it on Linux for every push and pull request (the macOS app crate is skipped there), and `release.yml` runs it in full on a GitHub-hosted Mac, then `tools/package-app.sh` builds the universal `.app`/`.dmg` and a tag publishes them. Ad hoc signature until there is a Developer ID: after an update the Accessibility permission may have to be granted again. `tools/repo_guard.py` keeps secrets, home paths and e-mail addresses out of the public repository.*
- Rotating logs (`tracing`, no content) and diagnostics screen
- `.dmg`/`.app`, built in CI
- Manual test checklist ([`test-matrix.md`](test-matrix.md)) and CI (GitHub Actions)
- Open-source repository: README, contributing guide, code of conduct, security policy, issue and pull request templates

**After Phase 5 — Telegram, e-mail apps and updates.** ✅ *Config schema 2 (a migration adds the new presets to existing configs, keeping the user's own rules and profiles).*
- `format = "telegram"`: Telegram's own markers (`**bold**`, `__italic__`, `~~strike~~`, `` `code` ``, `•` bullets), which Telegram applies when the message is sent, plus an HTML copy for builds that keep pasted formatting (`rich_text`). Literal doubled markers become look-alikes.
- Presets for Telegram (desktop and web), Apple Mail, Spark, eM Client, Thunderbird, Airmail, Mimestream, Canary Mail, Gmail and Outlook on the web (profile `email`: HTML). Bundle ids from public catalogs; app names as a fallback.
- Updater modelled on cs2metal's: GitHub releases API, `Colai-<version>.zip` + `SHA256SUMS`, bundle id/version/signature checks, old app to the Trash, restart. Releases are signed with the project's self-signed certificate (a GitHub secret), so the Accessibility permission survives updates.

**Future (outside v1):** Windows backend (see Appendix A), actions inside the notification ("undo"), extra profiles (Slack mrkdwn, Telegram, Discord passthrough), Linux X11, public signing + auto-update.

## 7. Open risks (the spike answers them)

> **Answered in Phase 0 (17 December 2026): verdict GO.** Details in [`spikes.md`](spikes.md) and [`fidelity-matrix.md`](fidelity-matrix.md). Summary: the Carbon hotkey takes precedence over the menu's ⌘V; the re-post pastes 1× with no loop; Teams reads each type 1×; WhatsApp Desktop ignores HTML (text-only profile); `<h1>` in Teams comes out without bold (the preset uses bold headings or h1→h2). Pending: Outlook, Teams Web, WhatsApp Web and clipboard managers.

- Whether a Carbon hotkey for ⌘V takes precedence over the app's menu shortcut in all current macOS versions (expected: yes).
- Whether WhatsApp Desktop discards pasted HTML, and how to neutralize literal `*`/`_` without breaking formatting.
- Whether Teams reads the clipboard more than once (the debounce covers it).
- Clipboard managers that read the data even with TransientType, triggering the restore early (which is why the mitigation includes the `changeCount` and the cap).

## 8. Pending decisions (not blocking the start)
- ~~Notification default~~ Decided: on every conversion by default, with a switch to turn it off and an option for only the first time per app.

## Appendix A — Notes for a future Windows backend

Out of the current scope. Recorded here for when Windows comes back into the plan.

**Backend** (`windows` crate):
- Focus/title: `SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_NAMECHANGE)` with `WINEVENT_OUTOFCONTEXT`: no DLL injection and no admin.
- Process: `GetWindowThreadProcessId` → `QueryFullProcessImageNameW`. Handle the `ApplicationFrameHost.exe` case (packaged apps) by looking up the process of the `CoreWindow` child window.
- Interception: `RegisterHotKey(MOD_CONTROL|MOD_NOREPEAT, 'V')` **only while a monitored app is in focus**. Do **not** use `WH_KEYBOARD_LL`, which is what EDR/antivirus flags as a keylogger.
- Re-post: `SendInput` of Ctrl+V, with the hotkey unregistered while sending.
- Clipboard: *delayed rendering* (`SetClipboardData(fmt, NULL)` + `WM_RENDERFORMAT`) to know exactly when the app read. Formats `CF_UNICODETEXT` + `HTML Format` (CF_HTML with an offsets header, in UTF-8).
- Mark the intermediate write with `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory=0` and `CanUploadToCloudClipboard=0`.
- A dedicated thread with a message-only window and a message loop for hotkeys, WinEvents and clipboard ownership. `OpenClipboard` with retry and backoff.

**Differences to handle:**
- `ForegroundInfo` gains an `elevado` (elevated) field; elevated target app → pass-through and no interception (`SendInput` does not reach it).
- Sensitive content: pass-through if the clipboard has `ExcludeClipboardContentFromMonitorProcessing`/`CanIncludeInClipboardHistory=0`.
- The restore guard uses `GetClipboardSequenceNumber` instead of `changeCount`.
- Config at `%APPDATA%\Colai\config.toml`; rules gain `win_exe` (e.g. `ms-teams.exe`) and `msedge.exe` in the browser list.
- Distribution: a local build does not get the Mark-of-the-Web, so SmartScreen does not appear; NSIS/MSI installer.
- Spikes: `RegisterHotKey` Ctrl+V + `SendInput`, and delayed rendering with `ms-teams.exe`, WhatsApp and Edge/Chrome; confirm exe names and titles.
