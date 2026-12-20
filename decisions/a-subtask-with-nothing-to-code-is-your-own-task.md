---
name: a-subtask-with-nothing-to-code-is-your-own-task
date: 2026-11-09
section: how-we-build
state: in force
---

# A ticket with nothing to code goes to Local work first; only parts it leaves as yours, or `ticket-workflow yield <KEY> "<why>"`, become your own task (2026-12-20).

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

Then (2026-11-26 about 01:55, generic-kinds): the sort has four generic kinds, named by who does the work. Code changes code and
opens a PR, and a session builds it. Check verifies or rehearses in a live environment, you run the steps and a session
writes the record. Write is a document, register, runbook or definition, a session drafts it and you review it. Decide is
a choice between options, a session gathers the facts and you decide. A ticket can have several kinds. API-8153 is Code
and Check. So "code, manual or both" above reads as these kinds, and a ticket with no Code kind starts no plan session.
The code holds no project word. By default the sort reads any ticket's text. A user may keep a word map in their own config, one per project. Examples are "Type: Verify" for Check, "Define" for Write and "Implement" for Code. Nothing ships
for any company. A ticket the sort cannot place shows "Not sorted", and one press picks its kind and is kept for that
ticket. Why: one project's sprint has 46 of 100 tickets of readiness work with no code, and PR Watch is not used only
in that project. The maintainer, 01:55: "PR watch is a universal tool, so it should have some generic categories for
types of tickets", "it will not be used only in this project", then "yes" (topic egui-ships).

Then (2026-12-04, ticket-steps): no sort and no kinds. Every ticket gets one plan, a list of steps, each marked Agent or
You. Agent steps end in a PR, as today. A ticket with no Agent steps left is your own task, and the row says
"Yours · N steps left". Detail shows the steps: Agent steps with their state, You steps with a tick box. A press on a
step's owner word hands it over. The owner words show only when a ticket mixes both. The plan's own work is not a step,
and the PR link sits in the Detail head. When every You step is ticked, Done moves the ticket to its next status on the
board. The plan reads the ticket's text first. It opens code only when a step needs it, so a ticket with nothing to
code costs a short plan. It works the same for any board, code host and model, and the model call goes through the
app's model setting. Why: on 2026-12-04 the maintainer turned down the four-kinds mockup. The maintainer said "too many actions clicks steps add
friction and confusion, there should be good reason to have something", "it should not be tailored to this project,
company or my taste only", "any board, any git host", "any AI model", "necessary abstractions not overly abstract".
Then came "lgtm" to ~/.pr-watch-dev/mockups/ticket-steps/ticket-steps-dark.png. It came with three fixes. Owner words show only on a mixed
ticket, the plan is no step, and one PR link sits in the head.
Was: the 2026-11-26 Thens. A sort before any session into four kinds (Code, Check, Write, Decide), a word map per
project, "Not sorted" and a pick.

Then (2026-12-20): a plan with no Agent step is no longer your own task at once. A Local work session looks first, and only
a part that it marks `yours` becomes your task. `ticket-workflow yield` stays as it was, and so does a press that gives you
the last Agent step. The move in Jira: "Jira moves map each point of a ticket's work to a status", Then 2026-12-20.
Was: A subtask with nothing to code is your own task: `prw yield <KEY> "<why>"` hands it back (2026-11-09).
