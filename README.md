<p align="center">
  <img src="app/src-tauri/icons/128x128@2x.png" width="128" alt="Colaí icon: a clipboard with a markdown M and a down arrow">
</p>

<h1 align="center">Colaí</h1>

<p align="center"><b>Paste it right.</b> <i>Cola aí, do jeito certo.</i></p>

<p align="center">
  <a href="https://github.com/jhenrique09/colai/actions/workflows/check.yml"><img alt="Checks" src="https://github.com/jhenrique09/colai/actions/workflows/check.yml/badge.svg"></a>
  <a href="https://github.com/jhenrique09/colai/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/jhenrique09/colai?include_prereleases&label=release"></a>
  <a href="LICENSE"><img alt="Licence: MIT" src="https://img.shields.io/badge/licence-MIT-blue"></a>
  <img alt="Platform: macOS 13+" src="https://img.shields.io/badge/platform-macOS%2013%2B-black?logo=apple">
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-dea584?logo=rust">
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="docs/README.md">Documentation</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="SUPPORT.md">Help</a>
</p>

Copy an answer from ChatGPT, Claude or your editor, press **⌘V** in Teams,
WhatsApp, Telegram or your e-mail, and it arrives **formatted**: headings, bold,
lists, tables and code, instead of a wall of `**`, `##` and `|---|`.

Colaí is a small macOS menu bar app. It only steps in when you paste into an app
you chose, converts the markdown on the clipboard into what that app understands,
pastes, and puts your clipboard back.

| You copy | Teams and e-mail get | WhatsApp gets | Telegram gets |
| --- | --- | --- | --- |
| `## Plan` | a heading (bold text in Teams, which draws headings thin) | `*Plan*` | `**Plan**` |
| `**done**`, `_note_` | **done**, *note* | `*done*`, `_note_` | `**done**`, `__note__` |
| `- item` lists, nested | real lists | `- item` lists | `• item` lists |
| a markdown table | a real table | an aligned monospace table | an aligned monospace table |
| `` `code` `` and fenced blocks | code formatting | `` ```code``` `` | `` ```code``` `` |

Out of the box: **Teams**, **WhatsApp** and **Telegram** (desktop and in the
browser), **Apple Mail**, **Outlook**, **Spark**, **eM Client**, **Thunderbird**,
**Airmail**, **Mimestream**, **Canary Mail**, **Gmail** and **Outlook on the web**.
Any other app can be added from Settings, by picking it from the running apps.

> 🇧🇷 **Em português:** o Colaí converte o Markdown que você copia (do ChatGPT, do
> Claude, de um editor) no formato de cada app quando você cola com ⌘V: texto
> formatado no Teams e nos apps de e-mail, a sintaxe do WhatsApp no WhatsApp, a do
> Telegram no Telegram. O app inteiro está em português e em inglês.

<p align="center">
  <img src="docs/images/apps.png" width="49%" alt="Settings: the monitored apps (Teams, WhatsApp, WhatsApp Web, Teams Web, Outlook, Slack), each with its format">
  <img src="docs/images/formats.png" width="49%" alt="Settings: a format's options (headings, tables, nested lists, code blocks) with a live preview">
</p>

## Install

1. Download the `.dmg` from the [latest release](https://github.com/jhenrique09/colai/releases/latest)
   (macOS 13 or later, Apple silicon or Intel), open it and drag **Colaí** to
   **Applications**.
2. Open Colaí. It is signed with the project's own certificate, not an Apple
   Developer ID: the first time, macOS refuses to open it until you go to **System
   Settings → Privacy & Security** and click **Open Anyway**. Once.
3. The welcome window asks for the **Accessibility** permission. Colaí needs it to
   read the focused window's title (to tell WhatsApp Web from any other tab) and
   to paste for you.

Then copy some markdown and paste it into Teams or WhatsApp. A notification says
what happened and which shortcut undoes it.

**Updates** install themselves when you say so: the menu bar menu shows **Update
to …** when a new release is out. The download is checked against the release's
checksums and signature, the old version goes to the Trash, and Colaí restarts.
The Accessibility permission stays.

| Shortcut | Does |
| --- | --- |
| ⌘V | In a monitored app: paste, converted when the clipboard is markdown |
| ⌥⇧⌘V | Paste the original, without converting, once |
| ⌥⌘Z | Undo the last conversion: the app undoes the paste and gets the original |
| ⌥⌘P | Pause or resume Colaí |

All of them can be changed, or turned off, in **Settings → General**.

## How it works

- **Only where you want it.** ⌘V is intercepted only while one of your monitored
  apps is in front, through a system hotkey (no keyboard monitoring, no event tap).
  Everywhere else, ⌘V is untouched.
- **Only when it is markdown.** A structural score from a real markdown parser
  decides; plain prose, code and anything that already carries formatting paste as
  they are. The sensitivity is adjustable, and a rule can be set to always convert.
- **Your ⌘V never breaks.** Every intercepted ⌘V ends in exactly one paste: the
  conversion, or your original text if anything goes wrong or takes longer than
  300 ms.
- **Your clipboard comes back.** The converted text is offered to the target app
  on demand; once it has read it, the original is put back, unless you copied
  something else meanwhile. Clipboard managers are told to skip the temporary copy.
- **Browser tabs too.** A rule can match a window title, so WhatsApp Web and Teams
  in Chrome, Safari, Edge, Arc, Brave or Firefox get their own format.
- **Plain text config.** Everything lives in
  `~/Library/Application Support/Colai/config.toml`, commented, reloaded live when
  you edit it by hand.

The design, with every decision and what was measured, is in
[docs/PLAN.md](docs/PLAN.md). What each app actually renders is in
[docs/fidelity-matrix.md](docs/fidelity-matrix.md).

## Privacy

- **What you copy never leaves your Mac.** The only network request Colaí makes is
  the update check: an anonymous call to GitHub's releases API at start and every
  6 hours (turn it off in Settings → General). No telemetry, no accounts.
- **Nothing you copy is stored or logged.** The Diagnostics screen and the log files
  (`~/Library/Logs/Colai/`) keep app names, rule names, sizes and timings, never
  the text and never window titles (a Teams title holds people's names and your
  e-mail).
- **Passwords pass through.** Clipboard contents marked as concealed or transient
  by password managers are never converted, and nothing is intercepted while
  secure keyboard entry is on.

## Build from source

You need Rust (stable, through [rustup](https://rustup.rs)), Node.js 20.19 or later
and pnpm 10.

```bash
git clone https://github.com/jhenrique09/colai.git
cd colai/app
pnpm install
pnpm tauri dev            # the app, with the settings UI reloading live
```

`pnpm dev` alone serves the settings UI in a browser, against a mock backend.
`tools/check.sh` runs every check a commit must pass, and
`tools/package-app.sh` builds the universal `.app` and `.dmg` into `dist/`.

> [!TIP]
> Under `pnpm tauri dev` the Accessibility permission belongs to your terminal, not
> to Colaí. Set `COLAI_CONFIG=/tmp/colai/config.toml` to try things without
> touching your real configuration.

## Status

Colaí is young (version 0.x). Teams and WhatsApp desktop are tested; Telegram, the
e-mail apps, and the apps in the browser are configured but less tested, and
reports are welcome. Windows is planned (notes in
[docs/PLAN.md](docs/PLAN.md#appendix-a--notes-for-a-future-windows-backend)).

## Contributing

Bug reports, fidelity reports ("this app renders tables wrong") and pull requests
are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first; questions go to
[Discussions](https://github.com/jhenrique09/colai/discussions).

## Licence

[MIT](LICENSE). Colaí is not affiliated with Microsoft, Meta or WhatsApp; their
names are used only to say which apps it works with.
