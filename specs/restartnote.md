# An update says the app will restart, and restarts at once

The maintainer (2026-10-01): "the app restarts after some time after update to the UI, maybe add a message or
something informing the user that it will happen, cause it's unexpected".

What happens today (app install): the update swaps the app and re-applies; the dashboard server restarts and the
page reloads into the new version; then the app's 30 s poll (`poll()` in app/PRWatch.swift) notices the swapped
binary and `relaunch()`es: the window closes and comes back up to 30 s after the new page showed. Nothing said it.

Build:
- Restart right away: the app looks at its binary's stamp every 2 s (a stat, no network), not only in the 30 s
  poll, so the relaunch follows the swap within seconds.
- Say it before: while an update installs (button, Check for updates with auto-update, or by itself), the page shows
  over the data, as the waiting overlay does: "Updating to v1.33.0 · the app restarts by itself to finish". The
  header stays.
- Say it after: the relaunched app's page shows one toast "Updated to v1.33.0 · What's new" (What's new opens the
  release notes, as the update dialog does). Once per update, also when the window was hidden (then on its next
  open).
- A git checkout install (no app swap): only the "after" line, without the restart words.
- Tour and README: the Updates stop and the README's update part say the app restarts by itself after an update.
- Tests: the page's updating line while update.json says installing; the toast once after a version change (not on
  a plain reload); the Swift side's 2 s stamp check (test_app source assertions as the other app tests do).
