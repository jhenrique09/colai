# Strings used by the Rust side (menu bar, notifications). Keep keys identical in every language.
app-name = Colaí
app-slogan = Paste it right.

tray-status-active = Active
tray-status-active-rule = Active · { $rule }
tray-status-paused = Paused
tray-status-paused-until = Paused until { $time }
tray-status-no-permission = Needs Accessibility permission
tray-pause-15 = Pause for 15 minutes
tray-pause-60 = Pause for 1 hour
tray-pause-indefinitely = Pause until resumed
tray-resume = Resume
tray-undo = Undo last conversion
tray-settings = Settings…
tray-quit = Quit Colaí

notify-converted-title = Colaí
notify-converted-body = Converted for { $rule }. { $undo } undoes it.
notify-config-error-title = Colaí: invalid configuration
notify-config-error-body = The previous configuration is still in use. Open Settings to see the problem.
notify-shortcut-error-title = Colaí: shortcut unavailable
notify-shortcut-error-body = { $shortcut } is already used by another app.
notify-converted-body-no-undo = Converted for { $rule }.

# Inserted by the converters where an image was (WhatsApp/plain text).
label-image = image

tray-update-check = Check for Updates…
tray-update-checking = Checking for updates…
tray-update-available = Update to { $version }…
tray-update-installing = Updating…{ $percent }

notify-update-available-title = Colaí: update available
notify-update-available-body = Version { $version } is out. Open the menu bar menu to update.
notify-update-none = You have the latest version.
notify-updated = Updated to version { $version }.
notify-update-failed-title = Colaí: the update failed

update-error-network = Could not reach GitHub ({ $error }).
update-error-not-writable = Colaí cannot replace itself where it is. Move it to the Applications folder, or download the new version from the release page.
update-error-checksum = The download is damaged (its checksum does not match). Nothing was changed.
update-error-wrong-app = The release does not contain this app. Nothing was changed.
update-error-signature = The new version is not signed like this one. Nothing was changed.
update-error-install = Could not install the update: { $error }
