---
name: one-feature-per-commit-pushed-as-soon-as-its-tests
date: 2026-10-23
section: how-we-build
state: in force
---

# One feature per commit, pushed as soon as its tests pass; releases are tags.

Installs update per release.
Why: a batch holds every finished feature back until the slowest passes; one 20-item round took over 3 hours.
Then (2026-10-23): each Queue or Bugs item is released right after its push; see "PR Watch is a pet project".

Then (2026-12-10, topic ship-lock-waits): ready commits from every lane join one short cross-lane merge-train (up to 2 minutes or 6 commits). One check runs on the train tip, and a green check pushes the whole batch. A red check bisects out only the bad commit. Why: per-commit checks and replays took 2.6 cargo runs per shipped item and held Mac slots for 910 minutes in half a day. The maintainer picked the merge-train in quiz [speed-1].

Then (2026-12-17, topic hunt-speed-and-stability): a ship that waits for the train is checked alone meanwhile, two at a time. One that fails alone leaves the line and goes back to its builder. After a red check of the train, every car that failed alone leaves at once, and the rest gets one new check. The bisect runs only when no car failed alone, and the part it proves green lands at once, before the rest is checked. The check of the train's tip still decides what lands. The dev chat added this. Why: that day seven train checks in a row failed, each by one commit's own fault, and nothing landed for over half an hour while eight ships waited.

Then (2026-12-17, topic hunt-speed-and-stability): when the train takes a ship alone, that ship's own check ends at once, because the train checks the same change. With two or more cars the own checks go on, since they find the red car without a bisect. The dev chat added this. Why: both checks ran side by side, 14 of the 20 machines GitHub gives the repo, and the train check waited for machines.

Then (2026-12-21): when that ship runs in another process than the train's leader, the leader leaves it a stop mark, and the ship ends its own check at its next look, within 5 seconds. The dev chat decided this. Why: the leader cannot end a check another process started, so that ship's check ran to its end, a second check of the same commit holding one of the two own-check slots.

Then (2026-12-18, topic hunt-speed-and-stability): a tree lands on main only with a green full check of its own sha (or of one that differs only by files with nothing to check). This holds for a ship, the merge train, the doctor's push and `hand-push`; when main moved while the train was checked, the new tip is restacked and checked in full under the landing lock before the push, and a red there goes the normal red way on the new base. The dev chat added this. Why: on 2026-12-17 a green change landed on a moved main with the short check only, and main stayed red until a cure landed by hand; the full check costs about 2 minutes more (short 5.7, full 8.0 minutes in the middle of GitHub runs that day).
