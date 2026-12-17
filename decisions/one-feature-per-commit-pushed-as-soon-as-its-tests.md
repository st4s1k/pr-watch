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
