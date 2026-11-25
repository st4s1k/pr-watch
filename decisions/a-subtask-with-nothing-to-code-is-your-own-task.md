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
with only the f, l and a flags, and `bash -n <script>` in its own checkout. Why: API-8119 is a staging walk with no
code, and its plan session had no word to hand it back. Not yours goes back to Plan at the next check while Jira says
the ticket is yours. API-8118's build could not make a script executable, and the maintainer's verify skill asks for
`pgrep -fl`. The maintainer, 13:29: "Your own task row", "Plan and build", "Allow both" (topic own-task-word).
Then (2026-11-12 17:21, claimed-session-told): an own task ends by itself when a PR of yours opens on its ticket.
The app gives the ticket back at the next check, as `prw unclaim-ticket` does, and the PR runs as any PR of yours.
A plain claim stays until you let it go. Why: API-8119 was an own task with "no code", then its story's session
wrote code and opened orders #206. The old claim stopped the fix session on the review's two findings. The
maintainer, 17:19: "shouldn't there be a software condition/trigger, if problems found start fix session or
something?". The dev chat decided, the maintainer remote. Built by the item `own-task-ends-at-pr`.

Renamed from `prw own` to `prw yield` on 2026-11-20: the maintainer chose the word. The old word is not kept.

Then (2026-11-26 01:40, manual-steps): a ticket is sorted as code, manual or both from its text, before any session starts. A
manual ticket starts no plan session. It is your own task from the sort, and a press switches the sort. The manual steps
show as a checklist in the ticket's Detail view, from the plan's `By hand:` part or from the sort, and each step ticks.
When every step is ticked, Done moves Jira to the ticket's next status by the Jira moves map and clears the "You:" line.
Until then the line wraps and is never cut. The sort reads the description's "Type:" line first. A manual ticket that names an evidence location ends when its PR opens, by the rule above. Why: API-8153's code merged in accounts #191 and its plan has a By hand part
no session can do. The row showed the part cut on one line, with no way to say it is done.
Also a claimed ticket ran a whole plan session before it said there was nothing to code. In the sprint 46 of 100 tickets are release checklist tasks of this kind. The maintainer, 01:40: "app should be able to discern
coding requirements and manual requirements, soon will be tasks that could have no coding requirements at all, and we
need to be able to handle that", then "ok" to the three parts (topic egui-ships). Built by the item
`item-a-ticket-is-sorted-as`; part 1 waits for a mockup the maintainer accepts.
