# Strings of the settings window (Svelte). Keep keys identical in every language.
# The UI also uses app-name, app-slogan and tray-* from app.ftl.

## Common
add = Add
save = Save
cancel = Cancel
delete = Delete
back = Back
next = Continue
loading = Loading…
saving = Saving…
mock-mode = Preview mode: running in a browser with fake data.
status-pause = Pause

## Navigation
nav-apps = Monitored apps
nav-profiles = Formats
nav-general = General
nav-permissions = Permissions
nav-diagnostics = Diagnostics

## Save errors
save-error-title = These changes were not saved:
save-error-hint = Your edits are still here. Fix them and Colaí saves again automatically.
save-retry = Try again
save-discard = Discard changes
disk-error-title = config.toml has an error, so Colaí keeps using the previous settings:

## Apps
apps-intro = Colaí converts Markdown only when you paste into one of these apps.
apps-add = Add app…
apps-empty = No apps yet. Add one to start converting.
apps-order-hint = If two rules match the same window, the one higher up wins. The arrows reorder rules within a section.
apps-in-front = in front now
apps-move-up = Move { $name } up
apps-move-down = Move { $name } down
apps-profile-for = Format for { $name }
apps-enabled-for = Convert in { $name }
apps-edit = Edit { $name }
apps-delete = Delete { $name }
apps-delete-title = Delete “{ $name }”?
apps-delete-body = Colaí will stop converting in this app. You can add it again later.

group-chat = Chat
group-email = E-mail
group-browser = In the browser
group-other = Other
group-chat-all = All chat apps
group-email-all = All e-mail apps
group-browser-all = All websites
group-other-all = All other apps
onboarding-apps-enabled-count = { $on } of { $total } on
onboarding-apps-choose = Choose…
onboarding-apps-hide = Hide

## Add app
add-app-title = Add app
add-app-tab-running = Running
add-app-tab-capture = Capture
add-app-tab-manual = Manual
add-app-filter = Filter apps
add-app-none = No running app matches.
add-app-capture-help = Click Start, then switch to the app (or browser tab) within 3 seconds. Colaí records which app is in front.
add-app-capture-start = Start
add-app-capture-again = Capture again
add-app-capture-failed = Colaí was still in front. Try again and switch to the other app during the countdown.
add-app-browser-hint = This is a browser: the rule only applies to tabs whose title contains this text.
add-app-bundle = Bundle identifier
add-app-bundle-hint = Find it with: osascript -e 'id of app "Name"'

## Rule dialog
rule-dialog-add-title = New rule
rule-dialog-edit-title = Edit rule
rule-name = Name
rule-enabled = Convert in this app
rule-profile = Format
rule-always-convert = Always convert
rule-always-convert-hint = Skip Markdown detection: convert any text pasted here.
rule-apps = Apps
rule-add-bundle = Add bundle
rule-remove-bundle = Remove { $bundle }
rule-process = Process names
rule-process-hint = Optional, separated by commas.
rule-title = Window title
rule-title-contains = Title contains
rule-title-regex = Title matches (regex)
rule-title-hint = Optional. Useful for browsers, e.g. “WhatsApp” only converts in the WhatsApp Web tab. Case is ignored.
rule-error-name-empty = Give the rule a name.
rule-error-name-taken = Another rule already has this name.
rule-error-no-app = Add at least one bundle identifier or process name.
rule-error-regex = This regular expression is invalid.

## Formats
profiles-intro = A format decides what the target app receives. Each monitored app uses one.
profiles-add = New format
profiles-delete = Delete format
profiles-delete-blocked = In use by { $rules }. Change those apps first.
profiles-delete-title = Delete format “{ $name }”?
profiles-delete-body = This cannot be undone, but “Restore defaults” in General brings back the built-in formats.
profiles-rename = Rename
profiles-rename-hint = Apps using this format are updated too.
profiles-used-by = Used by { $rules }
profiles-unused = Not used by any app
profiles-empty = No formats. Create one with +.
profile-name = Name
profile-format = Output
profile-error-name-empty = Give the format a name.
profile-error-name-taken = A format with this name already exists.
profile-restore = Restore clipboard
profile-restore-hint = Put your original text back on the clipboard after pasting.
format-html = Rich text (HTML)
format-whatsapp = WhatsApp
format-plain = Plain text
format-passthrough = Don't convert
format-plain-hint = Removes Markdown symbols and keeps the text readable.
format-passthrough-hint = Pastes the original text unchanged.
format-telegram = Telegram
format-telegram-hint = **bold**, __italic__, ~~strike~~ and • bullets that Telegram formats on send.
format-desc-html = Rich text: bold, lists and tables
format-desc-whatsapp = WhatsApp formatting (*bold*, _italic_)
format-desc-telegram = Telegram formatting (**bold**, __italic__)
format-desc-plain = Plain text, without Markdown symbols
format-desc-passthrough = Pastes unchanged
format-desc-missing = Format “{ $profile }” does not exist
scope-browser-title = In the browser, tabs with “{ $text }” in the title
scope-title = Windows with “{ $text }” in the title

opt-headings = Headings
opt-headings-hint = Some apps (Teams) render headings as plain text.
opt-headings-native = Headings
opt-headings-bold = Bold paragraph
opt-tables = Tables
opt-tables-hint = How tables are pasted.
opt-tables-html = Table
opt-tables-monospace = Monospace text
opt-tables-key_value = Key: value lines
opt-nested_lists = Nested lists
opt-nested_lists-hint = Flatten if the app breaks indentation.
opt-nested_lists-native = Nested
opt-nested_lists-flatten = Flatten
opt-code = Code blocks
opt-code-hint = Inline styles help apps that drop <pre>.
opt-code-pre = Code block
opt-code-inline_styled = Styled text
opt-literal_markers = Literal * _ ~ `
opt-literal_markers-hint = Look-alike characters stop the app from formatting symbols that were not Markdown.
opt-literal_markers-lookalike = Look-alikes
opt-literal_markers-keep = Keep as is
opt-uppercase_headings = Uppercase headings
opt-uppercase_headings-hint = Headings become bold capitals.
opt-rich_text = Also copy as rich text
opt-rich_text-hint = Also copies as formatted text, for Telegram versions that keep pasted formatting.

## Preview
preview-title = Preview
preview-input = Markdown to preview
preview-copy = Copy result
preview-copied = Copied
preview-show-text = Show text
preview-show-rendered = Show rendered
preview-would-convert = Would convert
preview-would-not-convert = Would paste unchanged (not enough Markdown)
preview-score = score { $score }
preview-sample =
    # Weekly status
    Release **1.4** is _almost_ ready:

    - Fixed the `login` bug
    - [x] Tests green
    - [ ] Docs

    | Area | Owner |
    |------|-------|
    | API  | Ana   |

    > Ship it on Friday.

## General
general-language = Language
lang-auto = System default
lang-pt-BR = Português (Brasil)
lang-en = English
general-launch-at-login = Open at login
general-notify-converted = Notify when converted text is pasted
general-notify-converted-hint = Shows a notification with the shortcut to undo.
general-notify-first-only = Only the first time in each app
general-notify-first-only-hint = Then converts silently in that app.
general-sensitivity = Markdown detection
sensitivity-low = Strict
sensitivity-medium = Balanced
sensitivity-high = Eager
sensitivity-low-hint = Converts only text that is clearly Markdown.
sensitivity-medium-hint = Recommended.
sensitivity-high-hint = Converts even with a single bold or list.
general-shortcuts = Shortcuts
general-shortcuts-hint = Click a shortcut and press the new combination. It must include ⌘, ⌃ or ⌥. Esc cancels.
shortcut-paste_raw = Paste without converting
shortcut-paste_raw-hint = Pastes the original text once.
shortcut-undo_last = Undo last conversion
shortcut-undo_last-hint = Replaces the converted text with the original.
shortcut-toggle_pause = Pause or resume
shortcut-toggle_pause-hint = Turns Colaí off until you press it again.
shortcut-none = None
shortcut-recording = Press keys…
shortcut-clear = Remove shortcut { $name }
shortcut-needs-modifier = Include ⌘, ⌃ or ⌥.
shortcut-unsupported-key = Use a letter or a digit.
general-config-file = Configuration file
general-open-folder = Show in Finder
general-restore-defaults = Restore defaults
general-restore-defaults-hint = Apps, formats, shortcuts and options go back to how Colaí shipped.
general-restore-title = Restore default settings?
general-restore-body = Your apps, formats and shortcuts will be replaced. This cannot be undone.

## Updates
updates-title = Updates
updates-latest = You have the latest version
updates-checked-at = checked at { $time }
updates-check-now = Check now
updates-checking = Checking for updates…
updates-available = Version { $version } available
updates-beta = beta
updates-notes = Release notes
updates-install = Update and restart
updates-download = Download from the release page
updates-whats-new = What's new
updates-manual-hint = Automatic install works when Colaí is in the Applications folder.
updates-downloading = Downloading { $version }…
updates-verifying = Verifying and installing…
updates-progress = Update progress
updates-auto = Check for updates automatically
updates-auto-hint = At start and every 6 hours. Installing always asks first.
updates-prereleases = Include beta versions
updates-prereleases-hint = Get new features earlier, with a higher chance of bugs.
general-version = Colaí { $version }

## Permissions
perm-accessibility = Accessibility
perm-granted = Allowed. Colaí can intercept ⌘V in the monitored apps.
perm-missing = Not allowed yet. Colaí can't convert anything.
perm-request = Allow…
perm-open-settings = Open System Settings
perm-why = macOS requires this permission for Colaí to listen to ⌘V and paste on your behalf. Colaí only reacts in the apps you chose.
perm-steps = In System Settings › Privacy & Security › Accessibility, turn on Colaí. This page updates by itself.
perm-secure-input-title = Password fields
perm-secure-input = While a password field has focus (Secure Input), macOS hides keystrokes from every app. Colaí then pastes your text unchanged.
perm-privacy-title = Privacy
perm-privacy = Conversion happens on your Mac. Colaí never sends, stores or logs what you copy.

## Diagnostics
diag-intro = The last 200 pastes in monitored apps, to understand why something was or wasn't converted.
diag-empty = Nothing yet. Paste with ⌘V in a monitored app and it shows up here.
diag-no-content = Only sizes and timings are kept, never the text you pasted or window titles.
diag-logs-title = Logs
diag-logs-hint = Attach them to a bug report. They contain no copied text or window titles.
diag-open-logs = Open logs folder
diag-today = Today
diag-unknown-app = Unknown app
diag-profile = format { $profile }
diag-score = score { $score }
diag-size = { $chars } chars → { $bytes } bytes
diag-ms = { $ms } ms
diag-reads = { $count ->
    [one] 1 read
   *[other] { $count } reads
}
diag-restored-yes = clipboard restored ✓
diag-restored-no = restore skipped (you copied again)
outcome-converted = Converted
outcome-passed_through = Unchanged
outcome-pasted_raw = Pasted raw
outcome-undone = Undone
outcome-nothing_to_undo = Nothing to undo
reason-paused = paused
reason-no_rule = no rule
reason-secure_input = password field
reason-no_text = no text
reason-sensitive = marked sensitive
reason-already_converted = already converted
reason-has_rich_text = already formatted
reason-not_markdown = not Markdown
reason-passthrough_profile = “don't convert” format
reason-watchdog = took too long
reason-converter_panicked = internal error

## Onboarding
onboarding-progress = Step { $step } of { $total }
onboarding-step-language = Language
onboarding-step-permission = Permission
onboarding-step-apps = Apps
onboarding-step-test = Try it
onboarding-welcome = Welcome to Colaí
onboarding-welcome-body = Copy Markdown from ChatGPT, Claude or your editor and paste it already formatted in Teams, WhatsApp and other apps.
onboarding-permission-title = One permission
onboarding-permission-body = Colaí needs Accessibility to catch ⌘V in the apps you choose.
onboarding-apps-title = Where should Colaí convert?
onboarding-apps-body = Everywhere else, ⌘V stays exactly as it is.
onboarding-apps-later = You can change this anytime in Monitored apps.
onboarding-test-title = Try it
onboarding-test-step1 = Copy the example below.
onboarding-test-step2 = Open Teams or WhatsApp and paste it in a chat with ⌘V (no need to send).
onboarding-test-step3 = Come back here.
onboarding-test-copy = Copy example
onboarding-test-sample =
    ## Colaí test
    Paste this in **Teams** or **WhatsApp**:
    - an _italic_ item
    - one with `code`
onboarding-test-waiting = Waiting for a paste…
onboarding-test-success = It worked in { $rule }!
onboarding-test-simulate = Simulate a paste
onboarding-finish = Done
onboarding-skip-test = Skip and finish
