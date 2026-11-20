---
name: a-subtask-with-nothing-to-code-is-your-own-task
date: 2026-11-09
section: how-we-build
state: in force
---

# A subtask with nothing to code is your own task: `prw yield <KEY> "<why>"` hands it back (2026-11-09).

A plan or
build session says it last, after plan.md and `prw now`. It takes a subtask or a lone ticket, never a story. It is
a claim marked as an own task, so the ticket stays out of Plan, its session ends and Start is blocked. My tickets
shows "Your own task · <why>" with no button, and the reminder after 4 hours still comes. The guard lets a ticket
session run `git update-index --chmod=+x <path>` in its own checkout. It also lets the session run a read-only `pgrep`
with only the f, l and a flags, and `bash -n <script>` in its own checkout. Why: API-5109 is a staging walk with no
code, and its plan session had no word to hand it back. Not yours goes back to Plan at the next check while Jira says
the ticket is yours. API-5108's build could not make a script executable, and the maintainer's verify skill asks for
`pgrep -fl`. The maintainer, 13:29: "Your own task row", "Plan and build", "Allow both" (topic own-task-word).
Then (2026-11-12 17:21, claimed-session-told): an own task ends by itself when a PR of yours opens on its ticket.
The app gives the ticket back at the next check, as `prw unclaim-ticket` does, and the PR runs as any PR of yours.
A plain claim stays until you let it go. Why: API-5109 was an own task with "no code", then its story's session
wrote code and opened orders #206. The old claim stopped the fix session on the review's two findings. The
maintainer, 17:19: "shouldn't there be a software condition/trigger, if problems found start fix session or
something?". The dev chat decided, the maintainer remote. Built by the item `own-task-ends-at-pr`.

Renamed from `prw own` to `prw yield` on 2026-11-20: the maintainer chose the word. The old word is not kept.
