# A ticket's states

Every state a ticket can be in, who owns it, and what PR Watch does with it. Back to [How it works](../README.md) and the [README](../../../README.md).

The picture and this page are drawn by `docs/development/draw-ticket-states.py` from the tables in `bin/tickets/states.py` and the places in `bin/tickets/statelayout.py`. A test fails when they are out of date. The states for chat and rework are drawn from a list for now: they are not kept yet. A card's **Stages** button, on its row, lights one PR's way through this picture.

## The picture

![A ticket's states: its session, each ticket's steps, and a PR's states, coloured by owner](states.svg)

## Rules on every state

Some of these are built today. The 4-hour reminder, chat and rework, and one job at a time on the branch come in a later step.

- Each automatic move names its switch, such as Plan, Build, Auto-fix or Auto-merge. With the switch off, the state waits for you.
- Paused, from any state, back where it was after: outside the working hours (automatic moves only), a usage limit, or the network down. A session that crashed is restarted once, then stopped. A push refused because someone pushed meanwhile goes back to In review.
- A state that waits for you reminds you once after 4 hours, on the card and on your phone.
- Chat: from any state you can write to the ticket's session. An ended session resumes in the same conversation. Its answer decides the move. Only an answer: no move. The plan changes: back to Planning. The open PR needs a change: Reworking. A new ticket is needed: a card for it.
- One job holds the branch at a time, in this order: conflict, rebase, fixes, check, push.

## Who owns each state

| Part | State | Owner | Limit |
|---|---|---|---|
| Ticket's session | Starting | app | 10 min |
| Ticket's session | Running | the story's session | 12 h |
| Ticket's session | Stopped | you · Resume | 12 h |
| Ticket's session | Ended | you · Resume | none |
| Ticket's step | Reading | plan session | 1 h |
| Ticket's step | Planning | plan session | 1 h |
| Ticket's step | Plan ready | you | 12 h |
| Ticket's step | Building | build session | 75 min |
| Ticket's step | Testing | build session | 1 h |
| Ticket's step | PR open | its PR's sessions | 12 h |
| Ticket's step | Finishing | build session · delivery | 2 h |
| Ticket's step | Done | session ends after 30 min | none |
| Ticket's step | Waits for a subtask | the subtask it waits for | 12 h |
| Ticket's step | Not yours | you | none |
| Ticket's step | Over | app · next subtask | none |
| PR | In review | review session · reads it | 10 min |
| PR | Fixing | your session first | 70 min |
| PR | Waits for GitHub | CI, teammates · approve | 12 h |
| PR | Pushing | app · one commit | 55 min |
| PR | Staged | app · waits | 12 h |
| PR | Your call | you · 3 rounds, no deal | 12 h |
| PR | Behind main | app | 25 min |
| PR | Conflicts with main | conflict session | 200 min |
| PR | Check failing | check session | 1 h |
| PR | Draft | you | 12 h |
| PR | Held | you | 12 h |
| PR | Reworking | build session | 1 h |
| PR | Chat | you and build session | 12 h |
| PR | Closed | nobody | none |
| PR | Merge refused | you | 12 h |
| PR | Merging | app · Auto-merge | 10 min |
| PR | Merged | ticket goes to Finishing | none |

## Sessions

This is the plan. Today a ticket's session is named `plan-ABC-11-api` (`build-` for a start after Build it) and a PR's fix session `fix-ABC-11-api-201`. The conflict and failing-check passes start their own Claude sessions. Nothing else starts one. The app's own code does the rest.

| # | Session | Name | Owns | Starts when | Ends when |
|---|---|---|---|---|---|
| 1 | plan | `plan-ABC-11-api` | Reading, Planning | Start, or the Plan switch | the plan is written |
| 2 | build | `build-ABC-11-api` (the plan session's conversation) | Building, Testing, Finishing | Build it, or the Build switch | Done |
| 3 | review | `review-ABC-11-api-201` | In review | the PR opens, or a push | the findings are written |
| 4 | fix | `fix-ABC-11-api-201` | Fixing | findings or a comment, with Auto-fix | the fixes are staged |
| 5 | conflict | `conflict-ABC-11-api-201` | Conflicts with main | a trial merge conflicts and git cannot replay it | solved and staged, or Your call |
| 6 | check | `check-ABC-11-api-201` | Check failing | a required check stays red after one rerun | the fix is staged, or you are told |

A name is `<job>-<ticket>-<repo>-<pr>`. The repo is there because PR numbers repeat across repos. With no PR yet, there is no PR part; with no ticket, no ticket part (`fix-api-201`). A second session for the same job adds its round (`fix-ABC-11-api-201-2`). Ticket keys keep their case; the rest is lower case.

## What PR Watch does with it now

- It logs each move of a ticket's step and of a story's session in `state-machine.log`, in the state folder, one line per move.
- The step words and asks of a ticket's session are decided by the table: one it has no row for is refused with one line and logged as `refused`; nothing is kept.
- Start, Resume, Stop and Build it are moves by you, decided by the table: one it has no row for is refused with one line (`ABC-11's session runs: Stop it first`), nothing starts or stops, and nothing is kept. A session is kept under its own ticket's key, a subtask's too.
- The other moves are still only logged: one the table has no row for is logged as `would refuse`, and kept.
- Your answer is a message, not a move: it is refused with "This ticket changed: reload" when the ticket moved since the page showed it. So is a click that read an old version.
- When two parts disagree about who owns the next step of a PR, you get one error in Errors, with the source `state machine`. It clears when the parts agree.
- A line reads `<time> [would refuse |refused ]<table> <key>: <from> → <to> by <who> v<n>[ · why]`. A why that names another ticket or PR names it in full (`shop#109 merged`, `ABC-11`).
- Six more tables log their moves the same way: `stack` (a PR built on another, after the one below merged or moved), `review` (a review of one head) and `pass` (a short pass in the review queue), `finding` (your session and the review settling one finding; it ends when the PR merges or closes), `jira` (a Jira move reached or asked of you) and `question` (a session's question on a ticket).
- Every state but an end has a time limit (`limits`, in minutes): about three times its usual time in the log, 12 hours where it waits on a person. `expects` names a move another table must make: a table, a state, minutes. PR Watch only keeps them; a watch that reads the log and the tables says what moved wrong, stayed too long or missed its next step.
- `pr-watch-ctl.sh states --json` prints every table with its limits and next steps, and the log's path.
