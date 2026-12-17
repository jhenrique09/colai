# Fidelity matrix

Goal: find out which markdown constructs survive pasting into each app, in order to
define the preset options (`headings`, `tables`, `nested_lists`, `code`) and the strategy
for the WhatsApp profile. See [`PLAN.md`](PLAN.md) §5 (limitation 6) and §6 (Phase 0, spike 3).

## How to test

The sample files live in `docs/fidelity-samples/`, generated from `colai-core`:
one `.html` (HTML profile) and one `.txt` (WhatsApp/text profile) per construct, plus a
file with all constructs together (`todas.*`). To regenerate them after changing a
renderer:

```sh
cargo run -p colai-core --example fidelity_samples -- docs/fidelity-samples
```

For each file and each app:

```sh
cd spikes
./target/debug/spike-pasteboard --html ../docs/fidelity-samples/<construcao>.html \
                                --text ../docs/fidelity-samples/<construcao>.txt --no-restore
```

1. With the spike running, go to the app and paste with ⌘V into the message field.
2. Record the result in the table and, when the app reads both types, which one it used (the log shows each read).
3. Stop the spike with Ctrl+C before the next file.

For WhatsApp, also test the text alone (`--text` without `--html`), which is what the `whatsapp` profile writes.

Legend: ✅ as expected · ⚠️ partial (describe) · ❌ lost or broken · — not tested

## HTML profile

| Construct | Teams desktop | Teams web | Outlook | WhatsApp desktop | WhatsApp web |
|---|---|---|---|---|---|
| Headings (`<h1>`–`<h3>`) | ⚠️ h2/h3 bold ok; h1 larger but **not bold** (light weight) | — | — | — | — |
| Headings as bold | — | — | — | — | — |
| Bold | ✅ | — | — | — | — |
| Italic | ✅ | — | — | — | — |
| Strikethrough | ✅ | — | — | — | — |
| Inline code | ✅ (monospaced box) | — | — | — | — |
| Code block (`<pre>`) | ✅ bordered block, line numbers and indentation preserved | — | — | — | — |
| Code block (inline-styled) | — (the `todas` sample used `<pre>`) | — | — | — | — |
| List | ✅ | — | — | — | — |
| Numbered list | ✅ | — | — | — | — |
| Nested list (native) | ✅ 3 levels with •/◦/▪ markers | — | — | — | — |
| Nested list (flatten) | — | — | — | — | — |
| Task list (☐/☑) | ✅ (after the parser fix) | — | — | — | — |
| Table (HTML) | ⚠️ borders and header ok; **`text-align` alignment ignored** (everything left-aligned) | — | — | — | — |
| Table (monospaced) | — | — | — | — | — |
| Link | ✅ clickable | — | — | — | — |
| Blockquote | ✅ block with a side bar | — | — | — | — |
| Horizontal rule | ✅ | — | — | — | — |
| Accents and emoji (UTF-8) | ✅ accents, CJK and emoji | — | — | — | — |

**WhatsApp desktop with HTML + text on the clipboard (17 December 2026):** it reads `public.html` first and
then `public.utf8-plain-text`, but the message shown comes from the **text** (the table came out with the
`-+-` separator, which only exists in the text output). Answer to question 6 of §7: WhatsApp Desktop
does not use pasted HTML, and the `whatsapp` profile is right to write text only.

**Note:** the `todas.html` sample uses the default options for everything, so the variants
(inline-styled, flatten, monospaced table, bold headings) are only tested with the individual
files.

## WhatsApp profile (text)

| Construct | WhatsApp desktop | WhatsApp web |
|---|---|---|
| Headings (`*TÍTULO*`) | ✅ bold | — |
| Bold (`*x*`) | ✅ | — |
| Italic (`_x_`) | ✅ | — |
| Strikethrough (`~x~`) | ✅ | — |
| Inline code (`` `x` ``) | ✅ monospaced | — |
| Code block (```` ``` ````) | ✅ monospaced, indentation preserved | — |
| List (`- `) | ✅ WhatsApp shows it as • | — |
| Numbered list (`1. `) | ✅ | — |
| Nested list (indented) | ⚠️ readable: sub-levels stay as indented `- ` (WhatsApp only converts to • at the 1st level) | — |
| Task list (☐/☑) | ✅ (after the parser fix) | — |
| Table (monospaced block) | ✅ columns aligned | — |
| Table (`campo: valor`) | — | — |
| Accents and emoji | ✅ | — |
| Link (`texto (url)`) | ✅ clickable url | — |
| Blockquote (`> `) | ✅ side bar | — |
| Horizontal rule | ✅ `———` | — |
| Literal `*`, `_`, `~` neutralized | ✅ with look-alikes (`∗` `ˍ` `∼` `ˋ`), visually identical and unformatted. (U+200B does **not** work: WhatsApp formats anyway) | — |
| Intraword emphasis removed | ✅ | — |

## Telegram and e-mail apps (not tested yet)

Added after Phase 5 from documentation, not from pasting into the apps. Each row needs a
pass with [`fidelity-samples/todas.md`](fidelity-samples/todas.md):

| App | Profile | Expected | Result |
|---|---|---|---|
| Telegram for macOS (`ru.keepcoder.Telegram`) | telegram | Formatting applied on send (`**`, `__`, `~~`, `` ` ``), or kept from the HTML copy | |
| Telegram Desktop (Qt) | telegram | Same | |
| Telegram Web | telegram | Same | |
| Apple Mail | email | HTML: headings, lists, table, code | |
| Spark, eM Client, Thunderbird, Airmail, Mimestream, Canary Mail | email | Same | |
| Gmail, Outlook on the web | email / outlook | Same | |

## Conclusions for the presets

Partial (Teams desktop and WhatsApp desktop, 17 December 2026):

- **teams:** everything works with the default options except `<h1>`, which Teams shows large and
  **not bold**. Options: `headings = "bold"` or a new mode that demotes h1→h2 (h2 looks good).
  Column alignment is ignored (acceptable).
- **whatsapp:** text only (the app ignores pasted HTML). Everything ok; nested lists stay as indented
  `- ` from the 2nd level on (acceptable). Literals neutralized with look-alike characters (validated).

| Preset | headings | tables | nested_lists | code | Notes |
|---|---|---|---|---|---|
| teams | | | | | |
| outlook | | | | | |
| whatsapp | — | | — | — | |
| slack | | | | | |
