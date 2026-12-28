# A ticket's states

Every state a ticket can be in, who owns it, and what PR Watch does with it. Back to [How it works](../README.md) and the [README](../../../README.md).

The picture and this page are kept by hand since the old app's drawing script went. Reworking is kept in the `pr` table, and only Chat is not kept yet. The **Stages** button (in **Detail** for PR reviews and tickets, and in the opened card's buttons on My PRs) lights one PR's way through this picture.

## The picture

![A ticket's states: its session, each ticket's steps, and a PR's states, coloured by owner](states.svg)

## Rules on every state

Most of these are built today: the reminder (Settings › Tickets › Remind after, 4 h by default), Reworking, and one active branch job per PR (`states.owner_job` and `Pr::holds_the_branch`). Only Chat is not kept yet.

- Each automatic move names its switch, such as Plan, Build, Auto-fix or Auto-merge. With the switch off, the state waits for you.
- Paused, from any state, back where it was after: outside the working hours (automatic moves only), a usage limit, or the network down. A session that crashed is restarted once, then stopped. A push refused because someone pushed meanwhile goes back to In review.
- A state that waits for you reminds you once after 4 hours, on the card.
- Chat: from any state you can write to the ticket's session. An ended session resumes in the same conversation. Its answer decides the move. Only an answer: no move. The plan changes: back to Planning. The open PR needs a change: Reworking. A new ticket is needed: a card for it.
- One job holds the branch at a time, in this order: conflict, staged/push, rebase (behind main), reworking (change asked), check failing, fixes (findings/comments).

## Who owns each state

| Part | State | Owner | Limit |
|---|---|---|---|
| Ticket's session | Starting | app | 10 min |
| Ticket's session | Working | the session | waits: it works as long as its task takes |
| Ticket's session | Waits for approval | you · reminds after 4 h | none |
| Ticket's session | Idle | app | 30 min; at the AI plan's limit, 30 min after its reset |
| Ticket's session | Ended | nobody | none |
| Ticket's step | Reading | plan session | 1 h |
| Ticket's step | Planning | plan session | 1 h |
| Ticket's step | Plan ready | you · reminds after 4 h | none |
| Ticket's step | Building | build session | 75 min |
| Ticket's step | Testing | build session | 1 h |
| Ticket's step | PR open | app | waits: its PRs decide |
| Ticket's step | Finishing | build session · delivery | 2 h |
| Ticket's step | Local work | local work session · a part by hand | 1 h |
| Ticket's step | Moving in Jira | app | waits: a sibling, main's run, your answer or a failed call |
| Ticket's step | Your call | you · reminds after 4 h | none |
| Ticket's step | Done | session ends after 30 min | none |
| Ticket's step | Waits for a subtask | app | waits: its subtask ends first |
| Ticket's step | Stopped | you · reminds after 4 h | none |
| Ticket's step | Waiting for gate | app | waits: usage gate reopens |
| Ticket's step | Not yours | you · reminds after 4 h | none |
| Ticket's step | Over | app · reminds after 4 h | none |
| PR | In review | review session · reads it | 10 min from the last heartbeat, even while a pass is open; past the limit it moves to Your call |
| PR | Fixing | your session first, else fix session | 70 min; at the AI plan's limit, 70 min after its reset |
| PR | Checks running | GitHub · required CI checks pending · reminds after 4 h | none |
| PR | Waits for approval | teammates · approve · reminds after 4 h | none |
| PR | Ready to merge | you · Auto-merge off or held · reminds after 4 h | none |
| PR | Pushing | app · one commit | 55 min |
| PR | Staged | you · reminds after 4 h | none |
| PR | Your call | you · 3 rounds, no deal · reminds after 4 h | none |
| Finding | Your call | you · reminds after 4 h | none |
| PR | Behind main | app | 25 min |
| PR | Conflicts with main | conflict session | 200 min; at the AI plan's limit, 200 min after its reset |
| PR | Check failing | check session | 1 h; at the AI plan's limit, 1 h after its reset |
| PR | Draft | you (your own draft) or PR Watch (a ticket's draft) | waits: you mark your draft ready; PR Watch reviews a ticket's draft privately and marks it ready once nothing is left |
| PR | Not reviewed | you · you moved it here · never reminds | none |
| PR | Reworking | build session | 1 h |
| PR | Chat | you and build session | 12 h |
| PR | Closed | nobody | none |
| PR | Stopped | you · reminds after 4 h | none |
| PR | Waiting for gate | app | waits: usage gate reopens |
| PR | Merge refused | you · reminds after 4 h; leaves to Behind main or Conflicts with main when the base moved | none |
| PR | Merging | app · Auto-merge | 10 min from its turn in its repo; past the limit it moves to Your call, also when GitHub never answers whole on it |
| PR | Merged | ticket goes to Finishing | none |

With the PR's Auto-fix off, its Fixing waits on you: the card says "Fixing · you", there is no limit, and it reminds after 4 hours like every wait on you. The same holds while your own session holds the ticket: the card says "Fixing · <your session>", with no limit and no alarm, until the fix session takes the PR after 10 minutes of silence; its 70 minutes count from the take. While no fix session can start for a fault of the whole Mac, the PR stays in Fixing, and its 70 minutes count from the last start that failed for it. Its card says why, on a Heads-up line. Such a fault is a list of instructions that cannot be read, a database that cannot be read, or a missing Claude Code or Antigravity. A PR past its time limit goes to Your call, and a fix session still at work on it can hand in its fix from there: the PR goes back to Fixing, and its 70 minutes start again. Each new Fixing stay tells your session again what is open. A session at a prompt is not told until it is free, and its 10 minutes start from the telling. Under a claim on the ticket or the PR (`ticket-workflow claim`) your running session is told the open items too, and reminded once after 10 minutes, and the fix session never takes the PR. A claim by `ticket-workflow claim` lasts in every stage. In Fixing, Behind main, Conflicts with main and Check failing, the PR is held and its card names who holds it. A held PR Behind main is not read again at its limit and never goes to Your call. Your running session is told once in each Behind main stay: rebase and push. Not while it waits at a prompt.

A ticket goes to Not yours when two Jira reads in a row show it is not yours. An open PR of yours with the ticket's key moves it to PR open from Planning, Plan ready, Building, Testing, Over or Not yours. When it comes back from Not yours this way, its running session is told once to go on. A story with an open subtask assigned to a teammate waits on that person and shows the subtask and its status. It moves on when the subtask closes.

When a waiting subtask's turn comes, or a ticket comes back from Not yours, PR Watch starts its plan. If the plan cannot start, the row says "Planning · PR Watch", and PR Watch tries again every 10 minutes.

## Sessions

This is the plan. Today a ticket's session is named `ABC-11-api-plan`, its build after Build it `ABC-11-api-build`, and a PR's fix session `ABC-11-api-201-fix`. The conflict and failing-check passes start their own sessions. Nothing else starts one. The app's own code does the rest.

| # | Session | Name | Owns | Starts when | Ends when |
|---|---|---|---|---|---|
| 1 | plan | `ABC-11-api-plan` | Reading, Planning | Start, or the Plan switch | the plan is written |
| 2 | build | `ABC-11-api-build` (goes on in the plan session's conversation) | Building, Testing, Finishing | Build it, or the Build switch | Done |
| 3 | review | `ABC-11-api-201-review` | In review | the PR opens, or a push | the findings are written |
| 4 | fix | `ABC-11-api-201-fix` | Fixing | findings or a comment, with Auto-fix | the fixes are staged |
| 5 | conflict | `ABC-11-api-201-conflict` | Conflicts with main | a trial merge conflicts and git cannot replay it | solved and staged, or Your call |
| 6 | check | `ABC-11-api-201-check` | Check failing | a required check stays red after one rerun | the fix is staged, or you are told |
| 7 | local | `ABC-11-api-local` | Local work | the ticket merged and its plan has a `- You:` step, or its plan has only `- You:` steps | it wrote `local.json` and said `ticket-workflow step <KEY> worked` |

A name is `<ticket>-<repo>-<pr>-<job>`, from the widest scope to the narrowest. The repo is there because PR numbers repeat across repos. With no PR yet, there is no PR part; with no ticket, no ticket part (`api-201-fix`). Old sessions keep their old names. A second session for the same job adds its round (`ABC-11-api-201-fix-2`). Ticket keys keep their case; the rest is lower case.

## What PR Watch does with it now

- It logs each move of a ticket's step and of a story's session in `logs/state-machine.log`, in the state folder, one line per move.
- The step words and asks of a ticket's session are decided by the table: one it has no row for is refused with one line and logged as `refused`; nothing is kept.
- Start, Resume, Stop and Build it are moves by you, decided by the table: Start prints `<KEY> is already <state>`, Build it prints `<KEY> is <state>: Build it takes a plan that is ready`, and table door refusals print `<KEY> is <state>: <event> by <by> is not a next step from there`. Nothing starts or stops, and nothing is kept. A session is kept under its own ticket's key, a subtask's too.
- Every move goes through the door: a move the table has no row for is refused and its key is parked.
- Your answer is a message, not a move: it is refused with "This ticket changed: reload" when the ticket moved since the page showed it. So is a click that read an old version.
- Invalid table moves park the key via `door::Call` instead of reporting a state-machine disagreement error to Errors.
- Moves log `<table> <key>: <from> → <to> by <who> v<n> (<why>)` and refusals log `<table> <key>: refused, parked: <line>`. A why that names another ticket or PR names it in full (`shop#109 merged`, `ABC-11`).
- The tables are `pr`, `item`, `step`, `question`, `pass`, `session`, `say` and `comment`; each logs its moves the same way.
- Every state that is not an end says its limit, and a table that leaves one out fails its own check. A limit is minutes, with what happens then (a move the app sends, a park or a Late line). A reminder, after the hours of Settings › Tickets › Remind after; or a wait, with its reason (Draft: you mark your own draft ready; Not reviewed: you moved it here). A limit that reads the key again names the move it ends in, and the table fails its check when the app cannot send it. Health lists a wait for you (Your call, Staged, Merge refused, a parked ticket) once it passes 24 awake hours. A step's limit stands still while its question waits for you, and counts from your answer. The session states Starting and Idle have minutes: Idle 30 min (`limits`, in minutes). `expects` names a move another table must make: a table, a state, minutes. PR Watch only keeps them; a watch that reads the log and the tables says what moved wrong, stayed too long or missed its next step.
- `ticket-workflow tables --json` prints every table with its limits and next steps, and the log's path.
