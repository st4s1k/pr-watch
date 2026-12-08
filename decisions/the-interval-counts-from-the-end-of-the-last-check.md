---
name: the-interval-counts-from-the-end-of-the-last-check
date: 2026-09-28
section: product
state: in force
---

# The interval counts from the end of the last check; checks never overlap.

The next check starts
check_interval seconds after the last one ended. Check now pressed while a check runs waits for it, then checks
right after; it never stops the running check.
Why: the maintainer: "make sure the new countdown starts after the check is finished, to avoid parallel checks
overlapping because a check took more than a minute".

Then (2026-12-08, topic check-gap): a check that first sees a PR behind main or in conflict starts the next check at once.
Check now does the same. The second sighting then comes one check later, about a minute, as "A PR's state is kept
and owned" needs. Every other check keeps the pause after its end. Why: a check ran about 2 minutes, so a rebase
waited 5 to 8 minutes after main moved. An interval counted from each start would run afternoon checks back to back.
Even after the fix in the bugs queue, those checks take about 75 s. The maintainer picked this in the quiz of 2026-12-08.
