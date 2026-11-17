---
name: pr-watchs-own-passes-start-only-within-the-limits
date: 2026-10-21
section: how-we-build
state: in force
---

# PR Watch's own passes start only within the limits of Settings › Usage (2026-10-21).

The maintainer, 2026-10-13:
"I want my fellow users to be able to control how much they want to spend on PR Watch of their usage", "how about
configuring % of the session and % of the week separately?" then "yes", "yes, a user might want to continue the work
manually in their own session", and "disable that fit check when resume is on". The grid "PR Watch may use" has the
5-hour window and week (No limit, 5, 10, 20, 30, 50 %). The grid "Stop PR Watch when I'm at" has the window and week
(Off, 70, 80, 90 %). They are in `config.json` as `usage.window`, `week`, `stop_window`, `stop_week`. The page saves
them as text, and `bin/planusage/limits.py` settings() reads numbers. They are greyed until the read is on. Turning
the read on with no limit set picks week 20 %, no 5 h cap, both stops 90 %. The page fills them, and `save.done` does
it for any other writer. The week's share is a line from 0 at twice the calendar's pace into one day's head start,
with a rounded corner. It is `limits.budget_at()`, the 2026-10-20 curve of the dev board's gate. The window's is a
plain cap. The stops count the whole plan (your sessions, the web, the phone), and they hold also in the week's last
12 hours. The shares do not. A pass of any kind starts only if three amounts stay under the limit. Passes are reviews,
private reviews, short passes, Auto-fix, ticket sessions and the review answering your session, never your own
sessions. The first amount is PR Watch's use so far. The second is what the running passes still cost (their kind's
average less their units so far). The third is one average pass of its kind (the last 7 days; a kind with no pass
takes the average of all). The limit is checked in `bin/planusage/hold.py`, at the host's `pass.start` point. The
first that holds wins (week stop, 5 h stop, week budget, 5 h window). The resume row under the budget ("resume 18 % ·
gap [switch] 1 %", `usage.resume`, `usage.gap`) picks the mode. The default gap is what the line climbs in about 8
hours. On, passes stop at the line and go on once PR Watch's use is under the line less the gap. No pass cost is
counted (`usage/held.json`). Off, it is the room check alone. Before the units a % costs are learned, or with the read
failed, nothing is held. A held PR stays in line (its `usage` hold in `background/held.json`). Its card says "Waits:
week budget · Tue 23:30". Build it and a ticket's start say the same and wait. Auto-fix retries at the next check. One
notification a day says PR Watch waits (`usage/told.json`). `usage/waits.json` keeps what holds each kind for the
tab's head, and `usage/series.json` PR Watch's week use every 15 minutes for its chart.
