---
name: build-small-tools-here
description: "a small tools change the dev session already understands is built here at once, test first; only bigger ones go to the tools queue"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 9de3aa59-02db-4d3e-95a1-503cd740a3ae
  modified: 2026-10-13T18:10:19.852Z
---

A small (S) tools change whose code the dev session already has open from the talk: build it here at once, test
first (red, then green), run the runner's tests (`node --test runner/ts/tests/*.test.mjs`) and the part's own
Python tests, commit, then a second commit "work.md: <title> done (<sha>)" that moves its item to dev/work.md's Done
(the board's Tools done card reads only those), push main, and say so in one line. Bigger items still go to work.md for the tools runner,
with the exact files and lines in the item so its builder skips the reading.

**Why:** the maintainer, 2026-10-13, after three such changes took about 15 minutes by hand: "do you see how quickly
you implemented stuff, imagine if you'd have queued them ... it would take forever to ship them", then "ok" to this
way. The queue's slowness was waiting (2.5 h on the usage gate, then paused for the move), a cold start and more
steps, not building.

**How to apply:** before a hand commit, read state/tools-flight.json: with a tools build in flight, wait for it to
ship, or commit and rebase its branch at once if it parks ([[tools-hand-commits-park]]). Keep step 4's heading and
other text the runner's tests read. After the move into pr-watch ([[tools-local-only]]) the same holds for dev/ on
pr-watch main. Related: [[tools-queue]], [[test-later-mode]].

Commit before syncing: `git commit`, then `git fetch && git rebase origin/main`, never `git pull --autostash` over
uncommitted edits. 2026-10-13 an autostash met the tools runner's lock item and the next commit carried conflict
markers into two runner files (fixed in 8a3e40ca within 4 min).
