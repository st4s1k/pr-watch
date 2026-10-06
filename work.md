# Tools queue

The dev tools' own queue (the runner, the dev board, usage): built here, never through PR Watch's queue. Same item
format and order rule as PR Watch's WORK.md: size ascending, then bug > behaviour > feature > docs > polish; an item
placed by hand says "Pinned: …". Board-only items go live at /reload-plugins; items that change run-queue.sh go live
at the runner's next restart (bash reads a script as it runs it). Whoever builds an item says each stage as it begins,
for the dev board's Tools in flight card: `runner/tools-flight.py build --item "<title start>" --branch <branch>`, then
`check`, `merge --note "<what it waits for>"`, `live`, `done`.

## Queue (in order)

1. **The type check runs with the board's checks.** *(S · behaviour)* `tsc -p devboard --noEmit` (TypeScript 7, the
   native compiler) in the board's check script with its tests and the plugin check; tsc updated to the latest
   release once a day when online, never fetched mid-check; a failure names the TypeScript version that raised it.
2. **Queue, not Next up.** *(S · polish)* The card is the runner's queue: titled "QUEUE" with its counts ("1
   building · 29 waiting"), its first row the item being built (spinner, "building"), the rest numbered from 1; the
   Bugs card the same. Accepted: "ok" (2026-10-07).
3. **A green pulsing border on the In flight cards that are working.** *(S · polish)* The maintainer (2026-10-07):
   "I want a greeen pulsating border on the in flights that are actually working". Pulsing green while that runner
   has a Claude session or a stage running; steady green with reduced motion; calm while waiting; grey while
   restarting; red only when really stopped. The Tools in flight card the same.
4. **Queue grooming by itself.** *(M · behaviour)* runner/groom.py sorts PR Watch's Queue and Bugs, and this file's
   queue, by the rule at every apply (Pinned items keep their place, move-outs last, each move logged); a weekly
   short session drops only what it proves shipped or duplicated in the Queue, Bugs, this queue and "Waiting for the
   maintainer", and asks about the rest. Changes run-queue.sh: live at the next restart.
5. **The suite log in its own pane.** *(M · feature)* The maintainer: "is there a way to see the suite log in
   devboard? as a popup if it is supported maybe?" (no popup in the API: a second pane is the closest). "Log" on a
   failed Tests job card opens a focused pane "Suite log · vX.Y.Z", Escape closes it: what failed first (each failed
   test or check with its first error lines), then the whole log, scrollable.
6. **The runners' session settings: model, effort, workflows.** *(M · feature)* specs/session-settings.md: Claude
   Code's own model list read live, efforts low to max, a workflows switch (the parallel review), per runner;
   the trial on the next L item. Changes run-queue.sh: live at the next restart.
7. **Watch as its own card across the full width; columns end at their own height.** *(M · polish)* The
   maintainer: "I don't like the expanded layout look, usage occupies so much empty space"; the mockup accepted
   ("ok", 2026-10-07). Watch under the two top columns (both open: side by side; narrow: under its card); no card
   stretches to match the other column.
8. **The board reads the runner's state in TypeScript; /progress becomes a board command.** *(L · feature)* The long
   run (specs/plugin-architecture.md): board/*.py into the board, no Python process every 5 s; /progress runs
   without a Claude turn.
9. **The runner in TypeScript, in steps.** *(XL · behaviour)* run-queue.sh (about 550 lines of bash) moves to
   TypeScript while it runs, one part at a time, sharing one typed description of its state with the board.

## Done

Built on branch tools-batch1; each merges into the live folder after the layout switch.

- **Tools card and Tools in flight on the dev board.** *(M · feature)* Tools beside Next up and Bugs (work.md's queue,
  the item being built first), Tools in flight at the bottom (Build, Check, Merge, Live; Merge and Live held while they
  wait for you), from state/tools-flight.json, written with runner/tools-flight.py.
