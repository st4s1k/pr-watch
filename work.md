# Tools queue

The dev tools' own queue (the runner, the dev board, usage): built here, never through PR Watch's queue. Same item
format and order rule as PR Watch's WORK.md: size ascending, then bug > behaviour > feature > docs > polish; an item
placed by hand says "Pinned: …" ("Pinned: first" keeps it on top). The runner keeps this list in that order too
(runner/groom.py, at every apply). Board-only items go live at /reload-plugins; items that change run-queue.sh go live
at the runner's next restart (bash reads a script as it runs it). Whoever builds an item says each stage as it begins,
for the dev board's Dev tools fold (its In flight): `runner/tools-flight.py build --item "<title start>" --branch <branch>`, then
`check`, `merge --note "<what it waits for>"`, `live`, `done`.

## Queue (in order)

1. **A tools runner builds this queue by itself.** *(L · behaviour)* Pinned: first. The maintainer, 2026-10-07: "I
   hoped it would be automated", then picked a third runner, "tool runner" (a third build at once; tools builds are
   light). tmux pr-watch-tools-runner (LANE=tools): the first work.md item, built in a worktree of the tools on a
   branch, devboard/check.sh and the runner's tests must pass, a fast-forward merge into the tools' main (rebased on
   a main that moved; a clash parks it under "Waiting for the maintainer"), the item under Done with its commit.
   Runner files changed: every runner restarts between items. Board files changed: a toast "devboard X is ready:
   /reload-plugins". Its own session settings line, its state on the board's states line, the Tools In flight "built
   by the tools runner". Same pause, health check, usage gate and watchdog as the others.
2. **The board names its session pr-watch-dev when it starts.** *(S · feature)* The maintainer, 2026-10-07: "can the
   devboard upon start run /rename pr-watch-dev?", "I know it could connect to a session automatically, with a
   command, so I think this is possible". On session.start in ~/Workspace/pr-watch or pr-watch-tools it runs the
   rename ($.command.run); a second session there becomes pr-watch-dev-2, so messages from other sessions find the
   board's session by name.
3. **No Close button: the pane's own ✕ closes it.** *(S · polish)* The maintainer, 2026-10-07: "there's already an x
   there, why do we need close". The header keeps Pause or Resume; the engine's ✕ (and Escape) close the pane, and
   the ui.close hook resets what Close reset. The Close button was there only for tests (a test cannot fire
   ui.close): test what the close does as a plain function instead.
4. **Stop and Start: a clean end of everything, beside Pause.** *(M · behaviour)* The maintainer, 2026-10-07: "a [ Stop ]
   button, which would also be a graceful shutdown of all devboard operations and sessions, different from pause ...
   Stop/Start would be a bit more agressive, terminal, still graceful", then "ok" to this. The header: [ Pause ] [ Stop ];
   Stop asks "Stop now" · "After the current items" · "Cancel". Stop now: every runner session ends (not kept for a
   resume); a push or release under way finishes first (ship lock); a running suite ends; every loop ends (the three
   runners, the tests job, the errors loop, the health loop, the watchdog). After the current items: each loop
   finishes its item, then the same. Stopped: an amber "stopped by you at HH:MM", the header [ Start ]; Start runs
   run-queue.sh start, interrupted items build again from scratch. Kept: the queues, the inbox, the logs, the
   branches of interrupted builds. Never touched: the maintainer's interactive sessions. Commands run-queue.sh
   stop-all [now|after] and start; tests with fake tmux and claude, never the live loops.
5. **The board reads the runner's state in TypeScript; /progress becomes a board command.** *(L · feature)* The long
   run (specs/plugin-architecture.md): board/*.py into the board, no Python process every 5 s; /progress runs
   without a Claude turn.
6. **The runner in TypeScript, in steps.** *(XL · behaviour)* run-queue.sh (about 550 lines of bash) moves to
   TypeScript while it runs, one part at a time, sharing one typed description of its state with the board.

## Done

Built on branch tools-batch1, merged into the live folder by the maintainer.

- **Tools card and Tools in flight on the dev board.** *(M · feature)* 624218d: Tools beside Next up and Bugs (work.md's
  queue, the item being built first), Tools in flight at the bottom (Build, Check, Merge, Live; Merge and Live held
  while they wait for you), from state/tools-flight.json, written with runner/tools-flight.py.
- **The type check runs with the board's checks.** *(S · behaviour)* f9fb3f3: devboard/check.sh runs the board's tests,
  the type check (tsc -p devboard --noEmit), the plugin check and the readers' tests; tsc goes to TypeScript's latest
  release once a day when online, before the checks; a failed type check names its TypeScript version.
- **Queue, not Next up.** *(S · polish)* 40773f0: The Queue, Bugs and Tools cards: titled with their counts ("1 building
  · 29 waiting"), the item being built first (a spinner, its title in blue, "building"), the rest numbered from 1.
- **A green pulsing border on the In flight cards that are working.** *(S · polish)* 7c8b197: The In flight cards (the
  runner's, the bug runner's, the tools') pulse green while their runner works (a Claude session of its own or a stage
  running), steady green with reduced motion, calm while waiting, grey while restarting, red only when stopped
  (devboard/hooks/working.ts).
- **Queue grooming by itself.** *(M · behaviour)* 139ec91: runner/groom.py is the one order of every list ("Pinned:
  first" on top, then size, kind, move-outs last); the runner sorts its list at every apply (each move in queue.log),
  the tools' work.md too, and queue-add.py places by it; a weekly groom session drops what it proves shipped or
  duplicated and asks about the rest (Waiting on the side). Live at the next runner restart.
- **The suite log in its own pane.** *(M · feature)* 686ff0a: Log on a failed Tests job card opens a focused pane "Suite
  log · vX.Y.Z" (Escape or Close closes it): what failed first, each failed test or check with its first error lines,
  then the whole log, scrollable (board/suitelog.py).
- **The runners' session settings: model, effort, workflows.** *(M · feature)* 166a26f: A line each under the board's
  top for the runner's and the bug runner's sessions: model (Claude Code's own list), effort (low to max), workflows,
  each a button; state/sessions.json, read by session() as each session starts (--model, --effort; workflows on: the
  build's review as one workflow); Watch and the queue.log line say what a session runs on. Live at the next runner
  restart.
- **Watch as its own card across the full width; columns end at their own height.** *(M · polish)* 5d8f3ed: Watch is a
  card of its own: wide, under the two top columns across the full width (both open: side by side); narrow, under its In
  flight card; the top columns end at their own height, no card stretches.
- **Model and effort are dropdowns; effort has its default, named.** *(M · feature)* 4d90d8f: The runner lines'
  model and effort are Claude Code's own Select, in the line (a click opens it, ↑ ↓ Enter pick); effort gains
  "default", no --effort, named from the session's init event ("default (xhigh)"), before any from Claude Code's
  settings.
