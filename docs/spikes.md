# Phase 0 — Spikes (go/no-go)

Throwaway binaries in `spikes/` (their own Cargo workspace, outside the main workspace).
They only exist to answer the questions in section 7 of [`PLAN.md`](PLAN.md) before writing the
real code. None of them logs clipboard content, only sizes and types.

```sh
cd spikes
cargo build
```

**Accessibility permission.** In the spikes, the permission goes to the **terminal** that runs the
binary (Terminal, iTerm, Ghostty…), not to the spike. Grant it in *System Settings >
Privacy & Security > Accessibility* and reopen the terminal.

**Secure input.** If the terminal has *Secure Keyboard Entry* turned on (or a password field
is focused in any app), macOS turns on secure input globally and
`spike-hotkey` refuses to intercept. Turn it off before testing.

## 1. `spike-hotkey` — scoped ⌘V + re-post

```sh
./target/debug/spike-hotkey                       # only observes and re-posts, no conversion
./target/debug/spike-hotkey --transform           # replaces the clipboard text with UPPERCASE before pasting
./target/debug/spike-hotkey --targets com.microsoft.teams2,com.apple.TextEdit --rereg-delay-ms 30
```

What it does:
- observes `NSWorkspaceDidActivateApplicationNotification`;
- registers ⌘V with `RegisterEventHotKey` **only** when the focused app's bundle id is in `--targets`
  (default: `com.microsoft.teams2`, `net.whatsapp.WhatsApp`, `com.google.Chrome`) and unregisters it in other apps;
- on receiving ⌘V: (optionally) converts, unregisters, posts ⌘V with `CGEventPost` and registers again
  after `--rereg-delay-ms` (default 30 ms);
- the keycode for "v" comes from the current layout via `UCKeyTranslate` (also test with Dvorak/ABNT2);
- logs the latency from ⌘V to the re-post (with average and maximum) and warns if the hotkey fires
  during a cycle in progress (`REENTRANTE`, "reentrant").

What to check:
- [ ] In each target app, ⌘V pastes **once** (no duplicates, nothing lost).
- [ ] With `--transform`, the pasted text comes out in uppercase, i.e. the clipboard swap happens before the read.
- [ ] The hotkey takes precedence over the app's menu ⌘V (the log shows "⌘V interceptado" ("⌘V intercepted")).
- [ ] In apps not on the list, ⌘V keeps working normally and the log shows no interception.
- [ ] No `REENTRANTE` messages. If one appears, increase `--rereg-delay-ms` and note the smallest stable value.
- [ ] Typical latency < 20 ms and maximum < 50 ms.
- [ ] Holding ⌘ and pressing V several times in a row does not hang or paste in a loop.

Known limitation of the spike: it only re-evaluates the registration when the focused app changes.
If secure input turns on or off without an app switch, switch to another app and back.

## 2. `spike-pasteboard` — data provider and restore

```sh
./target/debug/spike-pasteboard --html ../docs/fidelity-samples/todas.html --text ../docs/fidelity-samples/todas.txt
./target/debug/spike-pasteboard --html x.html --no-restore      # for the fidelity matrix
./target/debug/spike-pasteboard --html x.html --debounce-ms 150 --cap-ms 2000 --exit-after 60
```

What it does:
- writes an `NSPasteboardItem` with a *data provider* for `public.html` (with `<meta charset="utf-8">`
  at the start) and/or `public.utf8-plain-text`, plus `org.nspasteboard.TransientType` (empty);
- logs **every** provider callback: requested type, read number, time since the write and `changeCount`;
- when reads stop for `--debounce-ms` (or when `--cap-ms` is reached), restores the text that
  was there before, **only if** the `changeCount` is still ours.

Difference from the final app: here the cap counts from the **1st read**, not from the write,
to leave time to switch apps and paste by hand.

**Warning:** the spike replaces the content of your clipboard. If it exits before anything reads it,
the promised data is lost and the clipboard ends up empty.

What to check (note per app: Teams, WhatsApp, Chrome, Outlook):
- [ ] How many times the app reads each type when pasting, and how many ms after the 1st read the last one arrives.
- [ ] Whether the app reads any type **before** ⌘V (when gaining focus, for example), which would trigger the restore early.
- [ ] Whether a clipboard manager (Raycast, Paste, Maccy…) reads the data even with `TransientType`.
- [ ] After the restore, ⌘V again pastes the original text.
- [ ] Copying something else during the cycle produces "NÃO restaurado: changeCount mudou" ("NOT restored: changeCount changed").

## 3. `spike-inspect` — real bundle ids and titles

```sh
./target/debug/spike-inspect               # Ctrl+C to quit
./target/debug/spike-inspect --exit-after 30
```

Every second it prints the bundle id, name and pid of the focused app and the title of the focused
window (via AX). When the clipboard changes, it lists its types (useful to see whether Teams/Chrome
put HTML or RTF on copy and to identify sensitive-content markers).

## Go/no-go criteria

| # | Question ([`PLAN.md`](PLAN.md) §7) | Go if… | If not… |
|---|---|---|---|
| 1 | Does the Carbon ⌘V hotkey take precedence over the app's menu shortcut? | Intercepted in all target apps | Fallback: an active CGEventTap that rewrites the clipboard and lets the event through |
| 2 | Does the re-post via `CGEventPost` paste once, with no loop? | No duplicates and no `REENTRANTE` with a delay ≤ 50 ms | Investigate `kCGEventSourceUserData` to tag our own event |
| 3 | Does the data provider report when the app read? | Reads happen only on ⌘V and finish in < 2 s | Restore on a timer only (no debounce) or turn restore off by default |
| 4 | Does Teams read the clipboard more than once? | The 150 ms debounce covers all reads | Adjust debounce/cap |
| 5 | Do clipboard managers respect `TransientType`? | They don't read during the cycle | Already mitigated by `changeCount` + cap; document it |
| 6 | Does WhatsApp Desktop accept HTML? How to neutralize literal `*`/`_`? | See [`fidelity-matrix.md`](fidelity-matrix.md) | Text-only WhatsApp profile |
| 7 | Preset bundle ids/titles | Confirmed with `spike-inspect` | Adjust the presets |

## Verdict (17 December 2026): **GO**

| # | Answer |
|---|---|
| 1 | ✅ The Carbon hotkey intercepts ⌘V in Teams, WhatsApp and Chrome |
| 2 | ✅ Re-post pastes 1×, no loop, including in bursts; max latency 11.8 ms; a 30 ms re-registration is enough |
| 3 | ✅ The data provider is only read on ⌘V; the cycle ends ~2 ms after the 1st read |
| 4 | ✅ Teams reads each type 1× (text and HTML); the 150 ms debounce covers it |
| 5 | — Not tested (no clipboard manager installed); mitigated by `changeCount` + cap |
| 6 | ✅ WhatsApp Desktop ignores the HTML and uses the text; literals neutralized with look-alikes |
| 7 | ✅ Teams, WhatsApp and Chrome confirmed; Outlook, Teams Web and WhatsApp Web pending |

## Results

Fill in after running. Note the macOS version, each app's version and the keyboard layout.

| Date | macOS | App (version) | Spike | Result | Notes |
|---|---|---|---|---|---|
| 17 December 2026 | 27.2.1 (arm64) | Teams (`com.microsoft.teams2`) | hotkey `--transform` | ✅ pasted 1× in uppercase | latency 10.3 ms (transform 5.9 ms); no `REENTRANTE` |
| 17 December 2026 | 27.2.1 (arm64) | WhatsApp Desktop | hotkey `--transform` | ✅ pasted 1× in uppercase | latency 2.5 ms (transform 1.9 ms); no `REENTRANTE` |
| 17 December 2026 | 27.2.1 (arm64) | Zed (not on the list) | hotkey | ✅ hotkey unregistered on focus | normal ⌘V |
| 17 December 2026 | 27.2.1 (arm64) | Chrome | hotkey `--transform` | ✅ 13 ⌘V (9 in a burst, ~150 ms apart) | max latency 11.8 ms, typical 0.5–2.5 ms; no `REENTRANTE` |
| 17 December 2026 | 27.2.1 (arm64) | Teams | hotkey `--transform`, burst | ✅ 7 ⌘V in a row (~150 ms apart) | latency 1–3.5 ms; no `REENTRANTE`; the 30 ms re-registration never got in the way |
| 17 December 2026 | 27.2.1 (arm64) | Teams | pasteboard (`todas`) | ✅ read only on ⌘V | order: `public.utf8-plain-text` #1 and `public.html` #1, 2 ms apart; 1 read of each; `pasteboardFinishedWithDataProvider` arrived **between** the two reads (do not use it as an end signal); the 150 ms debounce closed the cycle; restore ok (changeCount 761→762) |
| 17 December 2026 | 27.2.1 (arm64) | Teams | pasteboard (`todas`) | ✅ used the HTML | see [`fidelity-matrix.md`](fidelity-matrix.md) |
| 17 December 2026 | 27.2.1 (arm64) | user's current layout | hotkey | ✅ `'v'` = keycode 9 | Dvorak not tested |

### Confirmed bundle ids and titles

| App | Bundle id | Example window title |
|---|---|---|
| Teams (new) | `com.microsoft.teams2` ✅ | `Chat \| <participantes> \| <organização> \| <e-mail da conta>` (participants, organization, account e-mail) |
| WhatsApp Desktop | `net.whatsapp.WhatsApp` ✅ | `\u{200E}WhatsApp` (name and title start with U+200E, the LTR mark) |
| Outlook | | |
| Chrome | `com.google.Chrome` ✅ | `<título da aba> - Google Chrome` (tab title) |
| Chrome (WhatsApp Web tab) | | |
| Chrome (Teams Web tab) | | |
| Safari | | |
| Edge | | |

**`spike-pasteboard` findings (17 December 2026):**
- The spike only keeps the previous **text** to restore. In the test, the user took a screenshot to the
  clipboard right afterwards, and the 2nd ⌘V pasted the image (expected, because the screenshot was a new copy). The final app
  must keep **all types of all items** in the snapshot (text, RTF, HTML, image,
  files), not just the text, even though it only converts text clipboards.

**`spike-inspect` findings (17 December 2026):**
- WhatsApp Desktop puts an invisible U+200E before the name and the title. Title matching
  must normalize (strip bidi marks U+200E/U+200F/U+202A–U+202E and U+2066–U+2069) before the
  `contains`/regex, otherwise a rule `title_contains = "WhatsApp"` with `^WhatsApp` as a regex fails.
- The Teams title includes participant names and the account e-mail. Window titles are personal
  data: diagnostics and logs must **not** record the full title (only whether it matched
  the rule or not, and which rule).
