---
name: quit-stops-everything-opening-the-app-starts-it
date: 2026-10-02
section: product
state: in force
---

# Quit stops everything; opening the app starts it again.

The app's Quit (⌘Q, the menus, the panel, a logout) is
Shut down marked "quit". Every review session and the timer end, the dashboard stops, then the app quits. A running
review is named first (Quit / Cancel). Opening the app (by hand or at login) powers it on, unless you had pressed Shut
down before: that stays until Power on. An update's relaunch and an uninstall keep their own paths; a checkout without
the app is unchanged. Why: the maintainer noted quit is dangerous and must shut down everything. The watcher
went on checking, reviewing and updating with no icon left to show it.

Then (2026-12-22): a quit typed in a terminal (`prw quit`, `prw uninstall`) asks nothing, also while a review runs, and
returns only once the app has stopped. ⌘Q, the menus and the panel still name a running review first.
Why: the typed word is already the person's yes. The question stood in a window that the terminal did not mention, so
both commands gave up after 30 s.
