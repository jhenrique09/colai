# Getting help

## Start here

- [The README](README.md) covers installing, the shortcuts, and what Colaí does
  with your clipboard.
- **Settings → Diagnostics** lists your last pastes in monitored apps and why each
  one was or was not converted: "not markdown", "already has formatting",
  "paused", and so on.
- [The design](docs/PLAN.md) explains how it works, for those who want to dig in.

## Common questions

- **Nothing happens when I paste.** Check the menu bar icon: with an exclamation
  mark, Colaí needs the Accessibility permission (Settings → Permissions). Then
  check that the app is in Settings → Monitored apps and switched on, and look at
  Diagnostics for the reason.
- **It converted text I wanted as is.** Press ⌥⌘Z to undo it, or use ⌥⇧⌘V to paste
  without converting. Lower the sensitivity in Settings → General if it happens
  often.
- **After an update the permission stopped working.** Updates keep it, as long as
  both versions are signed with the project's certificate (every release is; a
  build of your own is not). Remove Colaí from System Settings → Privacy & Security → Accessibility and allow
  it again.
- **No notifications.** Allow them for Colaí in System Settings → Notifications;
  macOS asks once, the first time Colaí starts.
- **Telegram shows `**` instead of bold.** Telegram applies its markers when the
  message is sent, not while you type. If your Telegram version keeps them, try
  turning off the rich text option of the Telegram format (Settings → Formats) and
  report it.

## Where to ask

| You have | Go to |
| --- | --- |
| A question about installing, setting up an app, or building | [Discussions, Q&A](https://github.com/jhenrique09/colai/discussions/categories/q-a) |
| An idea | [Discussions, Ideas](https://github.com/jhenrique09/colai/discussions/categories/ideas), or a feature request if it is concrete |
| An app to support, or one that renders a paste wrong | [The app or format form](https://github.com/jhenrique09/colai/issues/new/choose) |
| Something that does not work as documented | [A bug report](https://github.com/jhenrique09/colai/issues/new/choose) |
| A security problem | [A private advisory](https://github.com/jhenrique09/colai/security/advisories/new), never an issue |

Search first: the answer may already be there. Never post real conversations,
names or window titles; reproduce with made-up text.

Colaí is a volunteer project, not affiliated with Microsoft, Meta, WhatsApp or
Apple. Answers come when someone has the time.
