---
name: pet-project-light
description: "PR Watch is a pet project; keep process light — short items, smallest build, tests only where a break hurts, batched releases"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 46415179-672f-4f61-8a92-d86a40061060
  modified: 2026-10-22T21:15:29.777Z
---

PR Watch is a pet project. Prefer the smallest thing that works over the "right" process. Speed of delivery and
economy come first; more tests and hardening come later ("we can reinforce it later, cover with more tests and stuff,
main thing how is speed of delivery and economy", 2026-10-22).

**Why:** the maintainer, 2026-10-22: "is our development too 'right', this is a pet project after all, what can be
done quick and painless?", then "all three" (DECISIONS "PR Watch is a pet project: keep the process light", 7061f810).
One queue-folder part took 3.5 h and 35 files; README pictures blocked releases 40 min; the full TypeScript port was
planned at 27-53 runner hours.

Short horizons: no week-long plans or trials. Compare after a handful of builds or the next day ("a week after? how
long do you think I'm planning into the future? please don't make such big plans", 2026-10-23).

**How to apply:** when queuing (my agents' briefs too): items about 10 lines, what you'll see plus the smallest build,
no XL; tests only for PR Watch's pushes, merges, replies, state. Before proposing a process, a check or a guard, ask
whether a pet project needs it. Related: [[decisions-not-memory]], [[settle-before-queue]], [[automate-repeats]].
