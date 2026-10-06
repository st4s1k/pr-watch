# Tools queue

The dev tools' own queue (the runner, the dev board, usage): built here, never through PR Watch's queue. Same item
format and order rule as PR Watch's WORK.md: size ascending, then bug > behaviour > feature > docs > polish; an item
placed by hand says "Pinned: …". Board-only items go live at /reload-plugins; items that change run-queue.sh go live
at the runner's next restart (bash reads a script as it runs it).

## Queue (in order)

1. **Tools card and Tools in flight on the dev board.** *(M · feature)* The maintainer (2026-10-07): "so it's like a
   queue, let's add a card for it and an in flight at the bottom", "you can even groom the queue". A Tools card
   beside Queue and Bugs lists this file's queue (its first row the item being built, "building"); a Tools in flight
   card at the bottom shows that item and its stages: Build, Check (tests and type check), Merge (into the live
   folder), Live (board: after /reload-plugins; runner: after its next restart), from state/tools-flight.json, which
   whoever builds writes at each stage. Pinned: first (the rest shows on it).
2. **The type check runs with the board's checks.** *(S · behaviour)* `tsc -p devboard --noEmit` (TypeScript 7, the
   native compiler) in the board's check script with its tests and the plugin check; tsc updated to the latest
   release once a day when online, never fetched mid-check; a failure names the TypeScript version that raised it.
3. **Queue, not Next up.** *(S · polish)* The card is the runner's queue: titled "QUEUE" with its counts ("1
   building · 29 waiting"), its first row the item being built (spinner, "building"), the rest numbered from 1; the
   Bugs card the same. Accepted: "ok" (2026-10-07).
4. **A green pulsing border on the In flight cards that are working.** *(S · polish)* The maintainer (2026-10-07):
   "I want a greeen pulsating border on the in flights that are actually working". Pulsing green while that runner
   has a Claude session or a stage running; steady green with reduced motion; calm while waiting; grey while
   restarting; red only when really stopped. The Tools in flight card the same.
5. **Queue grooming by itself.** *(M · behaviour)* runner/groom.py sorts PR Watch's Queue and Bugs, and this file's
   queue, by the rule at every apply (Pinned items keep their place, move-outs last, each move logged); a weekly
   short session drops only what it proves shipped or duplicated in the Queue, Bugs, this queue and "Waiting for the
   maintainer", and asks about the rest. Changes run-queue.sh: live at the next restart.
6. **The suite log in its own pane.** *(M · feature)* The maintainer: "is there a way to see the suite log in
   devboard? as a popup if it is supported maybe?" (no popup in the API: a second pane is the closest). "Log" on a
   failed Tests job card opens a focused pane "Suite log · vX.Y.Z", Escape closes it: what failed first (each failed
   test or check with its first error lines), then the whole log, scrollable.
7. **The runners' session settings: model, effort, workflows.** *(M · feature)* specs/session-settings.md: Claude
   Code's own model list read live, efforts low to max, a workflows switch (the parallel review), per runner;
   the trial on the next L item. Changes run-queue.sh: live at the next restart.
8. **Watch as its own card across the full width; columns end at their own height.** *(M · polish)* The
   maintainer: "I don't like the expanded layout look, usage occupies so much empty space"; the mockup accepted
   ("ok", 2026-10-07). Watch under the two top columns (both open: side by side; narrow: under its card); no card
   stretches to match the other column.
9. **The board reads the runner's state in TypeScript; /progress becomes a board command.** *(L · feature)* The long
   run (specs/plugin-architecture.md): board/*.py into the board, no Python process every 5 s; /progress runs
   without a Claude turn.
10. **The runner in TypeScript, in steps.** *(XL · behaviour)* run-queue.sh (about 550 lines of bash) moves to
    TypeScript while it runs, one part at a time, sharing one typed description of its state with the board.
