---
name: an-update-brings-the-window-back-as-it-was
date: 2026-11-18
section: product
state: in force
---

# An update brings the window back as it was: shown stays shown, closed or hidden stays hidden.

The old app tells serve its window (`POST /api/app/leaving`, with its pid and `shown` or `hidden`), then quits at
once, whatever the answer. The new serve opens the app after the old pid has gone, with that window. A closed,
minimized or hidden (⌘H) window stays hidden, and a Dock click shows it.
The sender meets the guard: every POST of the app sends serve's own Origin (`http://<host>:<port>`). The guard stays
as it is. A refused answer is written to the app's log and never read as success.
It adds to "An update of the app says it will restart, then restarts within seconds" (2026-10-12) and to "prw
updates itself from a zip of the app, installs at once also while sessions work, and merges the skills with git"
(2026-10-31).
Why: since v1.379.0 (2026-11-14) the window never came back after 14 updates: the app's POST had no Origin, the guard
answered 403 and the app counted it as success. On 2026-11-18 at 02:15 the maintainer had to click the Dock icon.
