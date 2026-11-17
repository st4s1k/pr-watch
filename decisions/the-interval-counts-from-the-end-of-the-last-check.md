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
