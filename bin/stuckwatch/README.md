# stuckwatch

A watcher check that stops moving is ended by the watcher itself. DECISIONS.md: "A check that runs 10 minutes awake is
saved and restarted".

## What it takes

- From core: `core.clock` (the awake clock, which stands still while the Mac sleeps), `core.log` (actions.log).
- From netpause: `on`, since a pause is not a stall.
- From the watcher: the notice to send (`prwatch.notify_by_rule`, critical).

## What it gives

`Guard(state_dir, notify)` wraps one check (`bin/pr-watchd.py`). After `PR_WATCH_STUCK_AFTER` seconds awake (600) with
no end, it writes `watcher-stuck-<time>.txt` to the state folder (every thread's stack, the commands it started), one
line in actions.log and one notice ("Watcher restarted: no check finished for 10 min; stuck in <place>"), ends those
commands and the process. Its lock goes with it; the next start of the tick checks again.

One repo's read (`reporead.REPO_SECONDS`, 4 min) stays under `LIMIT`, so a stuck repo fails alone before the watcher restarts.
