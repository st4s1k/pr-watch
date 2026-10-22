# Rival design: a robust state machine for a ticket and its PRs

## The one rule
Store only what PR Watch decided and cannot read back. Work out everything else from facts at each check.
DECISIONS already says "one reader of GitHub: the check decides". `bin/myprs/ready.py` already works out the PR's
seven points from facts. So the PR gets no stored states. A stored PR state would drift from GitHub on the first
missed check.

## What gets stored states: the story's session (one machine per story, not per ticket)
- The unit is the session, and there is one session per story (`starts.json` is keyed by story already).
- Subtasks are a line inside the story's record: `line: [ABC-11, ABC-12]`, `at: ABC-11`. Moving to the next
  subtask is one move on the story, under one lock. One file per ticket cannot do that atomically.
- States: starting, reading, planning, plan_ready, building, testing, pr_open, finishing, done,
  stopped(why), ended(why), left(why).
- Two flags, not states: `question` (any working step may hold one) and `held` (Claude Code waits on a prompt).
  As states they would double the table. As flags they never block a step change, and a step change clears them,
  as `session.json` does today.
- Not stored at all, worked out per check: To Do, Queued 1st/2nd (from Sessions at once and row order),
  Waits for ABC-11's PR (from the line and that PR's facts), Yours by hand (claims.json, its own owner).

## One table, one door
- `machine.py`: `MOVES = {(state, event): (next, guard)}`. Every allowed move is in it. Nothing else may write
  the state.
- `move(story, event, by, expect)`: compare-and-set on a version number, under the file's lock.
  - A move from a stale view (a click on an old page, a session's late `step`) is refused.
    The refusal is logged: "refused: build at plan_ready? no, at testing (click, v41 vs v43)".
  - The same event twice is a no-op, so retries and the messenger's "until it arrives" are safe.
- Events have three sources, all through the same door:
  - clicks: start, build_it, answer, stop, resume
  - the session: step <name>, ask, unask, done
  - the check: pr_seen, pr_merged, pr_closed, session_gone, left_you, timer(<name>)
- Every move appends one line to `moves.log`: story, from, to, event, by, version, at. Activity and the
  Errors panel read it. Any state can be explained by its last lines.

## Drift repair: reconcile emits events, never writes
- Each check runs `reconcile(facts)`. It compares the stored state with the facts and sends the event the facts
  imply, through `move()`. Example: stored pr_open, GitHub says merged, so it sends pr_merged.
- Today `sweep()`, `mergedend.py`, `finish.py` and `subtasks.py` each write state on their own. They become
  reconcile rules: one place, same table, same log.
- Timers are events too: no answer in 10 min, 2 hours after the merge word, 30 min stay-open. Each is a rule
  reading the stamp in the record. None is a sleeping process.
- A fact the table has no move for (merged while still at planning) is not forced. It goes to Errors as "PR
  merged while its session was at planning", and the story goes to stopped(why) by an allowed move.

## The PR side: open items, not states
- A PR's state is the seven points of `ready.py`, worked out each check. Nothing stored.
- What is stored are open items, each with one small lifecycle and an owner:
  - finding: open, debating(round), agreed, fixed_staged, read, pushed. Or not_a_problem, or your_call.
  - comment: open, fixed_staged, pushed, answered, resolved. Or your_call.
  - hand (h1): open, done, read, pushed. Or replaced.
- `settle.json`, `handed`, `teamcomments` already hold these. Keep the files. Give them one shared table of
  item moves and the same `move()` door and log.
- Several PRs per ticket, and PRs no ticket session made, then need nothing new: the PR side never asks which
  ticket made it. The ticket only links to the PRs whose branch names its key.

## Migration in small steps, each shippable alone
1. Shadow: `machine.py` plus a checker that reads today's files at each check and logs every move the table
   would refuse. No behaviour change. Run a week, fix the table or the bugs it finds.
2. Route `step`, `ask`, `unask` (pr-watch-ctl.sh) through `move()`.
3. Route Start, Build it, Stop, Resume and the answer through `move()`, with the version from the page.
4. Turn sweep, mergedend, finish and subtasks into reconcile rules, one per release.
5. Put the item lifecycles of settle, handed and teamcomments behind the same door.
6. Drop the duplicate fields (`stopped` in session.json, `state` in starts.json) once nothing reads them.

## What the maintainer sees
- The diagram is the table, drawn from `MOVES` by a script, so the picture never drifts from the code.
- The row text comes from the state plus its flags. One map, next to the table.
