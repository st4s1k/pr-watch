---
name: open-questions
description: Questions put to the maintainer on 2026-10-01 that are still unanswered; ask again or act on the answer
metadata:
  node_type: memory
  type: project
  originSessionId: 20e1b9de-1c33-4246-8a7a-f7a8301824c7
  modified: 2026-10-26T10:42:02.026Z
---

Unanswered at the end of the 2026-10-01 session (newest first). Each needs the maintainer's answer before it is
built; none is queued.

Open as of 2026-10-03 03:40 (asked again that night; delete each once answered or queued):

- 2026-10-26, title room on My PRs cards ("why is the title so crammed"): the 236px state column (dashboard/ui/prrow/prrow.css:48) cuts every card title short. Three ways in dev/mockups/card-type-roles/title-room.png; all break the settled "#97 ↗ in a 62px column after the title" rule. Ask as a quiz, my pick 3 (title on its own line, state under it).

- 2026-10-19, disk load, answered 2026-10-20: cp -c yes (queued 09), idle reviews not now, handed clash rewrite yes (queued 08 as a follow-up: both had shipped), old test run killed. Still open: Spotlight privacy for tickets/.pr-watch/checkouts (by hand). The "says stuck" bug was queued 2026-10-20 (bugs 10).

- 2026-10-13: (a) after a rebase or retarget, tell the PR's session ("rebased #197 onto main cd3771b, patches
  unchanged" / "not rebased: conflict in X.java, yours to do"); (b) `pr-watch-ctl.sh switches <repo> <pr>` prints
  Auto-fix, Auto-push, Auto-merge, Auto-rebase and the hours. Both queued 2026-10-13 ("yes, queue both"). On ship of (b), tell the
  api ticket-workflow session to use it. See [[github-side-split]].
(Done or settled: 2026-10-13 "your picks are reasonable": claim per repo, the five parked items, the flaky count and /devboard in subfolders, all queued; pulse page B with main's CI queued as three items (pulse log, main's CI, the page) and the running-check card fix queued as a bug (2026-10-08); layouts' three unanimous ideas and dropping "ran a command" rows queued 2026-10-08; Quit keeps asking only while a review runs (2026-10-08); no team-lead view (DECISIONS, 2026-10-03); Logs events rows = look A's rows (2026-10-08); menu-bar panel keeps its accepted look under look A (2026-10-08); Send to session = Open channel; Reviews at once shipped; Logs rows = B; no default review limits; Rebase now asks first and End session (both in DECISIONS); the flaky tests: queued and built 2026-10-04.)

**Why:** after a /clear the answers would otherwise be lost; WORK.md's "Waiting for the maintainer" could not be
pushed while the runner was building.

**How to apply:** at the start of the next pr-watch session, bring these up briefly (fewer, sharper: the top ones
first), and delete each line once answered or queued. Related: [[panel-design-accepted]], [[autorebase-tell-on-ship]].
