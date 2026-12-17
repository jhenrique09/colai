# Security

## Scope

Colaí sits between you and your clipboard. It reads what you copied when you
press ⌘V in a monitored app, renders a converted copy, and puts the original back.
It holds the Accessibility permission, which lets it read window titles and post
key presses. Its job is to do exactly that, and nothing more:

- One kind of network request only: the update check, an anonymous call to the
  GitHub releases API of this repository (it can be turned off). No telemetry.
- Updates are installed only when the user asks. The archive must match the
  release's `SHA256SUMS`, contain an app with Colaí's bundle id and the release's
  version, and satisfy the running app's code-signing requirement (the project's
  certificate); the old app goes to the Trash.
- Clipboard contents and window titles are never written to disk, logged, or shown
  in the diagnostics. Logs keep app names, rule names, outcomes, sizes and timings.
- ⌘V is intercepted only while a monitored app is in front, with a system hotkey;
  Colaí does not install a keyboard event tap and cannot see other keys.
- Clipboard items marked concealed or transient (password managers) are never
  converted, and nothing is intercepted while secure keyboard entry is on.
- The converted HTML is sanitised: text is escaped, only safe link schemes are
  kept, and images become links.
- The settings window runs with a strict content security policy and can only call
  Colaí's own commands.

## Supported versions

Only the latest release, and the latest commit on `main`, are supported: fixes
land there.

## Reporting a vulnerability

**Do not open a public issue.** Report it privately, through GitHub:
[open a private security advisory](https://github.com/jhenrique09/colai/security/advisories/new).
Only the maintainer sees it.

Please include:

- the affected version or commit;
- what an attacker controls: the clipboard contents, a web page, the config file,
  another local program;
- the input or the steps that trigger it, and what you observed;
- the impact as you understand it.

Leave out anything personal: reproduce with made-up text.

## What to expect

- An acknowledgement within seven days.
- An assessment, and a plan or a fix, within thirty days for a confirmed problem.
- Credit in the advisory and the fixing commit, unless you would rather stay
  anonymous.
- Disclosure once a fix is released, coordinated with you.

## In scope

- Anything that makes Colaí store, log, show or send clipboard contents or window
  titles.
- Clipboard input that makes the converted HTML run script or load remote content
  in the target app.
- Anything that makes ⌘V paste something other than the conversion of what you
  copied or your original, or that loses your clipboard.
- The settings window reaching beyond its commands, or the release pipeline
  shipping something other than this repository's code.
- The updater installing anything that is not a release of this repository, or
  sending anything beyond the anonymous request.

## Out of scope

- How the target apps (Teams, WhatsApp, Outlook, browsers) handle pasted content:
  report those to their vendors.
- That an app with the Accessibility permission can post key presses and read
  window titles. It is what the permission is for, and Colaí asks for it openly.
