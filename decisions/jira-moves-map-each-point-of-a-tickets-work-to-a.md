---
name: jira-moves-map-each-point-of-a-tickets-work-to-a
date: 2026-10-19
section: how-we-build
state: in force
---

# Jira moves map each point of a ticket's work to a status, by itself or asked first (2026-10-19).

Settings ›
Tickets › Jira moves (`tickets.jira_moves`, `bin/tickets/jiramoves.py`) has four rows. The first is Work starts (the
subtask, and its story while it is in To Do). The others are Its PR opens, Its PR merges and A story's last subtask
merges. Each is a Jira status of the project (read from `/rest/api/3/project/<key>/statuses`, kept a day; "—" is no
move). Each also has a How, which is By itself or Ask me. The defaults are only for a new install (In Progress,
Pending, Closed by itself; Ready to Test asked). A team with no Pending picks its own. PR Watch's code makes every
move, along the shortest path of Jira transitions. The path passes no done, Won't Do, Blocked, Closed or Reopened
status but its target. Each step is read fresh from Jira (`bin/tickets/move.py`, `bin/tickets/jirapath.py`). A session
never makes a move, because the guard keeps Jira writes out of them. Ask me puts a question on the ticket's row in My
tickets, with Move and Not now. A status no such path reaches moves nothing, and the row's owner line says "You: Jira
has no way from Pending to Ready to Test." Its hover shows what Jira offers. Then, 2026-10-23, in My tickets one click
opens one card. That is final for that point. Nothing leaves Jira's done category, and a start moves only from To Do.
A failed call is one line in Errors and is tried again at the next check, never kept as done. A ticket with no parent
takes the story row when its PR merges. The old switch In Progress when it starts is gone; a config with it off and no
rows reads as no move at the start.
Why: on 2026-10-15, the maintainer asked to map app states to Jira statuses in settings. They noted ticket-workflow waits apply only to manual work while the app wins in auto mode, and approved queuing the mockup. On 2026-10-22, they approved queuing the path fix. API-8071 sat in Pending, which offers no move to Ready to Test, only to Deployed on DEV.
Then (2026-10-27): a ticket whose status comment says QA cannot test it ("Can QA test it: No") is moved to Closed when
its PR merges. It never goes to Ready to Test, whatever the merge row says. On API-8127 (test code only), the maintainer noted a ticket QA cannot test should go to Closed instead of Ready for Test.
Then (2026-10-30): the status comment's State column is filled by prw from GitHub, never typed by a session. Each
row's PR is read again at every post or `--update` of that comment, as "Open", "Merged (`<merge sha>`)" or "Closed"
(closed unmerged). This covers every row and not only the subtask that edits it. It is "Unknown" when GitHub does not
answer. Seeing API-8124's comment list merged PRs as Open a day later, the maintainer confirmed that status was wrong and approved prw filling it. Built in `prw jira comment`
(crates/features/jira/src/states.rs).
Then (2026-10-09 23:40): the one Jira move that exists first (To Do to In Progress when Build it starts, v1.145.0) is
confirmed. The maintainer approved updating Jira status and integrating once shipped, and
ticket-workflow joined Your instructions when part 4 shipped (v1.150.0, v1.151.0). A skill taken as rules only adds
checks, without replacing pr-implement, because Start in my session is the
full-workflow path.
Then (2026-11-09 11:08) a move never goes back. Before it asks, and at each check of an open question, the ticket's
status is compared with the target by the board's column order. At or past the target, or in Jira's done category,
there is no question and no line, and an open question is withdrawn. A status on no column asks as before. Why:
API-8073 sat at Verified on Dev and the app asked to move it to Ready to Test. The maintainer pointed out it was already tested so no move should occur. They asked the app to follow Jira's status lifecycle, approved queuing it, and hid status text there.
Then (2026-11-09 13:59) Fully automatic carries the Jira moves. With it on, the move after a merge is made with no
ask, whatever each move's own How says. Before any move, the ticket's QA note is read again. So a ticket QA cannot
test goes to Closed and not to Ready to Test. An asked move whose QA note changes asks again with the new target. Why:
API-8135 only changes tests, and with Fully automatic on, My tickets asked "Move it to Ready to Test?" 1 to 2 minutes
after its merge, before any QA note. The maintainer asked why full auto prompted, then picked moving in full auto, re-reading the QA note, and closing API-8135 (topic auto-move-ask).
Then (2026-11-11 16:49): a fifth row, "A part by hand is left", Pending by itself for a new install. The plan session
writes `By hand: <what>` when a part of the ticket cannot be done in code. A merged ticket with that line goes to
Pending, not Closed, and becomes your own task. `prw yield` on a ticket with no code moves it there too. Pending is the
Jira status, no new step in the app. "Close it" from the ticket's chat comes with the card chat's steps; until then
you close it in Jira. Why: API-8120 has a walk in staging no session can run, and its session asked and waited over an
hour. The maintainer asked to move non-code tickets to Pending after merge for resolution in chat, and approved [pending-after-merge-1] and [pending-after-merge-2].
Then (2026-11-12 14:38) the story's move waits. A story, or a ticket with no parent, moves only once two things hold.
No merged ticket of it stands at Finishing, and the run on main of its last merge commit is green. While the run goes,
nothing moves and nothing is asked. A red run leaves the story where it is, and its row names the run. Then the QA
note is read. A query in For QA that the session could not run in dev is posted with the mark "Not run in dev". The
session names it in its last message. The mark holds nothing, and the guard stays as it is. Why: API-8116 moved to
Ready to Test at the first check after its last merge. Main's run for the merge commit was still in its test job. Its
session could not run the query for two new columns, since the guard refuses `python3`, and wrote no step for them.
The maintainer approved waiting for main ([story-after-merge-2]) and posting with the mark ([story-after-merge-4])
(topic story-after-merge). Built by the items `story-move-waits-main` and `qa-query-not-run-in-dev`.
Then (2026-11-16 14:53) the Jira move is a step of the ticket, and Jira and the card follow that step. The step table
gets a Jira column, the Settings row each step wants. A new app-owned step, "Moving in Jira", sits between Finishing
and Done. It holds while the move waits for a sibling, for main's run, for your answer or after a failed call, and the
card says which. Each check reads Jira and moves it only when it is behind the column's status (or asks, for Ask me),
never back past a hand move. It goes to Done once Jira is at or past the target, the row says no move, or you press
Not now. The card's words, PR count and buttons come from the step alone (`next_from`), never from live sessions.
The per-point records and their sweeps go. The rules kept: Ask me, Fully automatic, the story, subtask, lone and hand
rows by `story_in`, Closed when QA cannot test, the waits for siblings and main's run, "Jira has no way", no move out
of done or back. Why: API-8141 stood at Done for 22 minutes while its Jira move waited in a note the card and the chat
did not read. The card said "No PR yet" and offered a Stop that Done refuses. This entry had seven Thens, one per
ticket. The design is the reconcile loop of Kubernetes controllers. The maintainer wondered whether a simple, robust algorithm could replace hardcoding each case, and approved both parts of
[jira-state-1] (topic jira-state). Built by the item `jira-move-step`.

Then (2026-12-02): a part by hand goes to a Local work step first. A session in the ticket's folder does each
`By hand:` part it can do on this Mac, with no PR. Examples are a check, a sign-in, a SQL query, an API call, a data
fix, a config change or a run of a tool. It writes what it did and what it saw in one Jira comment and in a
`## Local work <KEY> <date>` section of the ticket folder's WORK.md. Then it closes the subtask. That section is never
rewritten later. Only a part it cannot do becomes your task. That is
another person's step, a sign-in it lacks, or a deploy. Why: on 2026-12-02, the maintainer asked if a session could handle locally doable work. They asked to record results in Jira and local WORK.md, keeping the scope broader than checks.

Then (2026-12-04): a subtask with a part by hand is offered Close on merge, and its by-hand checks go to the story's
For QA. The team's rule is that a subtask closes when its PR merges and only the story is tested. PR Watch asks "Close
<key>? Its by-hand checks go to its story's For QA." with Close and Not now. Close moves the subtask as its merge row
says and adds its `By hand:` text to the story's one status comment, under For QA, marked with the subtask's key. With
Fully automatic, it closes and carries the checks with no ask. Not now keeps the "Yours: …" line. A story, or a ticket
with no parent, goes to Pending as before. It applies only to a plan with a `By hand:` part: a subtask owed only by an own-task claim goes to Pending as before. Settings › Tickets › Jira moves has a row "A part by hand is left · a subtask": "Close it, checks to its story" by default, or "Move it as this row" for a team that keeps a subtask open. Why: API-8150,
API-8151 and API-8155 stayed Pending for days after their PRs merged, so the maintainer closed each by hand. On 2026-12-04, they noted this required too much manual intervention.

Then (2026-12-02): the "Its PR opens" move fires when a ticket's PR is ready on GitHub, not when its draft opens. PR Watch opens a
ticket's PR as a draft and marks it ready once the private review has nothing left. The ticket's step is "pr" from the
draft on, but the Jira move and the status comment wait for the ready PR. Why: on 2026-12-02 in topic check-before-pr, the maintainer noted the team sees no PR and Jira shows no review before the private review is done.

Then (2026-12-17, topic jira-kept-current-by-itself): one exception to the rule that only the story is tested (Then 2026-12-04). All your
subtasks of a story are finished, a teammate's subtask is still open, and For QA says that something can be tested: then
your last finished subtask goes to Ready to Test, not to Closed. When the story itself goes to Ready to Test, that subtask
closes, unless QA has taken it by then. Why: QA's board showed nothing although the work could be tested, and twice in three
days a subtask was moved by hand. The maintainer agreed on 2026-12-17 ([jira-true-3]), and the dev chat added how the
exception ends. The downside: one more rule, and QA tests a subtask while the steps stand on the story.

Then (2026-12-20): part 5 of the item "PR Watch keeps the status comment in Jira true by itself" is on main. A ticket whose
plan has no step for an agent goes from Planning to Local work, then to Moving in Jira, by the same rows as a merged ticket.
A Local work session that ended with no failed part counts as the merge there, also for its story's last subtask. Before,
such a ticket stayed at Planning or became your own task at once, and with no PR to count nothing moved it in Jira.

Then (2026-12-22): a later green run of main also ends the wait for the merge commit's run (Then 2026-11-12 14:38). It
counts when main's kept CI note is green on a later commit and was read at least 60 seconds after the merge, the rule
the dev verdict already had. Both ask `MainRun`. Why: a red run of one commit stays red, so a story waited for hours
though later runs had passed with its change in them. Built by the item `later-green-main-run-moves-the-story`.
