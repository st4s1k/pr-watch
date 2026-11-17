---
name: pr-watch-feels-like-a-mac-app-not-a-web-page-in-a
date: 2026-11-01
section: product
state: in force
---

# PR Watch feels like a Mac app, not a web page in a window.

A real menu bar has PR Watch, Edit with Find…, View, PR
and Window. View has Dashboard ⌘1, Logs ⌘L and Errors. PR has Check Now ⌘R and the interval, Manual first. The window
comes up painted in the theme. There is no web context menu in the app. Only content selects (PR titles, findings,
errors, logs, code, fields), and the rest has the arrow. A hidden page runs nothing (no timers, no stream, so no
GitHub reads for it) and reads once when it shows. A server's first answer is the cards the last check wrote. Budgets
as tests: the DMG 12 MB (5 MB until prw and the host came in it; for both CPUs, 8.6 MB on 2026-11-01). Also the server
60 MB, the page's JS heap 20 MB and first paint 300 ms.
The page's side lives in `dashboard/native.js` and `native.css` (every page); the menu commands reach the page through
one table (`prwatchMenu`). View › Reload is gone (the page reconnects by itself).
Why: the maintainer: "people often hate on electron apps, this is very much like it, I want to avoid that hate".
