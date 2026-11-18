---
name: the-old-boards-losses-the-build-lock-and-the
date: 2026-10-31
section: how-we-build
state: in force
---

# The old board's losses: the build lock and the costly-build note come back (2026-10-31).

The Status popup gets a
Builds row between Watchdog and Read. It shows "Here" in green while this Mac holds the build lock. It shows "On
<host> since HH:MM" in plain words (not counted in Status's number) while another Mac does. It shows "No lock held"
with none, and an amber, counted "No network" when origin cannot be reached. Its hover says what the lock is (tools
item devboard-status). Notifications tells a costly build once per build, in amber, after the red notes and before the
green: "Tools: <item> has cost 9.0 M, twice a usual build (3.0 M)" (tools item costly-build-note). The Flaky row stays
gone (nothing has been marked flaky since 6 Oct, and the Python tests it could mark go with the switch). And so do the
failed-test notice (Notifications and Status already show failed tests), the API credit's spending and the calm-week
fold. Weaker side, accepted: nothing shows at rest; you open Status to learn why nothing builds. Why: the maintainer,
choosing from what the old board lost, "Another Mac's builds" and "Costly build". Of the Flaky row and the failed-test
notice, "why not 3 and 4", then "Drop both". Quiz "Build as drawn" (~/.pr-watch-dev/mockups/old-board-back/sheet.png).
