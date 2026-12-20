# A ticket's states: code moves the ticket, the AI only judges words

The maintainer, 2026-10-15: "many rules can be automated given our workflow switches and stuff, and don't need AI
decision making, for example parent ticket status change, subtasks need AI to decide if the ticket is for me or
devops", "basically I want to not use ai where it is not necessary, and I want your opinions as well, you may see
stuff that I missed", "make sure it's automated and not some prompting, I need robustness", then "yes write
everything".

This spec is the one state machine for every ticket on My tickets: a story, a subtask or a lone ticket. Code moves a
ticket from one state to the next. Code makes every Jira write, at the check, and tries again until it works. The AI
only judges text: is this subtask mine, the plan, the code, the review, the words of a reply, the QA note.
Nothing here is queued. The maintainer reviews it first.

## 1. The states

| # | State | The row says | It comes in when | Code writes to Jira | Longest, then amber |
|---|---|---|---|---|---|
| 1 | Yours | "To Do" | Jira assigns it to you, or triage says "for you" | nothing | Plan on: 15 min once a session is free. Plan off: none, Start is yours |
| 2 | Triage (a subtask only) | "Sorting · yours or someone else's" | its story is yours and nobody has worked on it (no claim, PR, branch or subtask in progress) | a "for you" subtask is assigned to you, its status left as it is | 10 min |
| 3 | Queued | "Queued · 1st", "Waits for PRJ-1814's PR" | Plan's sessions are all busy, or a subtask before it holds the story | nothing | none while what it waits for moves; 15 min after that ends |
| 4 | Starting | "Starting its session" | Start, Resume, Plan, or the subtask before it is over | nothing | 5 min. At 20 min it is "Could not start", as today |
| 5 | Planning | "Planning · reading the ticket" | its session runs | To Do to In Progress at the next check (T1), and its story (T12) | 60 min |
| 6 | Plan ready | "Plan ready · 4 criteria" | the session says `planned` | nothing | Build by itself on: 10 min. Off: your move |
| 7 | Building | "Building · tests, 3 of 4" | Build it, or Build by itself | nothing | 2 h |
| 8 | Draft PR | "Draft PR #201 · private review" | the session opens its draft PR | nothing | 2 h after its last push, with what Ready waits for |
| 9 | In review | "PR #201 · waits for Ana" | Ready by itself, or you, marks the PR ready | Pending: the team's step after In Progress (Jira has no In Review) | 1 working day with no review |
| 10 | Merged | "Merged · finishing in Jira" | Merge, or anyone, merges its last PR | a subtask to Closed; a story or lone ticket to Ready to Test or Closed (T11); a ticket whose plan says `By hand:` to the `hand` row's status (Pending) | 30 min |
| 11 | In testing | "In Testing · Ola" | Jira shows a testing status (T4) | nothing, because the tester moves it | none: the tester's time |
| 12 | Done | "Closed" | Jira shows a status of the Done category (PRJ: Closed, Won't Do) | nothing | until Jira reopens it: then Plan |
| 13 | Left | "Story is Ana's", "For devops", "Reassigned to Ana", "Out of Sprint 42", "You took it", "Your own task · <why>" | T3, T5, T6, triage, your claim, the word `own`, or `By hand:` after `step done` | nothing, ever | none |

Four side states can happen in states 4 to 10. A fifth, New comment, can happen in every state:

| Side state | The row says | It comes in when | Longest, then amber |
|---|---|---|---|
| Asks you | "Asks you: …" | the session asks a question | your move: amber at once, no Errors record |
| Stopped | "You stopped it" | your Stop | none, because Resume is yours |
| Ended | "Its session ended" | the session ends without your Stop, on a ticket not in testing, deployed, verified or Done, not Left, and with no merged PR kept | Plan on: started again once (item 50). A second end: amber and one record at once |
| Could not start | "Could not start: …" | the start fails | Plan tries again in 1 h. A second failure: amber and one record |
| New comment | "Ana commented" or "Ana asks you" | someone else comments on a ticket of yours, done ones too | your move: amber at once, one reminder after Remind after, no Errors record |

The clock, for every state:

- It counts inside the working hours only. Each state keeps its "since" in the start's record.
- The limits in the state tables (`bin/tickets/states.py` and its siblings) come from the move log: three times each
  state's usual time, 12 h where a person waits (2026-10-28). The numbers above were first guesses.
- Past its limit, the row turns amber and says how long it waited and why, if known ("a build is running", "the
  usage gate"). One Errors record names the ticket only when PR Watch is the one stuck: a wait on you (Asks you,
  Plan ready) or on a teammate (In review) turns the row amber and makes no record. Errors holds what PR Watch got
  wrong. The record clears when the state moves on.
- A story's row shows the state of the subtask in work. Its own Jira status follows T12.

## 2. The moves, with the rules settled today

**T1. Yours to Starting to Planning: In Progress when its session starts** (inbox 03). Start or Plan starts the
session. Once its record says "started", the next check moves the ticket from To Do to In Progress. Only from To Do:
the transition named In Progress, else the first into "in progress". Build it moves nothing. A switch, "In Progress
when it starts", is on by default.

**T2. A story of yours that nobody has worked on: its open subtasks go through triage** (inbox 04; at once, not at
its Start, the maintainer 2026-10-28). Each open subtask with no assignee
gets one AI answer, once: "for you", "for someone else" with who (devops, another team), or "unsure". The start's
record keeps it. Then code acts:

- "for you": code assigns it to you and leaves its status. It shows on My tickets.
- "for someone else": no assign. It shows as Left, "For devops".
- "unsure": it asks you on My tickets.
- A subtask assigned to someone else already is theirs: no AI turn, no write.
- Your team's own rules for this (such as an [INFRA] subtask) come from Your instructions, never PR Watch's code:
  the triage turn reads them (the maintainer, 2026-10-15: "these are too specific jira rules that should be covered
  in my custom ticket-workflow").

Start then takes your subtasks one at a time, blockers first, then Jira's rank. Only the one whose session runs moves
to In Progress (T1). A subtask someone unassigns or takes later is left alone.

**T3. Someone else's story goes to Left** (inbox 04). PR Watch writes nothing to it or its subtasks, even one
assigned to you. That means no assign, no move and no start by itself. Your subtasks show under it, "Story is Ana's".
A subtask whose session already runs goes on to its end.

**T4. Testing keeps it yours** (inbox 04). A ticket of yours in a testing status counts as yours, whoever Jira names.
A testing status has "test" or "QA" in its name, or Settings › Tickets names it. The search becomes `assignee =
currentUser() OR (assignee was currentUser() AND status in (<the testing statuses>))`.

**T5. Reassigned mid-work goes to Left.** When the story moves to someone else, the running subtask finishes, to its
draft PR and what follows. Nothing new is assigned, started or moved. When the ticket in work moves to someone else,
its session finishes too, as for a reassigned story (the maintainer, 2026-10-15: "finish, cause it's almost
never possible to happen").

**T6. Out of the sprint goes to Left.** A ticket out of the active sprint it was in at its start stops before the
push, as today.

**T7. Planning to Plan ready to Building.** The session says `planned`. A plan with no step for an agent goes on to
Local work at once, with no claim and no state of its own: Local work already has an owner and a limit (60 min). The
check moves one that stayed at Planning after its session ended, or at Plan ready. From Local work it goes to Moving in
Jira, as it does after a merge, and `worked` said past the limit moves it there from Over too. With a step for an agent,
Build it, or Build by itself, writes Building first and then starts the build session. If the build session cannot start
(and no live build session is on the ticket), the app moves the ticket back to Plan ready (`not_built`, quiet) and
removes the unstarted build record so the plan session stays last. Build by itself takes every ready plan, with no
points cap (item 28), and waits 10 minutes after a failed start before trying again. While it is on, the row has no
Build it (inbox 05).

**T8. Building to Draft PR.** The session runs `step <KEY> pr`, and code checks the ticket is still yours. Code then
gives the push a pass, and the guard lets only that push through (point 1 below).

**T9. Draft PR to In review.** Ready marks the PR ready once five things hold. Its base is main, its checks passed,
the private review left nothing open, every criterion is done, and no test waits under "Not run by CI". It asks a
reviewer when GitHub asked nobody (item 47).

**T10. In review to Merged.** Merge merges once a person approved the current commit and the checks passed (item 32).
A reply that changes nothing posts itself after the push (item 48).

**T11. Merged to In testing or Done** (item 55, changed). The session writes words only: the PR description made
true, "anything for QA: yes or no", the QA steps and the status comment. PR Watch posts them and moves the ticket. A
subtask goes to Closed once all its PRs merged, except your last finished subtask of your story while a teammate's
subtask is open and For QA says something can be tested, which goes to Ready to Test and closes once the story moves
unless QA has taken it. A story or a lone ticket goes to Ready to Test on "yes", to Closed on "no".

**T12. A story's status follows its subtasks** (new). Its first subtask in progress moves the story from To Do to In
Progress. When all its subtasks are done, yours and others', the story goes to Ready to Test if any QA answer said
yes, else to Closed. A subtask of someone else still open makes the story wait. Someone else's story never moves (T3).
The move at the last merge waits: no merged ticket of the story still finishing, and main's run of the last merge
commit green. Red or running: nothing moves or is asked, and the row says why. No runs on main: no wait.
A story with no QA note (no status comment, no For QA under it, or only "No: not yet") never moves, Fully automatic too:
its row asks "Write the note" (a link to Jira) or "It needs none" (the move at once). A note written later ends the question.
Only the session of the story's last merge writes its one QA note. It covers every merged subtask. It gives the note with `step <KEY> done --words <file>`, refused without it while For QA is empty. `prw jira qa` and `--words` refuse a note earlier, and an earlier merge's message says the note is not that session's.

**T13. Every Jira write works the same way** (new). Code reads first and writes only if Jira is not there yet. The
start's record keeps the write as "wanted" until Jira confirms it, and code tries again at every check. From the
second failure, Errors holds one record, which clears when the write works. After a crash or a restart, code goes on
from the record and never writes twice.

## 3. AI only where it must

| # | Decision | Who | Why |
|---|---|---|---|
| 1 | Which tickets are yours | CODE | Jira's assignee, or "was yours" in a testing status |
| 2 | A story is someone else's, a ticket left you | CODE | the assignee, status and sprint fields |
| 3 | Someone is already on it | CODE | claims, PRs and branches that name the key |
| 4 | Which ticket or subtask starts next | CODE | sprint end, blockers, Jira's rank |
| 5 | An open subtask is yours, devops's or another team's | AI | it judges the subtask's words, once per subtask (T2) |
| 6 | Assign your subtasks | CODE | one Jira write each, kept |
| 7 | The repo | CODE | its PRs, the title's tag, the component, a file the title names |
| 8 | The plan, its tests, and the open PR it needs | AI | it reads the ticket against the code |
| 9 | The base branch, and the move to main when that PR merges | CODE | it follows from the plan's line |
| 10 | Build by itself | CODE | the switch and a ready plan |
| 11 | The code and its tests | AI | writing code |
| 12 | Tests the CI does not run | AI | it reads the CI workflow; code holds Ready while the list has any |
| 13 | When to push, one commit, always a draft | CODE | PR Watch's pass and the guard (point 1) |
| 14 | Ready | CODE | base, checks, review, criteria |
| 15 | Ask a reviewer, ask again after a push | CODE | recent reviewers, in turn |
| 16 | The private review's findings | AI | judging code |
| 17 | A fix for a finding, a failing check or a conflict | AI | writing code; code finds the problem |
| 18 | The words of a reply, a question, a Jira comment | AI | writing for people |
| 19 | A question blocks, or the rules settle it | AI | judging the ticket, the code and the decision records |
| 20 | Post the replies after the push | CODE | the push and the session's reply |
| 21 | Rebase and retarget | CODE | git and GitHub |
| 22 | Merge | CODE | a person's approval of the current commit, and the checks |
| 23 | Every Jira move and assign | CODE | T1, T2, T11, T12, T13 |
| 24 | Anything for QA, and its steps | AI | judging what a tester can see |
| 25 | Post the status comment and the QA note | CODE | the post and the facts: every check, by code. The session's words come with the command that changes them (`step done`, `settled fixed`, `jira transition`, each with `--words`), put into that comment by code. Words still owed when a story ends are a wait: its session, resumed once, then you. Past the time Finishing has, one error |
| 26 | Your answer on the card: what it asks for | AI | reading your words; any post or move it asks for goes through code |
| 27 | Start an ended session again, once | CODE | the start's record |
| 28 | Amber and the Errors record | CODE | each state's "since" and its limit |
| 29 | Pause the builds on usage (dev side) | CODE | one number against one line (point 5) |

That is 10 AI and 19 CODE. Every AI decision is one answer kept in a file, never a Jira or GitHub write.

## 4. What you may have missed

**1. The push rules are words in a skill, not checks.** The guard checks where a session pushes, never when. "Push
only on PR Watch's word", "push only after `step pr`", "one commit" and "always a draft" are prompt lines in pr-fix
and pr-implement. Take a session that skips `step pr`: it pushes a ticket reassigned an hour ago, and the guard lets
it. A `gh pr create` without `--draft` asks the whole team for a review. Fix: PR Watch writes a push pass (branch,
head) when its word goes. The guard refuses a push with no pass, more than one commit over its base, a PR that is no
draft, and `gh pr ready`.

**2. A failed Jira move is lost today.** `start.py` keeps the move's words as `moved` even when it fails ("Not moved:
Jira did not answer"). `sweep()` tries again only when `moved` is empty. So one Jira timeout at Build it leaves the
ticket in To Do for good, with no Errors record. Fix: T13.

**3. No rule moves a story, and item 55 gives Jira writes to the session.** No code moves a story's status. Item 55
lets the session move tickets through the jira-ticket scripts under a wider guard, and ask you when a status is
missing. On PRJ-1664 the first subtask goes In Progress, but the story stays Reopened, so the team's board says
nobody works on it. Fix: T11 and T12, all in code. The guard keeps "no Jira write".

**4. The team's statuses are names in code.** `move.py` looks for "In Progress" by name, item 55 for "Ready to Test"
and "Closed", inbox 04 for "test" or "QA". A team whose end is "Done", or that needs "In Review" first, gets a
question per ticket. Fix: Settings › Tickets holds four slots, Started, In review, Testing and Done. Code fills them
from the project's statuses by Jira's category, and you confirm once. Which move a moment calls for is your team's
rule, from Your instructions (ticket-workflow: "A ticket with an open PR is Pending; a subtask whose PRs all merged
is Closed"): the session names the move, and PR Watch's code makes it, as the guard keeps Jira writes in code. Code walks Jira's transitions to a slot, one
step at a time.

**5. An hourly Claude turn checks one number.** Today's usage watch is a session cron: each hour a Claude turn reads
the week's use and pauses the runners past 87 %. That is 24 turns a day for one if, and it stops when that session
ends. The gate's "keep" line does the same in code (tools, b9d5129), but `dev/state/gate.json` has no "keep" yet.
Fix: turn on the board's keep row at today's 12 %, and end the cron.

## 5. Order

Queued items that become parts of this spec:

- T1: inbox 03. It is queue item 26 again, with the newer words; 26 goes when 03 lands.
- T2 to T5: inbox 04. It replaces queue item 33 ("no Jira assign"), which goes.
- Plan ready and the clock: inbox 05, then item 28 (no points cap).
- Yours, seen in time: item 25 (Jira at every check), because the clock needs fresh reads.
- Building and Draft PR: items 27 (the base), 29 (Fix and Push on), 30 (no held messages), 31 (test first).
- In review and Merged: items 47, 48 and 32.
- Merged to In testing or Done: item 55, changed by T11. The session writes the words, and code posts and moves.
- Asks you: items 49 and 58. Ended: item 50. The switches: item 54 lists every one.
- Not states, left as they are: item 24 (the key link). Item 22 (move-out) comes first, by the move-out rule.

New items, none queued until you say yes:

1. "A Jira move that fails is tried again at the next check, and Errors shows it until it works." *(S · bug)* Point
   2 and T13.
2. "PR Watch's guard holds the push: a pass from PR Watch, one commit." *(M · behaviour)*
   Point 1. It goes before items 29, 30 and 50, because they let more run by itself.
3. "Every ticket row shows its state and its time; past the state's limit it turns amber and Errors records it."
   *(M · behaviour)* It widens inbox 05 to every state of section 1.
4. "Settings › Tickets names the team's statuses: Started, In review, Testing, Done." *(S · behaviour)* Point 4. It
   grows inbox 04's "Testing statuses" field into four slots.
5. "A story's Jira status follows its subtasks." *(S · behaviour)* T12, after item 4.
6. Item 55 changes to T11: the session's guard keeps no Jira write.
7. Dev side, no item: the keep row on and the hourly cron ended (point 5).

Suggested order: new item 1 goes in the bugs. Then come the pinned inbox 03, 04 and 05, then new items 2, 4, 5 and
3, then item 55 as changed. groom.py places them by size.

## Open questions for the maintainer

Settled 2026-10-15: the statuses come from Jira itself (section 4), never a question; a reassigned subtask's session
finishes (T5); the limits come from measured times (section 1's clock), and a wait on you or a teammate makes no
Errors record; no draft PRs (the maintainer: "merging is author's responsibility and I am the author, so draft is
redundant"): the PR opens ready, Draft PR and In review become one state, and Ready by itself goes; your team's Jira rules (which status when, which subtask is yours) live in Your instructions, not in PR Watch (T2,
section 4).

1. Item 55: the session writes the words, and PR Watch posts them and moves the ticket. Yes?
