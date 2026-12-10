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
