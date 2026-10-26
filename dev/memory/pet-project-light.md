---
name: pet-project-light
description: "PR Watch is a pet project; keep process light — short items, smallest build, tests only where a break hurts; a release per main/bugs item; features ship fully covered by their own tests (2026-10-26)"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 46415179-672f-4f61-8a92-d86a40061060
  modified: 2026-10-26T14:10:02.988Z
---

PR Watch is a pet project. Prefer the smallest thing that works over the "right" process. Speed of delivery and
economy come first; more tests and hardening come later ("we can reinforce it later, cover with more tests and stuff,
main thing how is speed of delivery and economy", 2026-10-22).

**Why:** the maintainer, 2026-10-22: "is our development too 'right', this is a pet project after all, what can be
done quick and painless?", then "all three" (DECISIONS "PR Watch is a pet project: keep the process light", 7061f810).
One queue-folder part took 3.5 h and 35 files; README pictures blocked releases 40 min; the full TypeScript port was
planned at 27-53 runner hours.

Releases (2026-10-23, replaces "batched every 3 h, the suite holds a cut"): "I want things released as soon as main
queue or bugs get done, not tests, tests go along but don't decide the release". A test fix alone ships with the next one.
Changed for FEATURE builds 2026-10-26: "no feature build goes untested (fully)", "I meant fully covered with tests the feature": every feature ships fully covered by its own tests, looks included (see [[test-later-mode]]); "tests only where a break hurts" and "the maintainer is the page's test" now hold only for bug and tools builds.

Short horizons: no week-long plans or trials. Compare after a handful of builds or the next day ("a week after? how
long do you think I'm planning into the future? please don't make such big plans", 2026-10-23).

**How to apply:** when queuing (my agents' briefs too): items about 10 lines, what you'll see plus the smallest build,
no XL; tests only for PR Watch's pushes, merges, replies, state. Before proposing a process, a check or a guard, ask
whether a pet project needs it. Related: [[decisions-not-memory]], [[settle-before-queue]], [[automate-repeats]].

**The maintainer is the page's test (2026-10-23):** "I'm your headless chrome remember?". An item's Test line for a
look says "none; the maintainer checks it in the app", never "the builder checks it in a shot". Mockups before
queuing stay (they are the preview, not a test).
