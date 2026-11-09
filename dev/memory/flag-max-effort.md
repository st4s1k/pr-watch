---
name: flag-max-effort
description: "When a request deserves /effort max, say so in one line at the top and wait; ask the maintainer to type /effort medium once it is settled"
metadata:
  type: feedback
---

The maintainer works at medium and switches to max by hand. When a request deserves max, start the reply with "Worth `/effort max`, <why>" and wait. Do not spend a medium answer and redo it.

Worth max are hard-to-reverse design (storage, state model, platform move, licensing). Also root-cause hunts across many files and logs, plans with many dependencies, comparisons where facts need checking. Not worth it are status, queueing, small fixes, quick facts.

**Why:** 2026-10-29 "tell me when a prompt warrants max, I'm going back to medium now".

**How:** once the hard topic is settled and what follows is routine, end with "Back to `/effort medium`, if you type it, <why>". I cannot change my own effort (2026-11-05 I wrote it bare and they asked why).
