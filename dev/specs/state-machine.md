# Ticket state machine

The maintainer, 2026-10-20: "I want a robust state machine", "each state has its own responsibility, like instead of
auto-push agent to handle conflicts, as well as auto-fix", "one diagram, not many", "this PR diagram is a part of the
whole ticket state diagram", "a deterministic list of sessions under the diagram", "sessions should have a relevant
prefix <job>-<ticket>-<pr>", "I want this diagram in repo by the end with a readme ... somewhere in docs".
The picture as agreed: `dev/specs/ticket-state-machine.html` (published page: Ticket State Machine). The critic's and
the rival's designs that shaped it: `dev/specs/state-machine-draft.md` (the rival's, mostly kept).

## The parts

The maintainer, 2026-10-28: "a PR can have only one state at a time, and that state/session holds the ownership of
the PR ... it is a flow, not a random set of states". DECISIONS: "A PR's state is kept and owned; facts are events;
every move with no row is refused".

1. **The states, all kept.** Each ticket's session (starting, running, stopped(why), ended(why)), kept under the
   ticket's own key, a subtask's too (the maintainer, 2026-10-27: "the subtask's own key"); each subtask's step (read,
   plan, planned, build, test, pr, finishing, moving_jira, your_call, done, left(why), over); the PR itself (Draft, In review, Fixing,
   Pushing, Behind main, ... Merged, Closed); each item of a PR: finding, comment, handed change, failing check,
   conflict. A question for you and a prompt to approve are flags on the step, not states. Nothing is worked out
   again at each check. Only what no one owns is read fresh: To Do, Waits its turn, Yours by hand, the merge's
   blockers.
2. **One owner.** A PR is in one state at a time, and that state owns it. The owner is one session or one app job
   (or you, for the states that wait for you: Draft of a draft you opened, Held, Your call). Only the owner moves it, and only to the few next states its row lists.
3. **Done picks the next.** A session ends by reporting done with its outcome ("fixes staged", "nothing to fix",
   "solved", "your call"). An app job ends the same way ("pushed", "lease lost", "rebased"). The table picks the next
   state for that outcome, and the app starts its owner. This repeats until an end state: Merged or Closed. No session
   starts another or hands it work.
   The session watch (kind `watch`) follows it: code reads each long session's beats every minute; on a sign, one
   message, then 10 awake minutes later a Sonnet session reads the watch log and asks (`prw watch note|tell|resume|close`).
   The watch asks and the app moves: the app closes, restarts or parks, never the watching session, and no ticket session
   gets authority over another. A PR In review with no pass counts its limit from its owner's last beat, in awake time
   (DECISIONS "Code watches long sessions", 2026-11-08).
   When the picture holds several things to do, a fixed priority picks one, the highest: merged or closed; a conflict
   with main; staged fixes (push); behind main (rebase); a failing check (run again, then fix); findings and comments
   (fix); a head not reviewed (review); approved and green (merge). A running step is never interrupted; the rest wait
   for its done (DECISIONS "A PR's state is kept and owned", 2026-10-29).
4. **Each check sends the whole picture.** What the check reads on GitHub and Jira (merged, closed, a new comment,
   new findings, behind main, a red check, a Jira status) is not a move. Each check sends the whole current picture,
   every fact and not only what changed, to the state that owns the PR. The table says, per state, which facts it acts
   on now (`Pr::answer` gives each state's answer to each fact in one match, and the door's app rows come from it); the
   rest it leaves, and when its owner's job ends the owner reads the picture as it is then. No list of
   past facts is kept, so one lost message cannot strand a PR (statecharts and Kubernetes controllers work this way;
   DECISIONS "Reuse what time has tested", 2026-10-29). Merged and Closed end the PR from any state.
5. **A rebase or a push is a job the owner asks for.** Pushing asks for its push; it does not leave Pushing while the
   push runs. "Behind main" read during Pushing is left: after the push, the picture is read again, and Behind main
   follows only if it still holds. Nothing takes the branch over; the fixed branch order (rebase before
   fixes) goes: the owner asks for each job.
6. **The table.** Each row: from, event or outcome, to, who may send it (the owner, you, the app). A check sends
   only Merged and Closed as moves; every other fact it reads is an event to the owner. Each plugin keeps
   its own table and file; core gives the helper. Nothing writes a state outside it.
7. **The door.** `move(key, event, by, version)`: allowed by the table, and the state is still the version the sender
   read, then written in one transaction to PR Watch's SQLite database (`pr-watch.db`) and one line logged (what, from, to, why, who, version). The same
   event twice changes nothing. Until the switch below, a move with no row is logged "would refuse" and kept.
8. **Refused means parked.** Once the flow watch has gone 3 days with no "would refuse" line, the door refuses every
   move with no row, not only your clicks. It is switched on by a release, after the flow watch reports the 3
   clean days and the maintainer says yes; never by itself. A refused move parks the key with one line on its card and in the log
   (`orders#167 is Pushing: Fixing is not a next state from there`). It never skips ahead, and it is never dropped
   without a line.

## A reopened ticket

Done is final but for one link: Done to Plan, message `reopened`, by the check or by you. The check sends it when a Done
ticket of yours has a Jira status in the To Do category ("Jira says Reopened: back to Plan"); In Progress does not count,
because Ready to Test and Pending are In Progress. A ticket with no step and a merged PR takes it too, by you. The move keeps the
branch for the fix PR: the last merged PR's branch plus `-fix`, then `-fix-2`; the "done" records of its Jira moves stay
until a PR opens on it (the check sees it, by hand or a part's too), then they are forgotten, so its merge closes the
ticket again; the start's record is forgotten when the fix session starts, so Jira moves Reopened to In Progress. While the fix
goes on (a session or a PR), "Jira says Done" ends no step before the PR; a fix that waits for Start, with no session and no
PR, goes back to Done when Jira says Done again. A fix plan takes changes and a stopped fix resumes: only an open PR holds
them. Sessions, PRs and part notes from before the reopen never count as the fix's. At Plan with a kept fix branch and no
open PR the row shows Start; no session starts by itself. Its Ticket chat has two words, each on your ask only: `prw ticket-reopen <KEY>` moves a ticket in
Jira's done category to Reopened (PR Watch makes the Jira call), `prw ticket-start <KEY>` moves a done ticket to Plan and starts
its plan session on the `-fix` branch.

## A new Jira comment

A side table, `comment`, with two states: New (owner you, reminds after `tickets.remind_hours`) and Seen (end). Three
messages: `comment` (the check: first link, and Seen to New), `answer` (the check: New to Seen, when your own comment
is newer than theirs) and `see` (you: New to Seen, by the link's press or by opening the ticket's Chat). The check
reads a ticket's comments only when its Jira `updated` moved since its print (`ticket-comment-print`); the first sight
only keeps the print. Comments of PR Watch and of you never count. The newest comment of someone else is kept
(`ticket-comment`) for the row's line, "<name> commented" or "<name> asks you", with its link, as the row's `comment`
line beside its `now` line (a session question or the PR line stays). It is on every ticket of yours, done ones too. A
ticket that leaves your read with a comment at New gets `answer` from the check. It starts no session: the ticket's Chat gets the comment as a message from Jira when it opens.

## Sessions (the whole list, fixed in code)

| # | Session | Name | Owns | Starts when | Ends when | Skill | Model row |
|---|---|---|---|---|---|---|---|
| 1 | plan | `ABC-11-api-plan` | Reading, Planning | Start, or the Plan switch | plan written | pr-implement | Planning a ticket |
| 2 | build | `ABC-11-api-build` (goes on in the conversation of 1) | Building, Testing, Finishing | Build it, or the Build switch (failed start moves back to Plan ready by `not_built`, quiet, and drops the placed record) | Done | pr-implement | Building a ticket |
| 3 | review | `ABC-11-api-201-review` | In review | PR opened, or a push | findings written | pr-review | Your first private review, Your private recheck |
| 4 | fix | `ABC-11-api-201-fix` | Fixing (your own session first, this after 10 min) | findings or a comment, Auto-fix | fixes staged | pr-fix | new: Fixing a PR |
| 5 | conflict | `ABC-11-api-201-conflict` | Conflicts with main | a trial merge conflicts and `git rerere` can't replay it, Solve conflicts | solved and staged, or Your call | new: pr-conflict | Conflict pass |
| 6 | check | `ABC-11-api-201-check` | Check failing | a required check stays red after the app reruns it once, or Try the fix again | fix staged, or you are told | new: pr-check (from pr-fix) | Failing-check pass |

Names: `<ticket>-<repo>-<pr>-<job>`; no PR yet: no PR part; no ticket: no ticket part (`api-201-fix`); a second
session for the same job adds its round (`ABC-11-api-201-fix-2`), a fix session Auto-fix starts again too. Ticket keys keep their case, the rest lower case.
Sessions running under an old name keep it until they end (the maintainer, 2026-10-27: "Yes to both").
Each job session starts from a brief the app writes (the ticket in short, `plan.md`, the PR description, its own
input) and ends by adding 3 to 5 lines to the PR's notes file, read first by the next. Its "Ends when" is its done:
the outcome it reports, from which the table picks the next state.

The app's code, no AI: Starting, Waits its turn, Staged, Pushing (one commit, push with a lease, post the replies the
fix session wrote), Behind main (rebase when clean), Merging. The state that owns the PR holds its branch. A rebase
runs only in Behind main, after the owner before it is done; it is never put ahead of staged fixes. A PR in Merge
refused whose base moved leaves to Behind main (`main_moved`) or Conflicts with main (`conflicts`), at any refusal count.
Three moves go to Your call without a session (the maintainer, 2026-11-05: "Starts and pushes (Recommended)"): Fixing to
Your call when the fix session did not start 3 times in a row (the reason: the last start's words), Pushing to
Your call when GitHub refuses the push (the reason: git's `!` and `remote:` lines, the staged row stays), and Behind
main (also Conflicts with main) to Your call at once when the PR's checkout holds unsaved changes left from an earlier
session (the reason: that line, with Keep or Set aside on the card; the rebase does not try again until the owner
sends the PR on). A push that fails on the network (offline, down, rate limit, login) is tried again at the next
check; a lost lease goes back to In review; In review with no review coming follows the picture.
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
- The merge holds while a change you asked for in the chat is open, whatever Auto-merge says. The change ends when the
  session stages it. If the session is gone two checks in a row and nothing is staged, the PR goes to Your call, not to
  Merging: the change you asked for is not in it (2026-12-17, the dev chat added it).
- A PR merges only when one list is empty: what it still misses (`Missing::of`, 2026-12-17). The state machine takes it
  to Merging on that list, the merge asks the list again on a fresh picture right before the write, and the card shows
  the list's first row. The rows, in order: main not known, another base, a wait for someone or for a PR below, draft,
  private review, fixes not pushed, open findings, open comments, a teammate yet to read your "not changed" reply (by
  name), a change you asked for, changes requested, no approval
  by a person, no approval of this commit, a conflict, behind main, a red check, a running check, no check yet, not
  compared with main, GitHub does not know yet that it merges, GitHub blocks it. "No check yet" counts only in a repo
  where another open PR has checks. It ends 30 minutes after PR Watch first read the head.
- Rework is the build session's job, not the fix session's: it has your conversation and the plan. The fix session
  stays on findings and comments. Built in step 5, with the other owners: the Reworking state and the chat's event
  "change asked" (the maintainer, 2026-10-27: "step 5, as the spec says").

## Rules on every state

- Each automatic move names its switch (Plan, Build, Auto review, Auto-fix, Auto-push, Auto-rebase, Solve conflicts,
  Check pass, Auto-merge); off, the state waits for you.
- Paused, from any state, back where it was after: outside the working hours (automatic moves only), usage limit,
  network down, a crashed session (restarted once, then Stopped), a push refused because someone pushed meanwhile
  (back to In review).
- Three moves to Your call are the app's own (the maintainer, 2026-11-05, "Starts and pushes"). Behind main to Your
  call comes at once when the checkout holds unsaved changes left from an earlier session. Fixing to Your call
  comes when a fix session did not start 3 times in a row. A start that works clears the count. Fixing to Your call also
  comes, by the app, when two fix sessions PR Watch started have ended with work still open (`fixstarts`, `STARTS = 2`);
  the card says it once, "2 fix sessions ended, 1 comment still open", with Start a fix session on that row (the
  maintainer, 2026-11-08: "Yes, queue B"). The card says why, for
  example "Unsaved changes left from an earlier session. Keep or Set aside". Pushing to Your call comes when git or
  GitHub refuses the push for a reason that is not the network. The staged row stays and the card shows git's text. A
  push that fails on the network (offline, down, rate limit, login) is tried again at the next check.
- The app's Your call for open comments or findings notes them (2026-12-01). One with no note is known by its why and
  counts as noted. Such a why says that no fix session lives at its limit. Or fix sessions did not start, or ended with
  work waiting. Or a fix job ended in your call, or the open work waits for you. The app moves it out after two checks
  with nothing open. It goes to Merging, where the app moves next, or to Waits for GitHub when Merge does not take it.
  A merge refused at the head, or unsaved files, keep it. Any other call with no note stays until your press.
- Rebase now (2026-12-09) takes a PR at Waits for GitHub whose picture is behind main: Waits for GitHub to Behind main
  (`rebase_again`, you), then it rebases. The 2-check rule stays for Auto-rebase.
- Set aside (it was called Throw away) on a PR in Your call for those unsaved changes sends it on. The dev chat added
  this on 2026-11-06 to match Keep. It first asks in the page's dialog and names the files. Then it saves them in a git
  stash of the PR's copy. After a failed fix start the copy is cleaned and the fix session starts at the PR's head, as
  Keep does on the kept changes. After a blocked rebase the PR goes back to Behind main (Your call, `rebase_again`,
  you), and the next check rebases it. In any other state Set aside only cleans the copy. The stash is dropped when the
  PR's worktree is removed after the merge.
- A rebase stopped in the PR's folder is never leftover files (2026-11-11). The PR's checkout gives it up before any
  session starts there, unless a live session works in the folder. A PR in Your call because fix starts met one goes
  back to Fixing at the next check, with no press (Your call, `fix_again`, app). Its fix job is new, so its count of
  starts begins again. Real leftover files stay in Your call for Keep or Set aside, and leave at the next check once the
  files are gone (fix blocked to Fixing, `fix_again`, app; rebase blocked to Behind main, `rebase_again`, app).
- Try the fix again (2026-11-15): on the call row of a check session, you move the PR from Your call to Check failing
  (`check_again`, you), and the ended check session is taken up again in its own conversation. A Your call made only by
  the check session's call leaves once no required check is red or running at the head, to where the picture says (app).
- Nothing waits forever: each state that waits for you (Plan ready, Stopped, Asks you, Not yours, Waits for GitHub,
  Your call, Held, Merge refused) reminds once after 4 hours (a setting), on the card and the phone.
- PR Stopped (owner You, no limit, 4 hour reminder): Stop by you moves Fixing, Conflicts with main, Check failing, or
  Reworking to Stopped and keeps its checkout, stopped rebase, and unsaved files. Only Merged or Closed leaves Stopped by
  itself. Resume by you returns to the state it left and starts that session again in the same conversation.
- Ticket Stopped (2026-12-19): Stop keeps the step it left (Reading, Planning, Building or Testing), also when the check
  stops it. Resume by you returns to that step and the same conversation goes on; with no conversation, or no note from
  before this change, it goes to Reading.
- Finishing waits for every PR of the ticket merged. A closed, unmerged PR: Over, the next subtask starts.
- A Jira move with no way (2026-11-30): Moving in Jira goes to Your call (`no_way`, check), and the row names the
  status and the moves Jira offers. It leaves to Done when Jira is at or past the target (`in_jira`, check) or you
  press Not now (`not_now`, you). It goes back to Moving in Jira when Jira offers a way (`way`, check).
- Kept as they are: every time limit and its setting, the session words `step`, `ask`, `unask` (old words accepted
  for good: running sessions keep their skill text through an update).

## Movers per state

Every state table defines `Mover` on every state (`crates/core/src/table.rs`): `Session { kind, limit, to }`, `Timer { limit, to }`, `Check { owner, fact, limit }`, `You { press, limit }`, `Itself { limit }`, or `End`. For PR states (`crates/features/pr/src/pr.rs`):

| State | Mover | Limit | Next at limit |
|---|---|---|---|
| Draft | You | Wait ("you mark it ready") | mark ready |
| In review | Session (`review`) | 10 min reread | `your_call` |
| Fixing | Session (`fix`) | 70 min reread | `your_call` |
| Checks running | Check (`Github`, `checks_settled`) | Remind | - |
| Waits for approval | Check (`Teammates`, `approved`) | Remind | - |
| Ready to merge | You | Remind | merge or Auto-merge |
| Pushing | Timer | 55 min reread (`push_refused`) | `your_call` |
| Staged | You | Remind | push or Auto-push |
| Your call | You | Remind | fix, rebase, review, check |
| Not reviewed (`held`) | You | Wait ("you moved it here") | release or review now |
| Behind main | Timer | 25 min reread | `your_call` |
| Conflicts with main | Session (`conflict`) | 200 min reread | `your_call` |
| Check failing | Session (`check`) | 60 min reread | `your_call` |
| Reworking | Session (`build`) | 60 min reread | `your_call` |
| Stopped | You | Remind | resume |
| Merging | Timer | 10 min reread | `your_call` |
| Merge refused | You | Remind | retry merge or rebase |
| Merged, Closed | End | - | - |

## One source

The diagram is drawn by a script from the tables, into `docs/how-it-works/ticket-states/` (README.md and the
picture), linked from `docs/how-it-works/README.md`. A test fails when the picture is not the one the tables draw. The
My PRs card and My tickets row show the same state name and owner ("Conflicts with main · conflict session").

## Steps, each shippable alone

1. The tables, the door in log-only mode ("would refuse"), an error on every clash of owners (card, guard, handed
   change, table), the docs page drawn from the tables. No waiting week, no counts (the maintainer, 2026-10-20: "a week
   is too long dude, this is not production code it's a pet project", "we can analyze it as we use it").
2. (Dropped: the counts' reading. What step 1 logs is read as we go.) Shipped under this number on 2026-10-20
   (fb6ef9893): the session words through the door, and every click carries the page's version.
3. The table decides the clicks (the maintainer, 2026-10-27: "step 3 = the table decides the clicks"): Start, Resume,
   Stop and Build it are each one move by you, with the page's version, written before they act; one with no row is
   refused with one line and nothing starts or stops. Build it moves Plan ready to Building. The answer is a message,
   not a move: checked for its version only. Queue item bugs/sm-step3.
4. The PR's state kept and owned (DECISIONS, 2026-10-28). It replaces "the check's repair". Eight parts, each ships
   alone, the store first, then the two failures of 2026-10-28:
   0. One store. The door keeps every table's states in one SQLite database instead of the callers' JSON files and
      states/<table>.json, one transaction per move (DECISIONS 2026-10-29). Queue item sm-step4-0.
   1. Nothing is dropped. A move the table refuses parks the key with one line on its card and in the log. A
      session's done said where it is not the owner is kept as a fact of the picture the owner reads (the latest one,
      not a list), never thrown away. Why:
      PRJ-1664's "done" from PR open was refused and dropped; it stayed in PR open a week while Jira said Closed.
      Queue item sm-step4-1.
   2. Pushing owns the branch. No rebase starts while fixes are staged or pushing; "behind main" waits for the push.
      A rebase that lands anyway (yours) parks the push with one line, never a silent wait. Why: orders#167 went
      Pushing, Behind main, Fixing, and PR Watch's own rebase dropped the review's read of the staged work, so the
      push waited for ever. Queue item sm-step4-2.
   3. The whole picture, log-only. Each check sends the PR's whole current picture to its owner; the table says which
      facts each state acts on now. Nothing is queued. The state is still worked out as today; a line is logged where
      the two differ.
      Queue item sm-step4-3.
   4. The kept state decides. The working-out goes (`prkeep.state_of()`); the card, the push and the jobs read the
      kept state; when an owner's job ends, it reads the picture as it is then. Queue item sm-step4-4.
   5. Done picks the next, for a PR. Each owner of a PR state ends with done(outcome); the table picks the next
      state and the app starts its owner. Queue item sm-step4-5.
   6. Done picks the next, for a ticket's step. Today's `sweep()`, `mergedend.py`, `finish.py` and `subtasks.py`
      become rows of the step table, taken from events and outcomes. Queue item sm-step4-6.
   7. The door refuses every move with no row, once the flow watch has gone 3 days with no "would refuse" line.
      Queue item sm-step4-7.
5. One owner per job: the conflict and check sessions, the app's push, the new names, the reminders, the chat's
   Reworking and the merge hold. Its goal (the maintainer, 2026-10-20, "yes"): no orders mid-session. Each session gets
   one job when it starts (its findings and comments, a conflict, a failing check), reports done with its outcome
   ("fixes staged", "conflicts solved"), and PR Watch moves the state, pushes, and starts the next session; no "Push
   now", no handed command sent into a running session. Why: on 2026-10-20 most stalls of PRJ-1664's five PRs were
   orders read one way, a command not lent, or an old note. Six parts, each ships alone: the names, the app's push,
   the conflict session (shipped, sm-step5-1 to 5-3), the check session (sm-step5-4), the reminders (sm-step5-5),
   Reworking (sm-step5-6, after step 4 part 4: "change asked" is an event to the PR's owner).
6. The PR items behind the door; the duplicate fields go. Three parts: one session record and a ticket's step kept
   once (parked bugs/session-owner-one-record, after step 5), then a PR's items as kept rows with their own state (sm-step6-3).
