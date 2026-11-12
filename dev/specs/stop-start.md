# Stop and Start: a clean end of everything, beside Pause

The maintainer, 2026-10-07: "a [ Stop ] button, which would also be a graceful shutdown of all devboard operations and
sessions, different from pause ... Stop/Start would be a bit more agressive, terminal, still graceful", then "ok" to
this.

## What you see

- The dev board's RUNNERS card, at the right end of its title line (since 2026-10-13; the top line before): [ Pause ]
  [ Stop ]. Stop asks "Stop now" · "After the current items" · "Cancel".
- While it stops: an amber card, "Stopping now (pressed at 18:02). Waits for a push or release under way." (or
  "Stopping after the current items ... Waits for the tests job, the errors loop, on their items."), the NOW card's
  states above it; the RUNNERS card [ Pause ] [ Stop ] [ Start ] (Stop again to make it now, Start to go on).
- Stopped: an amber card, "Stopped by you at 18:03. Press Start to go on.", what Start does and what was kept;
  the RUNNERS card [ Start ]. Never red: no toast, no Stuck row, no "runner stopped" for it. The status line under the
  prompt: "■ stopped by you at 18:03 · press Start to go on".
- A runner you stopped on its own (stop-bugs, stop-testfix, stop-tools, stop; since 2026-10-26): its NOW row says amber "stopped by you at 20:54"
  with its own [ Start ] (`run-queue.sh start-queue | start-bugs | start-testfix | start-tools`); no Stuck row, never red.
- /progress: "Stopped by you at 18:03: nothing runs ... press Start (or run-queue.sh start) to go on".
- queue.log: "stop: Stop pressed (now) ...", "stop: waits: ...", "stop: kept what pr-watch-dev had uncommitted:
  branch stopped/pr-watch-dev-<time>", "stop: everything ended (stopped by you) ...", "stop: Start pressed ...".

## What happens

`run-queue.sh stop-all now|after` (runner/stop.sh; since step 8 of specs/runner-typescript.md runner/ts/stop.ts; now Rust: board-window/src/control/stop.rs and stopworld.rs)
writes `state/STOPPED` ("<time> now|after") and starts its end in tmux `pr-watch-stop` (`prw-dev run stop-wait`), so the board never waits. The end first ends a restart under way (`pr-watch-restart` and the
`.restart-*` marks: it must start no runner again).

- **Stop now**: no Claude session starts any more (`ready`, runner/ts/waits.ts) and no push either (`hold`,
  runner/ts/hold.ts, the ship lock); a push or release under way (the ship lock, with a rebase session it needs) or a tools merge with its Done line and
  its In flight (`.tools-land.lock`) finishes. Then
  every loop ends: the three runners, the tests job and its suite, the errors loop, the health loop, the watchdog; then
  every runner session still alive, not kept for a resume (a `sessions/*.pid` whose pid is a `claude -p` that
  started before the file was written); then the lock on origin is let go (`board-window/src/control/originlock.rs`: another Mac may
  build; README.md, "Continue on another Mac").
- **After the current items** (`run-queue.sh stop` is the same): every runner is stopped in the holds (`state/holds.json`, by you) and ends after its item; the tests job
  and the errors loop end at their next pass (a suite or a triage that runs finishes first); the watchdog ends at its
  next look and starts nothing again. A loop that only waits (the usage gate, an empty Bugs list, Pause or the health
  check before its next item) ends within 30 s (`nap` and `ready` with its STOP, runner/ts/waits.ts). Once every loop ended by itself, the same as
  Stop now.
- Then: the inbox items a killed build had taken are in the queue folder already (put there before it began);
  what a build left uncommitted in `../pr-watch-work/dev`, `../pr-watch-work/bugs`, `../pr-watch-work/fix`,
  `../pr-watch-work/bugfix`, the Refactor lane's two (`refactor`, `refactor-2` and their fix folders; node's Stop never ended its second builder, the Rust one does) or the tools' worktree goes on a new branch `stopped/<folder>-<time>`, the folder left clean;
  the tests job says off; the tools' In flight of an item being built or checked goes; `state/STOPPED` gets "ended
  <time>".
- **Start**: `run-queue.sh start`: an end that runs finishes first (up to a minute), STOPPED and the runners' stops go, every Pause stays (only Resume ends it),
  then everything starts; interrupted items build again from scratch (the tests job tests the interrupted tag again,
  the errors loop takes its batch again).
- While stopped: `run-queue.sh restart` does nothing (Start starts everything on the new files).

## What stays

- Kept: the queues, the inbox, the logs, the branches of interrupted builds.
- Never touched: the maintainer's interactive sessions (only pids from `sessions/*.pid` that are claude, and the
  runners' own tmux sessions).
- `run-queue.sh stop` (the three runners after their items), `stop-tools`, `stop-tests`, Pause and Resume work as before.
