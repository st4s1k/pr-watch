# After an update, What's new opens by itself

The maintainer (2026-10-01): "I wanna see the update what's new page open when app restarts from an update". Today
the page that an update brings shows only a toast "Updated to v1.37.1 · What's new" (`noteVersion()` in
dashboard/index.html); What's new opens only from its button.

Build:
- In place of the toast, the What's new dialog opens by itself, once per update, in the page the update brought
  (the app's window after its restart, a checkout's dashboard after its reload). It lists every release since the
  version this page last showed (`prwatch.version` in localStorage), newest first, not only the current one: an
  auto-update can jump several releases.
- It never jumps in front of your work: it opens in the window as it is (the app is not brought to the front); a
  hidden window shows it on its next open, as the toast does today; while Settings, a dialog, the tour or the setup
  is open it waits until that closes. The menu-bar panel never opens it.
- Close marks it seen; storage off: nothing opens (never one at every load), as today.
- Tests (test_pages): a version change opens What's new with every entry since the old one; a plain reload opens
  nothing; with Settings open it waits until Settings closes; the panel opens nothing; storage off opens nothing.

## Turning it off (the maintainer, same day)

"allow to check a box in the what's new to "don't show anymore" or something like that, what usually apps write in
those situations".
- The opened-by-itself What's new has a checkbox in its footer, left of Close: **Don't show this after updates**
  (unchecked). Checking it and closing saves `update_show_whats_new: false` in config.json (a key of the Updates
  section; missing means true). It is not shown when What's new is opened from its button.
- Off: no What's new opens by itself; the small toast "Updated to v1.41.2 · What's new" shows instead, as before this
  item, so an update is still said.
- Settings → Updates: a switch **Show What's new after an update** (help: "Opens the list of changes once after each
  update. Off: a short note instead."), so it can be turned back on from the dashboard.
- Tests: checking the box and closing saves false; the next update shows the toast, not the dialog; the Settings
  switch turns it back on; the box is absent when What's new is opened by hand.
- Next to the checkbox, a small "?" in a circle (the page's help icon if it has one, else an inline SVG in the
  muted color), with a tooltip on hover, focus and tap: "To turn it back on: Settings → Updates → Show What's new
  after an update." Keyboard-reachable (Tab), aria-label with the same text; on a phone a tap shows it.
- Test: the "?" is there next to the box, its tooltip text, reachable by Tab.
