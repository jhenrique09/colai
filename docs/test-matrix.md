# Manual test matrix

What the automated checks cannot cover: real apps, the real clipboard, macOS
permissions and the packaged app. Run it on the **packaged app from the release
workflow** (not `pnpm tauri dev`, where the permission belongs to the terminal)
before publishing a release, and record the result in the last column as
`✅ 0.2.0` / `❌ 0.2.0 #123`.

Use made-up text only. A good input is
[`fidelity-samples/todas.md`](fidelity-samples/todas.md), which has every construct.

## Install and permissions

| # | Step | Expected | Result |
| --- | --- | --- | --- |
| I1 | Open the `.dmg`, drag to Applications, open | Gatekeeper asks once; **Open Anyway** in Privacy & Security opens it | |
| I2 | First run | Welcome window in the system language; menu bar icon with the exclamation mark | |
| I3 | Onboarding: grant Accessibility | The step turns green within 2 s, no restart; the icon loses the mark | |
| I4 | Revoke Accessibility in System Settings | Within 2 s the icon shows the mark again and ⌘V is no longer intercepted | |
| I5 | Open the app again while it runs | No second instance; the settings window comes forward | |
| I6 | Close the settings window | The app stays in the menu bar; the Dock icon goes away | |
| I7 | Quit from the menu | The process ends | |
| I8 | Install the next version over this one | Note whether Accessibility had to be granted again | |

## Conversion

| # | Step | Expected | Result |
| --- | --- | --- | --- |
| C1 | `todas.md` → Teams desktop chat | Headings bold, lists, table, code, links; one paste, no flicker | |
| C2 | `todas.md` → WhatsApp desktop | WhatsApp syntax; literal `*` `_` `~` stay literal | |
| C3 | `todas.md` → WhatsApp Web (Chrome, then Safari) | Same as C2; the rule switches when changing tabs | |
| C4 | `todas.md` → Teams in Chrome | Same as C1 | |
| C5 | `todas.md` → Outlook (enable the rule first) | Formatted message body | |
| C5b | `todas.md` → Telegram (desktop app and web) | Formatting appears once sent; nothing shows raw `**` | |
| C5c | `todas.md` → Apple Mail, Spark or another installed e-mail app | Formatted message body | |
| C6 | A plain sentence → Teams | Pasted as is (Diagnostics: not markdown) | |
| C7 | Formatted text copied from a web page → Teams | Pasted as is (already has formatting) | |
| C8 | A password from a password manager → Teams | Pasted as is (sensitive) | |
| C9 | Markdown → an app that is not monitored (Notes) | ⌘V untouched, nothing in Diagnostics | |
| C10 | Turn on Terminal → Secure Keyboard Entry, paste in Teams | Not intercepted while it is on | |
| C11 | 20 fast ⌘V in Teams | 20 pastes, none lost, none doubled | |

## Clipboard

| # | Step | Expected | Result |
| --- | --- | --- | --- |
| K1 | After C1, paste in Notes | The original markdown | |
| K2 | Paste in Teams and copy something else within 1 s | The new copy stays (Diagnostics: skipped) | |
| K3 | With a clipboard manager (Maccy, Raycast, Alfred) | Its history has the original, never the converted copy | |
| K4 | Copy an image, paste in Teams | The image, untouched | |
| K5 | Profile with "Restore clipboard" off | The converted text stays on the clipboard | |

## Shortcuts, pause and undo

| # | Step | Expected | Result |
| --- | --- | --- | --- |
| S1 | ⌥⇧⌘V in Teams with markdown | The original, once; the next ⌘V converts again | |
| S2 | ⌥⌘Z right after C1 | The app undoes the paste and gets the original | |
| S3 | ⌥⌘P, then ⌘V in Teams | Paused: original pasted; icon and menu say paused | |
| S4 | Menu → Pause for 15 minutes | "Paused until HH:MM"; resumes by itself | |
| S5 | Switch the keyboard to Dvorak or ABNT2 | ⌘V and the shortcuts still work by their letters | |
| S6 | Set a shortcut that another app uses | A notification says it is unavailable, once | |

## Settings

| # | Step | Expected | Result |
| --- | --- | --- | --- |
| G0 | First start of a release build | macOS asks to allow notifications; Colaí is listed in System Settings → Notifications | |
| G1 | Change the language | Window, menu and notifications switch without a restart | |
| G2 | Notifications off; then "only the first time in each app" | No notification; then one per app per session | |
| G3 | Add an app from the running list; by "capture focused app" | Rule created with the right bundle id (and title for a tab) | |
| G4 | Edit a format and watch the preview | Preview follows each option | |
| G5 | Edit `config.toml` by hand with a valid change | Applied within 2 s, the window updates | |
| G6 | Break `config.toml` (a typo) | Notification; the previous config keeps working; fixing the file applies it | |
| G7 | "Open at login" on, log out and in | Colaí starts (release build only) | |

## Updates

| # | Step | Expected | Result |
| --- | --- | --- | --- |
| U1 | With an older version installed in Applications, menu → Check for Updates | "Update to X…" appears; a notification once | |
| U2 | Update to X | Progress in Settings → General; the app restarts as X; "Updated to X" notification | |
| U1b | Menu → Check for Updates on the latest version | A "you have the latest version" notification, also while the menu is open | |
| U3 | After U2, paste in Teams | Still works: Accessibility was kept | |
| U4 | The old version | In the Trash | |
| U5 | Run from the mounted disk image, then check for updates | "Update" opens the release page instead | |
| U6 | Turn off automatic checks; restart | No request to api.github.com (Little Snitch) | |

## Privacy

| # | Step | Expected | Result |
| --- | --- | --- | --- |
| P1 | After the tests, search the logs for a word of `todas.md` and a chat's title: `grep -ri '<word>' ~/Library/Logs/Colai` | No match | |
| P2 | Little Snitch or `nettop -p colai` during the tests | Only api.github.com (and github.com downloads during an update) | |
