---
name: start-on-a-ticket-one-pr-watch-session-per-story
date: 2026-10-09
section: product
state: in force
---

# Start on a ticket: one PR Watch session per story, in its own clone; its start makes the one Jira move.

Start
shows on a To Do ticket nobody is on. It looks again at the ticket's branches first, then asks who is on it (the
rule above). The repo is the watched one with most PRs and branches of the ticket's parent and its children. Then the
one the title's leading [tag] or the ticket's Jira component names, case ignored. Then the one whose PR Watch clone at
origin's main holds a file the title names (a CamelCase name). Else the only one. Else the first, and the session
asks. The session runs in a worktree of PR Watch's clone at origin's main,
`<state_dir>/checkouts/.dev/<repo>-<STORY>`, named `<STORY> · Implementing`. So the PR's card later finds it as the
ticket's dev session. Its model is a new row of Model per review, "Implementing a ticket" (Opus by default). Its start
and end are lines in `sessions.log`, so Activity's models of the week count it. Once its session runs, by your Start
or by Plan by itself, the next check moves the ticket from To Do to In Progress. The transition is to "In Progress" by
name, else the first into Jira's "in progress" category. A ticket not in To Do is never moved. The start keeps what
the move did, so it moves once. Build it, Stop, an ended session and a Resume move nothing. A Jira call that failed
keeps nothing. It shows in the Errors panel, and the next check tries again. PR Watch's own code makes the move, never
a session, a skill or a prompt. A subtask that waits moves when its own session starts. Settings › Automation's switch
In Progress when it starts (`tickets.in_progress_at_start`, on by default) turns the move off. Then (2026-10-19): that
move is the first row of Settings › Tickets › Jira moves, and the switch is gone (see "Jira moves map each point of a
ticket's work to a status"). Build it only tells the session, through the messenger. The row says each state; one that
could not start has Start, one that ended has Resume, which keeps its repo. A story's subtasks go one at a time. Start
on another one, while the story's session runs or its PR is open, makes the same checks. Then it waits, and its row
says "Waits for ABC-11's PR". After each check of the watcher, once that PR is open, or its ticket left you, the next
one starts. A PR counts as open once its step is past `pr`. Merged or closed counts too. Blockers first (Jira's Blocks
or Depends link), then Jira's rank. A subtask left at its plan with no session (its session ended when the story's
took another). It starts the same way once every subtask it needs is merged or closed. Until then its row says "it
waits for ABC-11" (stalled.py). While that session still builds, before its PR, the others wait. A new session takes
it in a worktree of its own, `<repo>-<KEY>`, as the guard names one ticket, its folder and its branch. The one before
ends first, so it is still one session at a time per story in each repo. Its base: the open PR's branch when the
subtask needs it, else main. Jira linking the two (depends on, or is blocked by) settles it in code. The first prompt
says that branch is its base. Without a link the session looks whether its change needs code only that PR has, and
never asks. This is pr-implement's Branch step, and its plan's `Base:` line says which and why. When the base PR
merges, PR Watch's rebase and retarget move the stacked PR onto main, as for any PR of yours built on another. Before
the push, `step <KEY> pr` asks Jira whether the ticket is still yours. Reassigned, Done, or out of the active sprint
it was in at its start. In those cases the session stops there and keeps its branch, worktree and plan, and the row
says why. A Jira that does not answer leaves it to the kept read.
Why: specs/mytickets.md (part 2), after a critic and a rival designer argued over the first draft. It had one session
per story, a plan before the build, and the one Jira move at the build "so your team and a second PR Watch see it
taken". It also had the subtasks in order, "the next one only once the previous PR is merged" (until 2026-10-15,
below), and a ticket that leaves you stopped "before the push". The maintainer, 2026-10-09: "I'll leave it up to you
to improve and brainstorm about it".
Then (2026-10-12) Start takes the story. Start, Resume and the ⋯ menu are on the story's row, never a subtask's;
a subtask's row shows its own state and keeps Build it. Start on a story starts its session on the first of its To
Do subtasks of yours (blockers first, then Jira's rank). The others wait, as above (`bin/tickets/storystart.py`).
Resume goes first: a session of the story's that ended, or could not start, on a subtask still open. A ticket of
yours with no subtasks at all starts as itself. A story with subtasks, none of them yours and open, starts nothing,
its row "No subtask of yours" (Then, 2026-10-15, below). Start in my session on a story says "let's work on <STORY>",
in the repo its subtasks point to. Why: the maintainer, 2026-10-12: "when I auto-start working on a ticket, its the
parent, subtasks go along with it". Then (2026-10-13) a ticket "[Trading] …Test waits for the messages it publishes",
with no PR of its parent yet, started in the first repo. Its session found the test only in trading and stopped to
ask. So the title's tag, the component and a file the title names come before the first repo (`bin/tickets/pick.py`,
`clonefiles.py`). Then (2026-10-13) the move comes at the start, not at Build it. A ticket stayed in To Do while its
row said "Planning · reading the ticket", and the maintainer: "when the ticket is planning that is already progress,
we started work on it, spending time on it, it is ours and we need to signal that". Then, 2026-10-15: "make sure it's
automated and not some prompting, I need robustness". The switch and its tour stop add about 0.5 KB to the page
(`dashboard_bytes` raised by that much).
Then (2026-10-15) plain rules, in code (`bin/tickets/family.py`'s `held()` and `opened()`). Every ticket on My tickets
lists all its subtasks under it, each with its assignee ("Nobody" for none) and its status. The read's family search
reads the subtasks of each open ticket of yours too (`search.family()`, 100 tickets a search). A subtask assigned to
you is built. They go one at a time, blockers first, then Jira's rank. Each has its own session whose guard holds its
key, folder and branch, with one PR each. A teammate's or nobody's subtask is listed only. PR Watch starts nothing on
it and writes nothing to it. Assigned to you in Jira, the next check takes it once the story's session is done with
the one before (`subtasks.assigned_since()`). It does so inside the working hours and once it is in an active sprint,
as Plan's starts. A story with subtasks, none of them yours and open, starts nothing. A story someone else has is
theirs. PR Watch writes nothing to it or any of its subtasks, even yours, and your subtasks of it say "Story is Ana
Lopes's". A subtask whose session already runs goes on to its PR, and the next one never starts, nor is it moved to In
Progress there. A story not read yet starts nothing until the next read. While the family search of a ticket fails (a
search per 100 tickets), that ticket starts nothing when it has no subtask known ("Its subtasks not read from Jira
yet"). It may have some. In testing it stays yours. A ticket of yours in a testing status (its name has "test" or
"QA", or Settings › Tickets' Testing statuses, `tickets.testing_statuses`, names it). A name Jira has no status of is
left out. Such a ticket, whoever has it, is still on My tickets (the search is `assignee = currentUser() OR (assignee
was currentUser() AND status in (…))`, Jira's status names read once a day, `bin/tickets/testing.py`). It is never
"reassigned" before the push (`left.py`). Start in my session, your own session, still shows on every unit of yours
(`family.listed()`). The field and its tour stop add 373 bytes to the page (`dashboard_bytes` raised by that). Why: on
API-4664, the maintainer's, with its seven subtasks unassigned and Open, PR Watch started the story as itself, one PR
for seven subtasks. Its subtasks were missing from My tickets. The maintainer, 2026-10-15: "basically any ticket in my
tickets should list all it's subtasks, even if they're not mine, but implement only mine, simple and straightforward,
even codable with if statements", replacing their words of the same day ("all the relevant subtasks are assigned to
me", "subtasks need AI to decide if the ticket is for me or devops"): no AI answer, no Jira assign. "if a ticket
(parent) is assigned to someone else, don't touch it, now it's someone elses responsibility, even if subtasks ans
statuses are mine", "show them"; a running one goes on: "it can happen, a ticket can be reassigned", "but only if it
is not currently in progress". "unless the ticket is in testing, it may be assigned to a tester, but it is still my
responsibility". "make sure it's automated and not some prompting, I need robustness".
Then (2026-10-15) the next subtask starts once the PR before it is open, not merged. On API-4664, API-4815 waited
for API-4814's PR #107 to merge, and #107 waited for a teammate's review, one review wait per subtask. The
maintainer: "why wait?", then "yes queue it, but I need work done this week". Each subtask keeps its own worktree
and branch, so the PR before stays as it is. The next one stacks on it or starts from main
(`bin/tickets/subtasks.py`'s `after_pr()`, `bin/ticketstart.py`'s `base_said()`).
Then (2026-10-13) every ticket's session picks its own base, never asking. It is main, or the branch of an open PR
(yours or a teammate's) whose code the change or a criterion's test needs. Its PR opens with `--base <that branch>`,
and the guard still lets it push only its own branch. The plan's `Base:` line says which and why. A decision handed
down (notes.md, a message of PR Watch's or another session's) carries its reason. The session checks the reason
against the code first, "do not ask" or not. A wrong reason is said in notes.md and the PR, and the skill's rule wins,
applied to the checked facts. A PR moving to another base changes its base first, then pushes. The push starts the
repo's CI, a base change alone does not. Why: API-4900's session asked whether to stack on trading #197 for a test
only #197 seemed to have; the maintainer: "it's a choice, a simple one, does it depend on 197? if yes then branch, I
shouldn't be telling it that". Its notes.md then said stack on #197, "do not ask again". But main had such a test.
So #199 opened on the wrong base, was moved to main after its push, and its CI never ran.
Then (2026-10-20) Start asks how far PR Watch goes, in a dialog (ui/startdialog/, the look in
~/.pr-watch-dev/mockups/specs/ticket-start-dialog-accepted.png). The choices are "Build it, then I decide" (its PRs wait for you in My PRs) or
"Fully automatic". With the second, its PRs get Auto-fix and Auto-push at first sight, and a fix session at once. The
choice is the story record's `full`. Its row says "· fully automatic" while the session starts or runs. The opened
ticket's "Its PRs" switch changes it later and flips the PRs it has open (`POST /api/tickets/auto`). The dialog opens
on My tickets' Fully automatic switch (below); a ticket Plan starts by itself, and a Resume, take it
(bin/tickets/automode.py). Why: the maintainer, 2026-10-20, "maybe a dialog?", "the dialog looks good". Not in scope:
My PRs grouped by ticket, and Start in my session (no dialog).
Then (2026-10-23) My tickets' flow gets a third switch after Build, Fully automatic (`tickets.auto_full`, off by
default): every ticket's default. A ticket follows it until its own Flow switch, or a pick in Start's dialog unlike
the switch, sets it. Then its own wins, on or off. A flip of the switch flips only the tickets that follow it, and
their open PRs. It replaces `startmode.json`'s last pick. Start's dialog opens on the switch. Why: the maintainer,
2026-10-23: "add a global fully automatic toggle here, after build connected to it", then "ok" to the mockup and to
Start opening on the switch.
Then (2026-10-28) a story of yours that nobody has worked on gets its subtasks sorted at once, not at its Start
(the spec's T2, `dev/specs/ticket-states.md`). Each open subtask with no assignee gets one AI answer, once, "for you",
"for someone else" (who) or "unsure". Code assigns a "for you" one to you and leaves its status. A "for someone else"
one shows as Left with who, and an "unsure" one asks you on My tickets. Nobody worked on it: no claim, PR or branch
names the story or a subtask, and no subtask is in progress. Your team's rules come from Your instructions, never
code. This replaces "no AI answer, no Jira assign" above. Why: on API-5127, the maintainer's, both subtasks said
"Nobody's" and "No subtask of yours"; the maintainer: "if a ticket is on me, and it hasn't been worked on, assign
relevant subtask on me", then "yes" to sorting as soon as the story is yours. The same look says what a subtask needs
first ("after API-5159", for tests after the code they test). Start takes your subtasks by that need, then blockers,
then Jira's rank. Why: on API-5127 the tests subtask started first and neither subtask could finish; the maintainer:
"Fix it, VIP".
Then (2026-11-06) a subtask's own button sits on its line (Resume, Start or Build it). Rust runs one session per
subtask, so the story has nothing to resume (`ticketsubs.js`; API-4849 had a Resume no screen drew). The ⋯ menu stays
on the story's row. The maintainer said yes at 11:38.
