---
name: pr-watch-is-a-pet-project-keep-the-process-light
date: 2026-10-22
section: how-we-build
state: in force
---

# PR Watch is a pet project: keep the process light.

Three rules (2026-10-22). (1) Builds land on main one
by one, and each Queue or Bugs item is released right after its push. Tests never decide a release. No suite runs
before a cut. The tests job tests each release beside the builds and queues what fails as test bugs. A tests-runner
fix is not released by itself. It goes out with the next release, or with the watchdog's cut once the newest tag is 3
h old. Tools items are never released. The maintainer, 2026-10-23: "I want things released as soon as main queue or
bugs get done, not tests, tests go along but don't decide the release". Before (2026-10-22/23): a release at most
every 3 h, and a suite before each cut that held it for new failures. On 2026-10-23 that suite held every push about 2
h under the ship lock. (2) An item is short, about 10 lines, with what you'll see and then the smallest build that
does it. No spec essays, no XL (split it). Tests are written where a break would hurt the user (PR Watch's pushes,
merges, replies, state). They are not for the dev board or the runner's own looks. (3) Of the dev side's move to
TypeScript, only the queue code is ported now. The rest moves file by file as builds touch it (the ratchet and the
boy-scout port in "The dev side is TypeScript"). Why: one queue-folder part took 3.5 hours and 35 files. The README
pictures blocked releases for 40 minutes. The full port was planned at 27-53 runner hours. The maintainer, 2026-10-22:
"is our development too 'right', this is a pet project after all, what can be done quick and painless?", then "all
three".
Then (2026-10-26): rule (2)'s "tests only where a break would hurt" no longer holds for features. A feature ships
fully covered by its own tests ("Shipping never waits for tests", its Then of 2026-10-26). Bug and tools builds keep
it. Also (2026-10-23): short horizons: no week-long plans or trials; compare after a handful of builds or the next
day. The maintainer: "a week after? how long do you think I'm planning into the future? please don't make such big
plans". Before proposing a process, a check or a guard, ask whether a pet project needs it.
Then (2026-10-27): see Tests.
Then (2026-11-12 14:34, slices-in-ui): an item has one level of cut, the part. A part too big for one build is cut
into more parts, and the item's "Built in N parts" is written again. No slice. The devboard's Parts row then always
has a total. A fold-out under it lists each part as done, in hand or to come, on the app lane's card too. Why: the
plan session cut parts into slices by itself from 2026-11-10 on, and no file held their total. On "The dev tools move
to Rust" the row said "4th slice" while the plan said 5 were the total, then 6. The maintainer, 13:07: "unclear how
many slices in total", and 14:34: "yes to all slices-in-ui".
