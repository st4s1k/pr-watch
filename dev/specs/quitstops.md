# Quit stops everything; opening the app starts it again

The maintainer (2026-10-01), on the difference between Quit and Shut down: "quit is dangerous, it should shut down
everything on quit". Today Quit (the app's menu, the panel's Quit, ⌘Q) closes only the app; the watcher (launchd
`local.pr-watch`) keeps checking, reviewing, notifying and updating with no icon left to show it.

Build:
- Quit does what Shut down does, then quits: the watcher out of launchd (disabled), every review session ended (as
  Stop / Close), the dashboard server stopped, the timer stopped; then the app quits. Nothing of PR Watch runs after
  it (the uninstall's "nothing still runs" check is the test).
- A review running: Quit asks first, as Shut down does: "Quit PR Watch? A review of auth #210 is running: it stops
  now. Checks, reviews and updates stop until you open PR Watch again." Quit / Cancel. Nothing running: it quits at
  once. The menu item says what it does: "Quit PR Watch (stops watching)".
- Opening the app (by hand or at login) powers it on again, unless you had pressed Shut down yourself before quitting:
  then it stays off until Power on, as today (`off` in the state says which one turned it off: "quit" or "shut down").
- Not on an update's relaunch (`relaunching`), not on the uninstall's quit: those keep their own paths.
- A logout or restart quits the app: everything stops, and the login item brings it all back at login.
- A checkout install without the app: unchanged.
- DECISIONS.md: "Quit stops everything; opening the app starts it again", next to the Shut down rule, with the
  maintainer's words. README, docs (using/header, the menu-bar panel), the tour's Power stop: say it.
- Tests: Quit with nothing running leaves no watcher, server, session or timer (fake launchctl/tmux as the uninstall
  tests do); Quit with a running review asks and Cancel keeps everything; reopening powers on; Shut down then Quit
  then reopen stays off; an update relaunch keeps the watcher on.
