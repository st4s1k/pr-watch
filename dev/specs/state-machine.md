# Ticket state machine

The maintainer, 2026-10-20: "I want a robust state machine", "each state has its own responsibility, like instead of
auto-push agent to handle conflicts, as well as auto-fix", "one diagram, not many", "this PR diagram is a part of the
whole ticket state diagram", "a deterministic list of sessions under the diagram", "sessions should have a relevant
prefix <job>-<ticket>-<pr>", "I want this diagram in repo by the end with a readme ... somewhere in docs".
The picture as agreed: `dev/specs/ticket-state-machine.html` (published page: Ticket State Machine). The critic's and
the rival's designs that shaped it: `dev/specs/state-machine-draft.md` (the rival's, mostly kept).

## The parts

1. **The states.** Kept: each ticket's session (starting, running, stopped(why), ended(why)), kept under the
   ticket's own key, a subtask's too (the maintainer, 2026-10-27: "the subtask's own key"), each subtask's step
   (read, plan, planned, build, test, pr, finishing, done, left(why), over), and each item of a PR: finding, comment,
   handed change, failing check, conflict, rebase. A question for you and a prompt to approve are flags on the step,
   not states. Worked out at each check, never kept: the PR itself (draft, review, findings, comments, checks, behind
   main, approval, as `bin/myprs/ready.py` does), To Do, Waits its turn, Yours by hand, the merge's blockers.
2. **The table.** Each row: from, event, to, who may send it (app, a session, you, a fact). Each plugin keeps its own
   table and file; core gives the helper. Nothing writes a state outside it.
3. **The door.** `move(key, event, by, version)`: allowed by the table, and the state is still the version the sender
   read, then written whole under the file's lock and one line logged (what, from, to, why, who, version). Else
   refused and logged with both versions. The same event twice changes nothing. During the shadow week: logged only.
4. **The owners.** Each state names one owner with one job (the list below). The app's code orchestrates; no session
   orchestrates others, and sessions hand nothing to each other: each reports "done" to the app.
5. **The check's repair.** Each check compares the kept states with GitHub, Jira and the session list and sends the
   moves the facts imply through the door. "Session gone" only after two checks in a row. Time limits are moves read
   from stamps. Jira moves are read from their own records first, never undone. Today's `sweep()`, `mergedend.py`,
   `finish.py` and `subtasks.py` become these rules.

## Sessions (the whole list, fixed in code)

| # | Session | Name | Owns | Starts when | Ends when | Skill | Model row |
|---|---|---|---|---|---|---|---|
| 1 | plan | `plan-ABC-11-api` | Reading, Planning | Start, or the Plan switch | plan written | pr-implement | Planning a ticket |
| 2 | build | `build-ABC-11-api` (same conversation as 1) | Building, Testing, Finishing | Build it, or the Build switch | Done | pr-implement | Building a ticket |
| 3 | review | `review-ABC-11-api-201` | In review | PR opened, or a push | findings written | pr-review | Your first private review, Your private recheck |
| 4 | fix | `fix-ABC-11-api-201` | Fixing (your own session first, this after 10 min) | findings or a comment, Auto-fix | fixes staged | pr-fix | new: Fixing a PR |
| 5 | conflict | `conflict-ABC-11-api-201` | Conflicts with main | a trial merge conflicts and `git rerere` can't replay it, Solve conflicts | solved and staged, or Your call | new: pr-conflict | Conflict pass |
| 6 | check | `check-ABC-11-api-201` | Check failing | a required check stays red after the app reruns it once | fix staged, or you are told | new: pr-check (from pr-fix) | Failing-check pass |

Names: `<job>-<ticket>-<repo>-<pr>`; no PR yet: no PR part; no ticket: no ticket part (`fix-api-201`); a second
session for the same job adds its round (`fix-ABC-11-api-201-2`), a fix session Auto-fix starts again too. Ticket keys keep their case, the rest lower case.
Sessions running under an old name keep it until they end (the maintainer, 2026-10-27: "Yes to both").
Each job session starts from a brief the app writes (the ticket in short, `plan.md`, the PR description, its own
input) and ends by adding 3 to 5 lines to the PR's notes file, read first by the next.

The app's code, no AI: Starting, Waits its turn, Staged, Pushing (one commit, push with a lease, post the replies the
fix session wrote), Behind main (rebase when clean), Merging. One job holds the branch at a time, in this order:
conflict, rebase, fixes, check, push.
No session pushes: it stages and reports "fixes staged"; PR Watch pushes with a lease (the maintainer, 2026-10-27:
"Yes, PR Watch pushes"). A conflict gets its own conflict session that rebases and reports: Solve hands nothing into a
running session, and your own PRs get no separate suggestion pass ("A conflict session replaces both"). "No orders
mid-session" is for PR Watch's sessions: your own session is told the findings first, as today; after 10 min the fix
session takes the job ("Yes, the rule is for PR Watch's sessions").

## Chat with the ticket session

The maintainer, 2026-10-20: "I wanna be able to open a chat with the ticket session if something changed", then
"yes, add it to the diagram and spec". The chat is the accepted chat part (WORK.md queue: New ticket chat, Part 0).

- From any state you can write to the ticket's session (1 and 2, one conversation). Running: the message goes in.
  Ended (Stopped, Done): the chat resumes the same conversation (`claude --resume`). Paused: it waits in the chat and
  goes in when the pause ends.
- The session's chat tool decides the move: an answer only, no move; "the plan changes", back to Planning, then Plan
  ready (Build it again, or the Build switch); "the open PR needs a change", Reworking: the build session takes its
  turn on the branch, stages, the app pushes, the review reads it; "a new ticket is needed" (after the merge, or out
  of scope), the "a ticket is needed" card (Open a ticket… / Chat about it / Not needed).
- The merge holds while a change you asked for in the chat is open, whatever Auto-merge says.
- Rework is the build session's job, not the fix session's: it has your conversation and the plan. The fix session
  stays on findings and comments. Built in step 5, with the other owners: the Reworking state and the chat's event
  "change asked" (the maintainer, 2026-10-27: "step 5, as the spec says").

## Rules on every state

- Each automatic move names its switch (Plan, Build, Auto review, Auto-fix, Auto-push, Auto-rebase, Solve conflicts,
  Check pass, Auto-merge); off, the state waits for you.
- Paused, from any state, back where it was after: outside the working hours (automatic moves only), usage limit,
  network down, a crashed session (restarted once, then Stopped), a push refused because someone pushed meanwhile
  (back to In review).
- Nothing waits forever: each state that waits for you (Plan ready, Stopped, Asks you, Not yours, Waits for GitHub,
  Your call, Held, Merge refused) reminds once after 4 hours (a setting), on the card and the phone.
- Finishing waits for every PR of the ticket merged. A closed, unmerged PR: Over, the next subtask starts.
- Kept as they are: every time limit and its setting, the session words `step`, `ask`, `unask` (old words accepted
  for good: running sessions keep their skill text through an update).

## One source

The diagram is drawn by a script from the tables, into `docs/how-it-works/ticket-states/` (README.md and the
picture), linked from `docs/how-it-works/README.md`. A test fails when the picture is not the one the tables draw. The
My PRs card and My tickets row show the same state name and owner ("Conflicts with main · conflict session").

## Steps, each shippable alone

1. The tables, the door in log-only mode ("would refuse"), an error on every clash of owners (card, guard, handed
   change, table), the docs page drawn from the tables. No waiting week, no counts (the maintainer, 2026-10-20: "a week
   is too long dude, this is not production code it's a pet project", "we can analyze it as we use it").
2. (Dropped: the counts' reading. What step 1 logs is read as we go.) Shipped under this number on 2026-10-20
   (8087b22c9): the session words through the door, and every click carries the page's version.
3. The table decides the clicks (the maintainer, 2026-10-27: "step 3 = the table decides the clicks"): Start, Resume,
   Stop and Build it are each one move by you, with the page's version, written before they act; one with no row is
   refused with one line and nothing starts or stops. Build it moves Plan ready to Building. The answer is a message,
   not a move: checked for its version only. Queue item bugs/sm-step3.
4. The repair rules replace sweep, mergedend, finish and subtasks, one per release.
5. One owner per job: the conflict and check sessions, the app's push, the new names, the reminders, the chat's Reworking and the merge hold.
   Its goal (the maintainer, 2026-10-20, "yes"): no orders mid-session. Each session gets one job when it starts
   (its findings and comments, a conflict, a failing check), reports facts back through the table ("fixes staged",
   "conflicts solved"), and PR Watch moves the state, pushes, and starts the next session; no "Push now", no handed
   command sent into a running session. Why: on 2026-10-20 most stalls of API-4664's five PRs were orders read one
   way, a command not lent, or an old note. Six parts, each ships alone: the names, the app's push, the conflict
   session, the check session, the reminders, Reworking (queue items sm-step5-1 to sm-step5-6).
6. The PR items behind the door; the duplicate fields go. Three parts: one session record and a ticket's step kept
   once (parked bugs/session-owner-one-record, after step 5), then a PR's items behind the door (sm-step6-3).
