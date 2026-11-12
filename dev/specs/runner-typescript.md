# The runner in TypeScript, in steps

The maintainer, on the long run (specs/plugin-architecture.md): "for PR watch and for devboard and for dev tools I
mean, in the long run". For the dev tools: the runner (run-queue.sh, with runner/common.sh, runner/stop.sh and
runner/tools-runner.sh) moves to TypeScript while it runs, one part at a time, sharing one typed description of its
state with the board.

## How a part moves

- A part that moved is a pure `.ts` file in `runner/ts/` and a command of `runner/ts/cli.mjs`, which node runs (node
  22.18 and newer run `.ts` files as they are, no build). cli.mjs and `runner/ts/world.mjs` do the reading and writing
  (the part's files, git, queue.log, the Python it still calls); the `.ts` file decides, given a world to act on.
- The bash that called the part keeps its function's name and calls `ts <command> <args>` (`runner/ts.sh`): the first
  node that runs `.ts` files (22.18 or newer), on PATH, else Homebrew's, else nvm's newest. No node, or a part that
  fails, says so in one queue.log line, not again while the trouble stays the same (the tests job writes its file
  every 2 min); never a traceback in the log. A node that went away (an nvm update) is looked for again.
- A state file the part writes is described once, in `devboard/hooks/statefiles.ts`: its fields and a read that keeps
  only the fields of the right type. The part writes it with those types; the board's reader reads it with them. The
  board itself shows nothing new.
- `tsc -p devboard` checks the `.ts` parts in `runner/ts/` with the board (not the `.mjs` files: plain JavaScript). The part's
  tests: `runner/ts/tests/*.test.mjs`, run by node's own test runner (`devboard/check.sh runner`; the plugin's tests
  cannot import from outside devboard/); its bash side's: `devboard/tests/test_*.py`, whose Home copies
  `devboard/hooks/` for the shared description.

## The steps

1. **The home, and the tests job's state file.** Done 2026-10-07: `runner/ts/`, `runner/ts.sh`,
   `devboard/hooks/statefiles.ts`; `tests_state` writes tests-job.json through `ts tests-state` (it was Python inside
   run-queue.sh).
2. **The tests job's bug items:** `queue_bugs` and `queue_flakes`. Done 2026-10-07: `ts queue-bugs` and
   `ts queue-flakes` (`runner/ts/bugitems.ts`, its files and queue-add.py in `runner/ts/world.mjs`); the failed tests
   read as the board reads them (`reader/failedtests.ts`, `failedLines`: the lines failed-tests.py prints); ts hands
   each part the runner's folders (T, S, LOG, TAG, DEV, REPO). `runner/failed-tests.py` stays for `named` and `suite`
   (step 3) and `ship`'s park (step 6), and goes once nothing calls it (gone in step 6).
3. **The tests job:** `tests_job`, with `suite`, `named` and `slept` (the full suite, its rerun alone, a run the Mac
   slept through). Done 2026-10-07: `ts tests-job` runs the whole job in node until Stop (`runner/ts/testsloop.ts`,
   `runner/ts/suite.ts`; git, tests/run.sh, the clocks and the switches in `runner/ts/testsworld.mjs`); `tests_job`
   tries it again every 2 min when node fails or is not there, and still ends on Stop. ts hands the parts TEST too;
   tests/run.sh gets none of the runner's folders. `slept` still asks Python's two clocks: node's own all count
   sleep. The suite's `quick` mode, which nothing called, is gone, with `runner/quick-modules.py`. A release that
   cannot be checked out is said in queue.log and counts as failed, nothing queued; the next release tries again (the
   bash ended the job there). The tag is marked tested as soon as its suite ends, so a step after it that fails never
   runs the suite again. `runner/failed-tests.py` stays for `ship`'s park (step 6; gone there).
4. **One Claude session and its waits:** runner/common.sh's `session`, `ready`, `limited`, `offline`, `nap` and `hold`.
   Done 2026-10-07: `ts session <label> <folder> <end file> <prompt>`, `ts ready [file]`, `ts nap <seconds> [file]`,
   `ts hold <lock> <pid>` (`runner/ts/session.ts`, `runner/ts/waits.ts`, `runner/ts/hold.ts`; the real world in
   `runner/ts/sessionworld.mjs`, `runner/ts/waitsworld.mjs` and `runner/ts/lockworld.mjs`). common.sh keeps the names: `session` reads the end
   file node writes (the answer file, the result line, then "limited" and "offline" when they hold) into LAST_OUT,
   RESULT and CUT, and `limited` and `offline` read CUT, so they say what the session's end said. ts hands the parts
   LANE and HELD too; common.sh sources ts.sh (the tools runner has ts now). claude and live.py run side by side under
   node (the board's Watch finds a session so), claude's pid in `<answer>.pid` while it runs (Pause and Stop end it by
   that; a runner's own Pause ends only the pids whose `<answer>.how` names that runner on its third line). Node failing before a session, a `ready` or a `hold`: said once (ts), tried again every 2 min; a session
   that started is never run again for it; a `ready` whose STOP came ends. `nap` without node waits the same way in
   bash (its twin: the loops wait on nap while node is away). `ready` looks at its file itself after node, so a STOP
   that came meanwhile ends it. The tests job's nap is the same nap now. `stopping_now` stays in
   bash for runner/stop.sh (step 8), next to its twin `stopsNow`. A part's trouble is said once until that part runs
   well (ts keeps each part's), so a nap that runs well between two failed tries does not say it again. The Python
   the parts call (live.py, settings.py, usage.py, health.py) says its errors on the tmux pane, as from bash.
5. **The errors loop and the weekly groom session:** `errors_loop`, `triage_prompt`, `groom_week`
   (`runner/errorstore.py`'s reading is in the board already). Done 2026-10-07: `ts errors-loop` runs the loop in
   node until Stop (`runner/ts/errorsloop.ts`; errorwatch.py, STOPPED and the session in `runner/ts/errorsworld.mjs`),
   `ts groom-week` the weekly groom (`runner/ts/groom.ts`, with `groom_prompt`; `state/.groomed`, groom.py and the
   commit of work.md in `runner/ts/groomworld.mjs`). Both run their Claude session in node itself (`sessionIn`,
   `runner/ts/sessionworld.mjs`), so no end file goes back to bash. The prompts are the bash ones, word for word.
   `errors_loop` tries a node that failed again every 2 min and still ends on Stop; the loop gives back what it was
   triaging when it starts, so a node that died mid-batch loses nothing. `groom_week` without node is said once and
   tried at the runner's next pass; `.groomed` is written before the session, so one that dies is not run again that
   week. "Once a week" is now 7 full days (the bash's `find -mtime -7` rounds the days up: it groomed after 6).
   Later on 2026-10-07 the maintainer made it once a day ("once a week is too slow", then "ok" to once a day): 24 h
   between two groom sessions, the part `ts groom-week` renamed `ts groom-day`.
   errorwatch.py and groom.py stay Python; groom.py is executable now, as the groom prompt runs it. The two loops
   in node, the tests job and the errors loop, share `until_stop` (run-queue.sh) and `loopWorld` (waitsworld.mjs).
   A loop in node keeps the TypeScript it started with: a change to `runner/ts/` reaches the errors loop and the
   tests job at their next start (Stop and Start), not at `restart` (step 8's).
6. **Shipping:** `syntax_check`, `push_only`, `release_cut`, `ship`, `park`, `fix_tree`, `rebase_fix`. Done
   2026-10-07: `ts ship <sha>`, `ts park <sha|-> <why> <title>`, `ts push <sha>` (the doctor's push and release),
   `ts replay <folder> <sha> <onto> <from>`, `ts fix-tree <sha>` (then `runner/ts/ship.ts`, `syntax.ts`, `push.ts`,
   `release.ts`, `rebase.ts`, `park.ts`, `shipmark.ts` and `docs.ts`; since 2026-11-11 the ship, the park, the push and the
   release are Rust's, `board-window/src/ship/`, and node keeps `rebase.ts` for the replay part (`park.ts` went on
   2026-11-12, when the build loop moved; the
   `fix-session` part is Rust's too: the ship starts `prw-dev run session` itself); the item in flight is recorded in
   state/shipping-<lane>.json; a doctor's push and a restart mark it done, a failed mark is tried again; git, the
   merge drivers, the parsers, park.py, bin/release.sh and the ship lock in `runner/ts/shipworld.mjs`). Each writes
   its one-line answer in a file named last, which run-queue.sh's `answer` reads into ANSWER (`ship`: shipped, parked
   or stopping, still 0, 2 or 1 for the loop); node runs the fix and rebase sessions itself (session.ts's session,
   with the ship lock as HELD while it holds it). Once one started (after its waits) the answer file names it: node
   failing then, the bash side does not run the part again (step 4's rule: a session that started is never run
   again), so `ship` says stopping and the watchdog's doctor settles it, and the loop's replay parks the next item.
   The retry is common.sh's `answered`, shared with `session`, which no longer tries a wrong call (2) again either. ts hands the shipping W, FIX
   and SHIPPED too; ../pr-watch-work/ship, ../pr-watch-work/release and the park folder are node's (shipworld.mjs). The ship lock
   is held by node's own pid, so a node that died mid-push lets go (bash's `$$` would hold it forever). The loop's
   own replay of the next item onto a fixed one is `ts replay` too, the same replay as the push's: the merge drivers
   (bash's CL) are named once, in node. A node that fails or is not there: said once, tried again every 2 min; a wrong
   call (2) is not tried again. A park whose check still fails names the files that do not parse: it named
   runner/failed-tests.py's failures, never any in a parse log; that script is gone. A park with no build and no title
   parks nothing (an empty subject named the first item). park.py's title (a call missed when queuefile.py took it)
   works again. The words of queue.log say "the check again in 30 min" and "log" where they said "the suite"; a fix
   session with no result line parks with "(no result line)" (bash: "()"); with no release tag yet the next version
   is v0.1.0 (bash: ".1.0"). The fix and park folders are checked out by force: a file left changed there no longer
   stops the checkout (bash's fix session then worked on the wrong commit).
7. **The build loops:** run-queue.sh's `loop`, `apply_inbox`, `next_item`, `save_queue`; runner/tools-runner.sh.
   Done 2026-10-07: `ts build-loop [sha] <end file>` runs the feature or the bug runner's loop (LANE) until it ends
   (then `runner/ts/buildloop.ts`, `inbox.ts` and `buildworld.mjs`; since 2026-11-12 it is Rust's, `prw-dev run loop`,
   `board-window/src/loops/build.rs` and `buildworld.rs`), `ts tools-loop
   <end file>` the tools runner's (`runner/ts/toolsloop.ts`; the check, the merge, the Done line and the park in
   `runner/ts/toolsland.ts`; git, tools-work.py, tools-flight.py, check.sh and the land lock in
   `runner/ts/toolsworld.mjs`); runner/tools-runner.sh is a few lines. Both are common.sh's `run_loop`: the end file
   says "started" as the loop begins, then stopped, done or stopping (exit 0, 0, 1). Node failing before it began is
   said once and tried again every 2 min, the loop's STOP ending that wait with its own words; node failing after,
   the runner stops, said ("stopping: the loop failed in node"): the watchdog's doctor looks (the tools runner's
   too, since 2026-10-08: specs/watchdog.md), so a half-built item never builds twice. The item being shipped ships beside the next build
   in a node of its own (`node cli.mjs ship`, as bash's `( ship ) &`): a node there failing before it answered is
   said once and started again in 2 min; its node gone (an nvm update): said, and the runner stops for the doctor.
   Node failing in the loop itself waits for the item being shipped first. The queue is a folder
   (`dev/queue/<lane>/`, queuedir.mjs): a pass puts the inbox's items into it and makes no commit on main, so nothing
   of the queue goes to main before a build and a build cut by the usage limit loses nothing (until 2026-10-27 a queue
   change was pushed to main alone, `push.ts`'s `pushQueueChange`). ts hands each part its STOP file (STOP), so bash and node name it once. The groom runs in the loop
   after an add (Rust's since 2026-11-11, `board-window/src/cmds/groomrun.rs`: the loop starts `groom <queues|tools> <list> <title>...`, and with no list it runs what is wanted, by hand); a part failing there stops the runner. devboard/hooks/reader/ and
   statefiles.ts count as runner files for the tools runner's restart: a loop in node keeps the code it started with.
   (Stop's `save_queue` and its `ts save-queue` went with the lists.) The tools runner's land lock holds node's own
   pid. Gone, as nothing calls them any more: run-queue.sh's `first_item` and `replay`, common.sh's `ready`, `hold`,
   `let_go` and `quiet_git` (`ts ready` and `ts hold` stay). A few small changes: the 30 s after an item or a park is
   a nap STOP ends (bash: a plain sleep); the feature runner no longer clears the bug runner's `.bugs-idle`, which
   made "no bugs queued" said again; a title wrapped onto two lines in WORK.md reads whole (bash: its first line
   only); the tools runner's look for a merge under way reads MERGE_HEAD from the live folder (bash: from its own
   folder). The prompts and the queue.log lines are the bash ones, word for word.
8. **The watchdog, Stop and Start, the commands:** `watch`, `tools_watch`, runner/stop.sh, `start`, `stop`,
   `restart`, `status`; run-queue.sh and tools-runner.sh become a few lines that hand their arguments to node.
   Done 2026-10-07: run-queue.sh and runner/tools-runner.sh hand their arguments to `runner/ts/cli.mjs`
   (`runner/ts.sh`'s `run_node`; bash stays node's parent, so the board still finds `run-queue.sh <command>` and
   `tools-runner.sh loop` in ps); with no arguments run-queue.sh prints its help (exit 2). run-queue.sh's
   commands are `runner/ts/commands.mjs`: the switches (stop: `runner/ts/control.ts`, `controlworld.mjs`; tmux in `tmux.mjs`;
   pause, resume, pause-at, status, start-<runner>, stop-<runner>, stop-tests, stop-errors, unwatch, start, boot, restart, restart-wait, stop, stop-all and stop-wait
   are Rust's now, with `health-loop` and `origin-lock take`: `board-window/src/control/`; `health` is `health.rs`; Stop is `stop.rs` and `stopworld.rs`, the health loop `healthloop.rs`, the lock on origin `originlock.rs` and the logs' daily step `logs.rs`, and it ends the Refactor lane's second builder too), the watchdog (`watchdog.ts`,
   `watchworld.mjs`; Rust's since 2026-11-12: `board-window/src/watchdog/`, and `commands.mjs`, `tmux.mjs` and the part `watch-look` went with it), the loops (tests, errors, loop: the tools runner's with LANE=tools), the
   shipping by hand (ship, park, push: Rust's since 2026-11-11; the fix session by hand is gone). The parts alone stay for a hand run
   (`runner/ts/parts.mjs`: tests-state, queue-flakes, session, ready, nap, hold, groom, replay, fix-tree,
   watch-look; tools-watch until 2026-10-08, when the watchdog took every lane: specs/watchdog.md); `ship <sha> [answer file] [title]` is one command for both (the ship beside the next build
   names its answer file, and its item's title as its build started: a park finds the item by it). The answer files
   and the end files the bash read are gone, with them the bash retries: node runs the whole
   runner, so a node that went away no longer matters mid-run. The runner's folders come from where cli.mjs is, $HOME
   and LANE (`world.mjs`'s `folders`; what bash once handed the parts is never passed on to tests/run.sh, check.sh or
   the restart). Node failing: in a loop that runs until Stop (the tests job, the errors loop: `untilstop.ts`'s
   `untilStop`) said once and tried again every 2 min, Stop ending that wait; in a build loop (`loopExit`): "stopping:
   the loop failed in node (<its error>)", one line (bash said the error and the stop on two), also when it does not
   load or a promise fails that nobody waited for; anywhere else: "<command> failed in node: <its error>" in
   queue.log; the ship beside the next build says its child's error itself, once (the child tells it on stderr); exit
   1. No node: one queue.log line ("no
   node that runs TypeScript (22.18 or newer): <command> did not run") and nothing runs; the 2 min retries of steps 3
   to 7 are gone with the bash that made them. The doctor's prompt now says run-queue.sh's commands run in node
   (runner/ts/); the rest of every prompt and every queue.log line is the bash ones, word for word. Gone:
   runner/common.sh, runner/stop.sh, ts.sh's `ts` (`find_node` and `run_node` stay).

Then 2026-11-11: one runner session and the `settings` tool run in Rust (`prw-dev run session`, `prw-dev run settings`,
`board-window/src/session/`). The loops stay in node. They start a session through `runner/ts/sessionworld.mjs` and read its end as JSON.
