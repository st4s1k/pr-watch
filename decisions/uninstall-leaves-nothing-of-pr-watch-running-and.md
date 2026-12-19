---
name: uninstall-leaves-nothing-of-pr-watch-running-and
date: 2026-09-30
section: product
state: in force
---

# Uninstall leaves nothing of PR Watch running, and keeps your settings (~/.pr-watch) unless you untick Keep my settings.

It stops the watcher, the review sessions, every dashboard of this install and the app, and removes the
login item. It ends by checking that nothing still runs (or says what does, and why). Only the app's own dialog moves
the app to the Trash. An uninstall run elsewhere tells a running app (SIGUSR1/SIGUSR2) to remove its login item and
quit.
Why: the maintainer: "all I care is that those agents and other apps and processes are stopped"; uninstall.sh may run
from inside the app, so the app must not leave while it runs.

Then (2026-12-17, topic security-tokens-updates-network): with Keep my settings off, the saved GitHub tokens and the Jira login file go too.
Why: "everything PR Watch wrote goes" was not true for them.
