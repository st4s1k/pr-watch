---
name: prw-serve-takes-its-saved-port-again-after-a
date: 2026-10-30
section: how-we-build
state: retired
---

# (Retired 2026-12-01) `prw serve` takes its saved port again after a restart, a Quit or an update (2026-10-30).

The page keeps its own
small state in the browser's localStorage (the open tab, folded bands, unsent chat text, the theme's copy, the tour's
place). The browser files that per address, port included, so a new port would lose it. So `prw serve` binds the port
it saved, waiting up to 10 s for the old process to let it go. The first start picks a free port and saves it. A saved
port still taken after the wait stops it with one line naming the port. Today's app does the same (dashboard/server.py
`bind()`: "a page's theme and storage belong to its port"). The app's data stays in pr-watch.db, not in the browser.
Why: the maintainer, 2026-10-30: "how should we store app state between restarts".
Then (2026-10-30): the page's small memory moves into pr-watch.db ("The page's small memory lives in pr-watch.db, not
in the browser"). So the port is kept for the phone's address instead (same Wi-Fi, at that port), and a new port
would break it. The old page, until its cards move to htmx, still files its localStorage per port. Was: the port
protected the page's localStorage.
Retired 2026-12-01: there is no server and no port any more. "There is no server: the app is one process that holds the
window and the loops" replaced it.
