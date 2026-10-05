# The running step's action count moves while it runs

The maintainer: "it is usually 0 actions so far or done N actions, doesn't show intermediary in process states".
Cause (bin/review-status.py, the status loop): it polls every 15 s, but pushes the lock body, and saves the count
the card reads (status.steps.json "shown"), only when (step, detail, waiting, milestone) changes or at the heartbeat
(60 s, up to 180 s while builds or workflows run). The action count is not part of that key, so a step shows
"working, 0 actions so far" at its start and is usually "done, N" by the next push.

Fix:
- Local, for the card: every poll the loop counts the running step's actions and writes status.steps.json when the
  count changed; the poll goes from 15 s to 5 s (local file reads only). The card (read every 3 s) then moves
  within ~5 s of each action.
- GitHub, for the lock: a changed count also triggers a push, at most one every 20 s (a new step, detail or waiting
  still pushes at once); the heartbeat stays for the "Updated" time.
- Tests: a transcript growing by 3 tool calls between polls → steps.json "shown" goes 0 → 3 within one poll; the lock
  is pushed on a count change but not twice within 20 s; a step change pushes at once.
