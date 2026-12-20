---
name: the-check-loop-runs-inside-prw-serve-one-check-at
date: 2026-10-30
section: how-we-build
state: in force
---

# The check loop runs inside the app, one check at a time (2026-10-30; no `prw serve`, 2026-12-01).

A check starts at once, then
`check_interval` seconds after the last one ended (60 by default, 30 at least). Outside the working hours it waits
`after_hours_interval` (3600, 60 at least). 0 is Manual in both, and then only Check now checks. The hours are read in
local time. Check now pressed during a check waits for the next one. Shut down is kept in pr-watch.db and holds after
a restart until Power on; Power on checks at once, except in Manual. While GitHub cannot be reached nothing is
checked. There is one line, `paused: can't reach GitHub`, and one look every 30 s until it answers. Changes on a PR
you are in are a new comment, an approval, a merge, a close and a required check turning red. Each is one line in
`events.log` and one notification by `notifications.on` and the kind's own switch, none outside the working hours. A
PR prw sees for the first time is no news. A change is one row of `KINDS` in `features/loop/src/events.rs`.
Why: this implements "The check loop inside prw serve" under the maintainer's 2026-10-30 choice for bigger items with no releases. One process
does what the LaunchAgent, the server and the review timer did.
Then (2026-12-01): that process is the app itself, with the window hidden in the menu bar, and `prw serve` goes
away ("There is no server"). The check, its intervals and its events are as above.
Was: the loop ran inside `prw serve`.
