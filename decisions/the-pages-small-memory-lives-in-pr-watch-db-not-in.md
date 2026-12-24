---
name: the-pages-small-memory-lives-in-pr-watch-db-not-in
date: 2026-10-30
section: how-we-build
state: in force
---

# The page's small memory lives in pr-watch.db, not in the browser (2026-10-30).

Which sections are folded
(Settings' Advanced folds included), the open tab and unsent chat text are rows of one small table, `memory`, in
pr-watch.db. They are not in the browser's localStorage. An htmx request sets a row (a fold's toggle sends one). prw
renders each section already folded or open, so the page paints right on load. Remembering needs no script of ours.
htmx is the only JavaScript file that touches it. Known trade-off: the phone and the Mac share the same folds.
"`prw serve`
takes its saved port again" stays, now for the phone's address (same Wi-Fi, at that port) and no longer for
localStorage. The old page, until its cards move to htmx, keeps its own state in localStorage. It is built in
rust-install (the Rust plan, in git's history until 2026-12-22, "The store").
Why: on the 2026-10-30 quiz, the maintainer chose storing it in `pr-watch.db` with no custom JavaScript and no load flicker.
