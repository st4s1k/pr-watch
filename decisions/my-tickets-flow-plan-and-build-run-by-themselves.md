---
name: my-tickets-flow-plan-and-build-run-by-themselves
date: 2026-10-09
section: product
state: in force
---

# My tickets' flow: Plan and Build run by themselves, each while its switch is on; both off by default.

They are set in config.json's block `tickets` (`bin/tickets/flow.py`). Each runs after each check, inside the working hours only. Plan
(`auto_plan`) starts PR Watch's session, as Start does. It starts one on each To Do ticket of your active sprints that
nobody is on and nothing open blocks. It goes in the rows' order, which is the sprint that ends first, then Jira's
rank. Sessions at once (`at_once`, 1 to 4, default 1) counts a session from its start until its draft PR. It counts it
also while it asks you or waits for Build it. A Start you press runs at once and counts too. The others say "Queued ·
1st" and have no Start. Plan never starts again a ticket its session had. One that ended, failed or that you stopped
is yours to Resume. It plans a story through its subtasks (Then, below), and none while the story's session ended on a
ticket still yours. One of its starts that fails holds Plan, and is tried again at the next check. Build
(`auto_build`) says Build it for you to every plan that is ready, whatever its points. Build has no cap. Neither acts
on a ticket you claimed. The switches are a stepper at the top of My tickets, under its line, with a Jira login. It is
My PRs' flow (`ui/mineflow/`) with Plan and Build, then "then My PRs: Review, Fix, Push, Merge" in a column twice as
wide. A switch turns as My PRs' do (`pr-watch-ctl.sh ticket-plan-on`, …), so each keeps a settings.log line and its
"?" words. Sessions at once is in a section of Settings, **Tickets**, after My PRs, as a plain field, checked as you
type and by Save. The stepper sits in the page, not in the tab's part, so the tour can show it from the main page. It
adds about 6 KB with the Settings section and the tour's stops (`dashboard_bytes` raised).
Why: specs/mytickets.md (part 3). The maintainer, 2026-10-09: "with toggles like auto-implement", then "I'll leave it
up to you to improve and brainstorm about it". The hours: what runs on its own keeps to them (above). The count: a
session that waits for you still holds its Claude session, and at the draft PR My PRs' flow takes over. No Start on a
queued row: the queue keeps to its number, as the review queues do. The hold: a missing skill or a stopped tmux would
fail every ticket of the sprint, one per check.
Then (2026-10-12) Plan starts the story, as Start does, never its subtasks one by one. Sessions at once counts
stories, and "Queued · 1st" shows on the story's row. It takes the story's subtasks that are To Do in an active
sprint, nobody is on, and only the story's own subtasks block. Why: the maintainer, 2026-10-12: "when I auto-start
working on a ticket, its the parent, subtasks go along with it".
Then (2026-10-13) Ready waits for the PR into the default branch with its checks passed. Why: a stacked PR, its review
clear, was marked ready with no CI run on it; its repo's CI runs only on PRs into main. Teammates heard it was ready.
Then (2026-10-15) a ready plan Build takes has no Build it. Its row says "Builds by itself · waiting since 20:31".
After 10 minutes of waiting inside the working hours it turns amber, "waiting 12 min, longer than usual", and one
Errors record per ticket says why. It goes when the build starts. With Build off, Build it shows. Code decides it from
the switch and the start's record (`bin/tickets/buildwait.py`). Why: the maintainer, 2026-10-15: "don't display build
it if auto build is on, I want it to be obvious if it takes too long and bother you about it".
Then (2026-10-16) Build has no points cap: `build_max_points` (3; a ticket with no points never built by itself) is
gone, with its Settings field. A config that still has the key is read as before and drops it at the next save.
Why: the cap was Claude's addition, never asked for. The maintainer, 2026-10-13, on a ticket with no points waiting
for Build it with Build on: "what's up with that points bs, did I ask for it?", then "why is it waiting for build
it?".
Then (2026-10-17) Plan resumes once a session whose window ended by itself, on a ticket still yours. That is a crash
or a restart of the Mac, where the record says "crashed", which only the sweep sets. A second end, Stop, a merge or a
failed start stay yours to Resume. The mark `autoResumed` rides on every later Resume, so once holds. It counts as a
place while the ticket is before its draft PR. Old records have no mark and are never resumed.
Why: the maintainer, 2026-10-13: "as soon as a ticket is assigned to me, my tickets flow enabled starts everything ...
until it waits for an approval, and then it merges on its own without me doing anything"; "consistency and congruency
is key".
Then (2026-10-17) Ready goes: the PR opens ready (rule above); an old config's `auto_ready` is read as nothing and
drops at the next save.
Then (2026-11-03): Plan also starts a ticket of yours in an active sprint if it is In Progress. It must have no branch
on origin that names its key, no PR and no session. The other rules stay. Nothing blocks it, it heads no subtasks, and
a ticket you claimed is left alone. Was: To Do tickets only. The risk is that a ticket you work on by hand, with
nothing pushed yet, gets a second worker. So a branch on origin that names the key counts as work. Why: the
maintainer, quiz 2026-11-03 about 12:05: "Yes, those too".
Then (2026-11-03, 22:52), on start-on-delivered-ticket: "no PR" means a PR in any state (open, merged or closed). Plan
by itself and Start skip such a ticket quietly. They show no line, as the old app did (bin/tickets/autoplan.py:74,
start.py:207). Quiz pick: "Quiet skip now (Recommended)".
Then (2026-11-12): a Jira link to another ticket is words only, never a wait. A row with an open "is blocked by" or
"depends on" link says so under its state line, "Jira: blocked by ABC-9 · In Progress". The key opens the blocker in
Jira, and several links show the first and a count. Plan by itself leaves such a ticket as before, Start starts it,
and a story's link does not hold its subtasks. Only a story's own subtasks wait for each other. Jira's status
"Blocked" with no link is no wait either. Why: the dev chat's pick on 2026-11-12, 15:08 and 15:33, while the
maintainer was remote (topic blocked-by). Every real link of two months sat on a story, and the maintainer built one
story's subtasks under its link. A wait state for five tickets costs a step word, a flow rule and pinned tests. The
risk is that Plan starts a subtask of a story that really is blocked. The story's row now says so.
