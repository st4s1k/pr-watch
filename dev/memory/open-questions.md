---
name: open-questions
description: "Questions put to the maintainer on 2026-10-01 that are still unanswered; ask again or act on the answer"
metadata:
  type: project
---

Unanswered at the end of the 2026-10-01 session (newest first). Each needs the maintainer's answer before it is
built; none is queued.

Open as of 2026-10-03 03:40 (asked again that night; delete each once answered or queued):

- 2026-10-19, disk load (dev/notes/disk-load-2026-10-19.md, pros and cons there): (a) `cp -c` copies in the tests,
  advised yes; (b) end idle review sessions after an hour, advised not now; (c) the maintainer adds
  tickets/.pr-watch/checkouts to Spotlight's privacy list and kills the old test run (59432 62848). Also: the clash
  of the two handed-change bugs (keep "never put to the review", rewrite the other), and queue the bug "auto-rebase
  of a PR whose handed move is done says stuck, yours to do".

- 2026-10-13: (a) after a rebase or retarget, tell the PR's session ("rebased #197 onto main cd3771b, patches
  unchanged" / "not rebased: conflict in X.java, yours to do"); (b) `pr-watch-ctl.sh switches <repo> <pr>` prints
  Auto-fix, Auto-push, Auto-merge, Auto-rebase and the hours. Both queued 2026-10-13 ("yes, queue both"). On ship of (b), tell the
  api ticket-workflow session to use it. See [[github-side-split]].
(Done or settled: 2026-10-13 "your picks are reasonable": claim per repo, the five parked items, the flaky count and /devboard in subfolders, all queued; pulse page B with main's CI queued as three items (pulse log, main's CI, the page) and the running-check card fix queued as a bug (2026-10-08); layouts' three unanimous ideas and dropping "ran a command" rows queued 2026-10-08; Quit keeps asking only while a review runs (2026-10-08); no team-lead view (DECISIONS, 2026-10-03); Logs events rows = look A's rows (2026-10-08); menu-bar panel keeps its accepted look under look A (2026-10-08); Send to session = Open channel; Reviews at once shipped; Logs rows = B; no default review limits; Rebase now asks first and End session (both in DECISIONS); the flaky tests: queued and built 2026-10-04.)

**Why:** after a /clear the answers would otherwise be lost; WORK.md's "Waiting for the maintainer" could not be
pushed while the runner was building.

**How to apply:** at the start of the next pr-watch session, bring these up briefly (fewer, sharper: the top ones
first), and delete each line once answered or queued. Related: [[panel-design-accepted]], [[autorebase-tell-on-ship]].
