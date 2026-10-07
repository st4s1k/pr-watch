# Tools queue

The dev tools' own queue (the runner, the dev board, usage): built here, never through PR Watch's queue. Same item
format and order rule as PR Watch's WORK.md: size ascending, then bug > behaviour > feature > docs > polish; an item
placed by hand says "Pinned: …" ("Pinned: first" keeps it on top). The runner keeps this list in that order too
(runner/groom.py, at every apply). Board-only items go live at /reload-plugins; items that change run-queue.sh go live
at the runner's next restart (bash reads a script as it runs it). Whoever builds an item says each stage as it begins,
for the dev board's Dev tools fold (its In flight): `runner/tools-flight.py build --item "<title start>" --branch <branch>`, then
`check`, `merge --note "<what it waits for>"`, `live`, `done`.

## Queue (in order)

1. **The watchdog fixes whatever goes wrong in any lane by itself, and the In flight card shows it.** *(M · bug)*
   Pinned: first.
   The maintainer (2026-10-08): "why is in flight red?", "yes" to a step far past its usual time showing as stuck,
   then "I want to be out of the loop if possible, I have a few levers of control, pause, model, effort, asking you
   to add items to the queue, but fixing is your responsibility, or rather orchestrators responisiblity, the main
   runner", then on a rule limited to unsticking runners, "too narrow of a rule". Releases failed five times from
   2026-10-07 18:04 to 2026-10-08 01:36 (the README pictures) with no one acting, and on 2026-10-08 the bug runner's ship of 3cf1224 hung in Check from 22:08 (item 2's stall); its In flight
   showed the last ship (d0828dd, Release failed, red) for hours, nothing restarted it, and the runners' planned
   restart waited behind it. Fix:
   - The board reads the running `cli.mjs ship <sha>` process (its sha and start time, as it reads a release) and
   shows that ship, Check running since then.
   - Every lane (the feature runner, the bug runner, the tools runner, the tests job, the errors and health loops)
   and every kind of trouble gets a doctor session, as the feature runner's stop does today (same limits: at most
   3 in 12 h per lane, no usage gate): a stop; a failed stage (check, push, release, merge, live; a release that
   failed is fixed and cut again, not left for the next ship); a hang (a stage or session past three times its
   usual time from the last ships and builds in queue.log, at least 10 min, with no new line from that lane): the
   hung process found and ended, or the lane restarted. Built items are replayed, nothing is lost. The doctor
   fixes the cause where it lies (PR Watch's scripts as an S · bug item it ships, the tools in their own repo).
   "watchdog: <lane> <what went wrong>: <what the doctor did>" in queue.log.
   - The card: the stage amber, "Check · stuck 3 h 52 min (usually under 1 min) · the watchdog is on it", then for
   an hour "unstuck at 02:31 (Check ran 4 h)". Red stays for a runner that stopped; amber is for the watchdog,
   never a request to the maintainer.
   - The watchdog has no item to finish: it restarts itself on new files at once, so this goes live without waiting
   for the lanes (today's restart waits for the hung lane).
   - The watchdog knows the maintainer's intent: runner/charter.md opens the prompt of every session the runners
   start (the doctor, the build, the tools build, the errors triage). The maintainer: "maybe it shouldn't be a
   memory, but something a watchdog knows".
   Tests: a failed release gets a doctor and is cut again; a ship process with no log line shows its Check running;
   a Check at 4 h is a hang and gets one doctor; a
   Release within its usual time is not; a fourth hang in 12 h is left with "left for the maintainer"; the
   watchdog's code changing restarts the watchdog; each runner prompt starts with charter.md.
2. **The check that changed files still parse can never stall a runner.** *(S · bug)* Found by the pr-watch-dev session (2026-10-08): the
   bug runner's ship of 3cf1224 hung at 2026-10-07 22:08 in the parse check of tests/test_pages.py (677 KB passed on
   stdin by spawnSync, runner/ts/shipworld.mjs `parse`). Python waited on stdin while node held the pipe, both idle,
   so the bug lane shipped nothing for hours and the runners' restart waited behind it. The same check by hand
   passes in 0.1 s, so the stall is rare. Fix: write the text to a temp file and parse that file (Python reads the
   path, `bash -n <file>`), with a 60 s timeout on each spawnSync. A timeout is not a syntax error: check that file
   once more, and on a second timeout stop the ship with "the parse check timed out on <file>" in queue.log, with
   no fix session. Tests: a parser that sleeps past the timeout ends the check with that line; a 700 KB file parses.
3. **A build that changes the look matches its accepted mockup before it commits.** *(S · behaviour)* The maintainer
   (2026-10-08): "the styles don't match ... are you using a different style for the mockup? I like the mockup style
   it's cleaner, more modern". The My PRs header shipped with the app's older parts (the big switch, flat green,
   full-strength glow, words wrapping) instead of the accepted mockup's values. runner/prompt.md: an item that names a
   mockup or an accepted picture copies that mockup's CSS values (its extra.css) and maps them onto theme tokens only
   where a token has the same value. Before the commit, the builder shoots the built part at the mockup's width
   (pictures/shoot.py), puts it next to the mockup in one picture, looks, and fixes every difference; that picture
   goes in the commit. The review subagent gets both pictures and fails a visible difference. Tests: the prompt names
   the step; an item with a mockup path and no side-by-side picture in its commit is refused by ship.py.
   Confirmed: "yes" (2026-10-08).
4. **A change to work.md, specs or notes on the tools' main does not restart a build's check.** *(S · behaviour)*
   Found by the pr-watch-dev session (2026-10-08): "Release notes are written to the writing-std skill" passed its
   check five times from 02:03 to 02:17, because each queue or spec commit on main made the tools runner rebase and
   check again. Fix: when the commits main gained touch only work.md, specs/, notes/, mockups/ or runner/charter.md,
   the runner rebases and merges without a new check; any other file checks again, as now. Tests: a work.md-only
   commit on main merges at once; a runner/ change checks again.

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
- **A tools runner builds this queue by itself.** *(L · behaviour)* 0b969bd, a3c8849: tmux pr-watch-tools-runner
  (runner/tools-runner.sh, LANE=tools) builds work.md's first item in ~/Workspace/pr-watch-tools.wt/runner on a
  tools/<slug> branch, checks it itself (devboard/check.sh), one fix session, rebases on a main that moved, merges
  fast-forward, writes the Done line, restarts the runners when runner files changed; parks under "Waiting for the
  maintainer". runner/common.sh holds what the runners share. The board: "tools runner" on the states line, its own
  settings line, "built by the tools runner", "devboard updated to <v>" once after it reloads itself. Built by hand,
  the last one so.
- **The board names its session pr-watch-dev when it starts.** *(S · feature)* 3e15468: A second after an interactive
  session starts in ~/Workspace/pr-watch or pr-watch-tools, the dev board runs /rename pr-watch-dev, so messages from
  other sessions find it by name (devboard 1.7.0, hooks/sessionname.ts). It reads Claude Code's own session records
  (~/.claude/sessions), counts only sessions whose process still runs, and takes the first free name: a second session
  there becomes pr-watch-dev-2, a third pr-watch-dev-3. A session already named so (a reload, a resume) or named by hand
  keeps its name. The maintainer sees "Session renamed to: pr-watch-dev" in the transcript; the board reloads by itself,
  and the reload names the sessions open now, except one named by hand. Tests cover the free name, the kept names, a
  crashed session's record, a service repo and a claude -p session; the slow toasts test now has 10 s.
- **No Close button: the pane's own ✕ closes it.** *(S · polish)* c68a072: The dev board's top line has no Close button
  any more, only Pause or Resume (the maintainer, 2026-10-07: "there's already an x there, why do we need close"); the
  pane's own ✕ or Escape closes it. The close hook now does what Close did: the 5 s reads and the motion stop, and no
  list is selected when the board opens again; with a list selected, the first ✕ or Escape lets it go. That choice is
  one plain function, closes() in hooks/state.ts, with its own test; the pane tests close the board through a small test
  plugin, since a test cannot press the ✕. The Suite log pane keeps its Close for now. Devboard 1.7.1; the board reloads
  by itself.
- **queue-add refuses what queue-insert cannot read; a failed insert is never silent.** *(S · bug)* 9019c46:
  queue-add.py now refuses an item file the runner's apply cannot read (a number before its bold title, no bold title
  first, no closing **) and says why; queue-insert.py and queue-remove.py say why in one plain line instead of a
  traceback. The runner applies its inbox with the new runner/inbox-apply.py (shared insert and remove in
  runner/queuefile.py): a file not applied moves to inbox/done/<name>.failed and leaves one queue.log line (" not
  queued: 18-card-top.item: <why>", " not dropped: ..."), one bad file never blocks the rest, and a removal and an item
  written within 10 minutes of each other go both or neither, so a failed rewrite no longer drops the item it replaced.
  The dev board (1.7.2) shows each such line of the last day as a red toast and notification, and /progress lists them.
  The board reloads by itself; the runners' apply is live at the runners' restart.
- **Stop and Start: a clean end of everything, beside Pause.** *(M · behaviour)* d6559c4: The dev board's top line is
  now [ Pause ] [ Stop ]. Stop asks "Stop now", "After the current items" or "Cancel" and runs run-queue.sh stop-all
  now|after (runner/stop.sh), which writes state/STOPPED and ends everything from its own tmux session, pr-watch-stop.
  Stop now: no Claude session and no push starts any more; a push or release under way, or a tools merge with its Done
  line, finishes first; then every loop ends (the three runners, the tests job and its suite, the errors loop, the
  health loop, the watchdog), and every runner session with it, not kept for a resume. After the current items: each
  loop finishes its item and ends by itself, then the same. The inbox items a killed build had taken are pushed, and
  what a build left uncommitted goes on a branch stopped/<folder>-<time>, so the next build starts clean. You see an
  amber "Stopped by you at HH:MM" card (never red, no toast, no Stuck row) and [ Start ], which runs run-queue.sh start:
  the stop ends, a Pause with it, and everything starts again; interrupted items build again from scratch. While it
  stops, the card says what it waits for, and the top line shows Pause, Stop and Start. Only a "claude -p" whose pid a
  runner wrote is ended: your own sessions are never touched. Devboard 1.8.0 (the board reloads by itself); the runner
  side is live at the runners' restart.
- **The board reads the runner's state in TypeScript; /progress becomes a board command.** *(L · feature)* 81df840: The
  dev board no longer runs board/progress.py every 5 s: the readers moved into the board as TypeScript,
  devboard/hooks/reader/ (a file per part: the runners' lines and processes, the item in flight, the lists, releases,
  usage, sessions and their cost, the tests job, the tools, the stop, the errors, Stuck, which "default", the suite
  log), typed by hooks/model.ts and read in the session through one Io made from $ (ps, git, tmux, lsof and tail as
  before; usage.py, still Python, at most once a minute; long transcripts read on from where the last read stopped; a
  queue.log past 4 MiB read from its end; caches written whole). You see the same board; a read of a copy of the live
  state gave the same JSON and the same /progress lines as the old progress.py. /progress is now a board command: those
  lines in the transcript with no Claude turn (--peek, --all, --since as before); where the board does not run,
  /progress goes on to the progress skill. board/progress.py is a few lines that hand the skill's call to
  devboard/progress.mjs, the same read by node; the other board/*.py files are gone, their tests ported to
  devboard/tests/reader-*.test.ts on a made-up world. failed-tests.py's and errorstore.py's reading now has a TypeScript
  twin in the board (noted on both sides) until the runner is TypeScript. Devboard 1.9.0: the board reloads by itself;
  the runners never used board/, so their restart after the merge changes nothing. What waits: the progress skill
  (pr-watch's .claude/skills/progress) can say "type /progress" instead of calling board/progress.py, whenever you want.
- **The runner in TypeScript, in steps.** *(XL · behaviour)* d873d18: Step 1 of 8: the runner has a home for its
  TypeScript. runner/ts/ holds the parts (a pure .ts file each, run by node with no build step, through
  runner/ts/cli.mjs), and run-queue.sh calls them with ts (runner/ts.sh). ts uses the first node that can run .ts files
  (22.18 or newer): on PATH, else Homebrew's, else nvm's newest. board/progress.py now finds node the same way. When
  there is no such node, or a part fails, ts writes one queue.log line and does not repeat it while the problem stays
  the same. The first part moved: the tests job's tests-job.json, which an embedded Python script used to write, is now
  written by runner/ts/testsjob.ts. A side-by-side run gave the same file. Its fields are described once, in
  devboard/hooks/statefiles.ts, and the board's reader reads the file with the same types. You see the same board.
  devboard/check.sh runs a fifth check, runner: node's own tests for runner/ts/ (the plugin's tests cannot import from
  outside devboard/). The other seven steps are in specs/runner-typescript.md and are queued in work.md as steps 2 to 8,
  pinned in order. Devboard 1.9.1 (the board reloads by itself); the runner side goes live when the runners restart.
- **The runner in TypeScript, step 2: the tests job's bug items.** *(M · behaviour)* 72e24ea: queue_bugs and
  queue_flakes moved to TypeScript: runner/ts/bugitems.ts decides, runner/ts/world.mjs reads and writes (WORK.md and the
  inbox, queue-add.py, queue.log, tests-job.json, flaky.log), and run-queue.sh calls ts queue-bugs and ts queue-flakes;
  ts now hands each part the runner's folders (T, S, LOG, TAG, DEV, REPO). The failed tests are read the board's way
  (reader/failedtests.ts, new failedLines: the lines failed-tests.py prints; a name with a letter outside ASCII now
  reads too). The old bash and the new part, run side by side on the same log, gave the same items, queue.log, flaky.log
  and tests-job.json. Two small changes: a title wrapped onto two lines in WORK.md counts as queued, and a test is
  marked queued only when queue-add.py took it; the board no longer counts a refused item as queued.
  runner/failed-tests.py stays for named, suite and ship's park (steps 3 and 6). You see the same board. Devboard 1.9.2
  (the board reloads by itself); the runner side is live at the runners' restart.
- **The runner in TypeScript, step 3: the tests job.** *(M · behaviour)* d5bc950: The tests job now runs in node:
  run-queue.sh's tests_job calls ts tests-job, which runs until Stop. runner/ts/testsloop.ts picks each new release tag,
  runner/ts/suite.ts runs the full suite and reruns the failed tests alone, and runner/ts/testsworld.mjs does git,
  tests/run.sh, the clocks and the switches. slept still asks Python's two clocks, because node's own clocks count sleep
  too. The old bash and the new part, run side by side on the same fake releases, gave the same queue.log, items,
  flaky.log and tests/run.sh calls, so you see the same board. A few small changes: tests/run.sh no longer gets the
  runner's folders; when node fails or is missing, that is said once and tried again every 2 min; a tag is marked tested
  as soon as its suite ends, so a later step that fails never runs the suite again; a release that cannot be checked out
  is said in queue.log and counts as failed (the bash ended the job there). The suite's unused quick mode is gone, with
  runner/quick-modules.py. runner/failed-tests.py stays for ship's park (step 6). The board's newest-tag reading is now
  one shared function. Devboard 1.9.3 (the board reloads by itself); the runner side is live at the runners' restart.
- **The runner in TypeScript, step 4: one Claude session and its waits.** *(L · behaviour)* afac90b: runner/common.sh's
  session, ready, limited, offline, nap and hold now run in node: runner/ts/session.ts runs one claude -p session (the
  lane's model, effort and workflows, the resume after a network drop or a Pause, at most 6 times, its queue.log lines),
  runner/ts/waits.ts waits for Pause, Stop now and the health check and naps, runner/ts/hold.ts takes the ship and land
  locks; the real reads and writes are in sessionworld.mjs, waitsworld.mjs and lockworld.mjs. The bash keeps the names:
  session still sets RESULT and LAST_OUT, and now CUT, which limited and offline read. claude and live.py still run side
  by side with claude's pid in <answer>.pid, so Pause, Stop and the board's Watch find a session as before, and
  live.py's errors still show on the tmux pane; the tests job's nap is the same nap. No node before a session, a ready
  or a hold is said once and tried again every 2 min (a session that started is never run again; a ready whose STOP came
  ends); nap then waits the same way in bash. ts now says each part's trouble once until that part runs well, so a nap
  between two failed tries no longer says it again; common.sh sources ts.sh, so the tools runner has ts too. You see the
  same board and the same queue.log lines; stopping_now stays in bash for stop.sh until step 8. Live at the runners'
  restart.
- **The runner in TypeScript, step 5: the errors loop and the groom session.** *(M · behaviour)* b964112: The errors
  loop and the weekly groom session now run in node: run-queue.sh's errors_loop calls ts errors-loop
  (runner/ts/errorsloop.ts, with errorwatch.py and the session in runner/ts/errorsworld.mjs) and groom_week calls ts
  groom-week (runner/ts/groom.ts, with state/.groomed, groom.py and the work.md commit in runner/ts/groomworld.mjs);
  both run their triage or groom session in node itself. The prompts are the bash ones word for word, and the queue.log
  lines, Stop, Pause, the health check, the records given back and settled are as before, so you see the same board and
  the same "errors: " and "groom: " lines. A few small changes: the groom now waits 7 full days between runs (the bash's
  find let it run after 6); runner/groom.py is executable, as the groom prompt runs it directly; the tests job and the
  errors loop share one bash loop (until_stop) and one wait for Stop; a node that fails or is missing is said once, the
  errors loop tries again every 2 min and gets back what it was triaging, the groom tries again at the runner's next
  pass. A change to runner/ts/ reaches the errors loop and the tests job at their next Stop and Start, not at restart
  (step 8). Live at the runners' restart.
- **The runner in TypeScript, step 6: shipping.** *(L · behaviour)* e54d9d2: The shipping runs in node now: the parse
  check, the fix session, park, the push with its replay over a main that moved, the release, the fix folder and the
  rebase session (ts ship, park, push, replay and fix-tree; runner/ts/ship.ts, syntax.ts, push.ts, release.ts,
  rebase.ts, park.ts, the real git and files in shipworld.mjs). Each answers in a file that run-queue.sh reads; the
  retry when node fails is common.sh's answered, shared with session, and a wrong call is no longer tried again. A
  session that started is never run twice: a ship stops for the doctor, the loop's replay parks the next item. The ship
  lock now holds node's own pid, so a node that dies lets go. The loop's move onto a fixed item uses the same replay, so
  the merge drivers are named once. A park now names the files that do not parse, and park.py works again (since 12c8ffa
  every park failed on a missing title). runner/failed-tests.py is gone. The fix and park folders are checked out by
  force. The maintainer sees the same queue.log lines, except "the check again in 30 min" and "log" where they said "the
  suite". Live at the runners' restart; the board reloads by itself (devboard 1.9.4, a comment only).
- **The runner in TypeScript, step 7: the build loops.** *(L · behaviour)* dab3d58: The feature and bug runners' loop
  and the tools runner now run in node: run-queue.sh's loop calls ts build-loop (runner/ts/buildloop.ts; the inbox, the
  first item and the save in runner/ts/inbox.ts; git, the Python and the sessions in runner/ts/buildworld.mjs), and
  runner/tools-runner.sh is a few lines that call ts tools-loop (runner/ts/toolsloop.ts; the check, the merge and the
  park in runner/ts/toolsland.ts; the real world in runner/ts/toolsworld.mjs). What both loops do alike at each pass is
  runner/ts/pass.ts, and common.sh's run_loop runs each. The prompts and the queue.log lines are the bash ones, word for
  word, so you see the same board. The item being shipped ships beside the next build in a node of its own, as bash's (
  ship ) &. Node failing before a loop begins is said once and tried again every 2 min (its STOP ends that wait); after
  it began, the loop waits for the item being shipped, keeps the queue change, and the runner stops, said ("stopping:
  the loop failed in node"), so a half-built item never builds twice. A few small changes: the queue change a pass took
  (the inbox, the order) is no longer lost after a usage-limit or network retry, a Stop while paused, or an empty queue;
  the feature runner no longer clears the bug runner's .bugs-idle; a WORK.md title wrapped onto two lines or with a * in
  it reads whole; the 30 s between items is a nap that STOP ends; ts hands each part its STOP file; the board's reader
  and statefiles.ts count as runner files for the tools runner's restart. common.sh's ready, hold, let_go and quiet_git
  and run-queue.sh's replay and first_item, which nothing called any more, are gone. Live at the runners' restart.
- **The runner in TypeScript, step 8: the watchdog, Stop and Start, the commands.** *(L · behaviour)* 9259d9c: The last
  of the runner's bash moved to node: run-queue.sh and runner/tools-runner.sh are now a few lines that hand their
  arguments to runner/ts/cli.mjs (runner/ts.sh's run_node; bash stays node's parent, so the board still finds
  run-queue.sh <command> in ps), and runner/common.sh and runner/stop.sh are gone. run-queue.sh's commands are
  runner/ts/commands.mjs: start, stop, pause, resume, status and the loops turned off (control.ts), the restart
  (restart.ts), Stop and Start (stop.ts), the watchdog with its doctor and its look at the tools runner (watchdog.ts),
  the fix session by hand (fix.ts); the parts alone stay for a hand run (parts.mjs, now with tools-watch). The runner
  finds its folders itself, from where it is, $HOME and the lane. You see the same board, the same tmux sessions and the
  same queue.log lines, word for word; the doctor's prompt now says the commands run in node. A few small changes: with
  no node a command says so in queue.log and does not run (the bash's 2 min retries are gone: node runs the whole
  runner); node failing says its error in one line, a loop's as "stopping: the loop failed in node (<error>)" so the
  watchdog's doctor looks, also when it does not load. Live at the runners' restart; the tests job and the errors loop
  take the new code at the next Stop and Start; the board reloads by itself (devboard 1.9.5, comments only).
- **The usage gate keeps the week on pace: a build waits while the week is ahead of the calendar.** *(M · behaviour)*
  4fa9e78: usage/usage.py --gate now lets a build start only while the week used is at or under the pace line plus
  gate.json's points (0 by default), never pauses in the last 12 h before the weekly reset, and drops the old "no pause
  from 100 - points %" rule, so a high week mid-week still waits. A refill (the week's % falls to under half with the
  same reset time) is kept in state/usage-refill.json and the pace line starts again from it; the estimates and the
  calibration count from it too. The pause's words, usage.py's line, /progress and the board's Gate row say "on pace" or
  "2 % ahead · on pace again about Thu 14:20", and "no pause from Sun 20:00"; the week's bar loses its off stretch and
  is red only while builds wait. The gate is live once merged (the runners call usage.py at each build); the board
  reloads by itself (devboard 1.10.0). It waits for the maintainer to turn the gate on in the Gate box (it is off in
  gate.json), its points at 0 for the plain pace line.
- **The groom runs once a day, not once a week.** *(S · behaviour)* ccb6395: The feature runner's groom session now runs
  once a day: 24 h between two sessions, not 7 days (runner/ts/groom.ts: DAY, groomDay; the hand part is now `node
  runner/ts/cli.mjs groom-day`, its test devboard/tests/test_groomday.py). Every word that said weekly now says daily:
  the session's task ("Once a day the pr-watch queue runner grooms its lists"), its queue.log line ("groom: the daily
  look for what shipped or is there twice"), its work.md commit ("work.md: the daily groom dropped what shipped or was
  there twice"), groom.py's help, the board's Waiting on the side ("no daily look yet"), the End question ("The daily
  groom ends; what it dropped stays, the rest waits for tomorrow.") and /progress ("The daily groom asks you about: …");
  README.md and specs follow. Tests: a groom 23 h ago does not run again, one 25 h ago does, in node and through the
  real part; the /progress groom line has its own test. Board 1.10.1. The new 24 h is live at the runners' restart; the
  board reloads by itself.
- **A rebase never stops a runner: no test runs in it, and a park finds its item by the title it started with.** *(S ·
  bug)* 6145a48: The rebase session now checks only that the files it resolved parse and runs no tests (the tests job
  tests each release), and it names the bug runner's own fix folder. A park looks the item up by the title its build
  started with (the "start:" line), then by the build's subject; when the runner parks a build and finds its item
  neither way, it parks it under that title in Waiting for the maintainer, nothing leaves the queue, and the runner goes
  on. A park by hand with no title still fails when nothing matches. Not changed: a clash found at the push itself still
  stops the runner (rebase by hand). Live at the runners' restart.
- **A runner session never puts anything on the maintainer's screen.** *(S · bug)* 6756a8a: Every runner session (build,
  fix, rebase, triage, doctor, groom) now gets one rule after its task (runner/ts/screen.ts): no window, no app, no
  open, no osascript that shows anything, no NSApplication or NSWindow; pictures and page checks only through PR Watch's
  tests/browser.py or pictures/shoot.py (mock.py and panel-states.py only with --no-open); a check that needs another
  engine becomes a note for the maintainer; temporary files never in /tmp. A guard, runner/screenguard.py, given to each
  session as a PreToolUse hook with --settings, refuses a Bash or Monitor command that names NSWindow or NSApplication,
  or runs open or osascript, and tells the session what to do instead; tests/browser.py, "--state open", commit messages
  and PR Watch's fake osascript file go through. The maintainer sees nothing new; a session's window simply no longer
  appears. Not caught by the guard: a Swift file written with the Write tool and then compiled (the rule still forbids
  it). Live at the runners' restart.
- **The groom's questions leave once their item is gone.** *(S · bug)* 7a9b07f: The dev board's Groom row and /progress
  now show a groom question only while its item is still in a list: the Queue, the Bugs, Waiting, the inboxes, the
  tools' queue or its Waiting (devboard/hooks/reader/asks.ts, used by reader/queue.ts). A question about an item dropped
  by hand, like inbox/bugs 11 and 15 on 2026-10-07, is not shown; with none left the row says what the groom dropped and
  when. Items are found by their bold title, with or without their tag right after it, as the groom finds them. When
  WORK.md or work.md cannot be read, every question stays. The next groom still starts state/groom.json afresh (now
  tested). Board 1.10.2; the board reloads by itself. Seen while building: the board's Queue and Bugs cards list only
  items tagged right after their title, so 7 of today's 11 Bugs are missing there; a separate fix.
- **Queue changes from the inbox reach main at once, never only in a build's base.** *(S · bug)* c1bf447: Each pass's
  queue change (the inbox's new items and removals, the list's order) is now pushed to main alone before its build
  starts, under the ship lock and replayed over main when main moved, so a build that fails, parks or is cut by the
  usage limit takes no queue change with it. inbox-apply.py leaves the files it applied in the inbox; the runner moves
  them to inbox/done only once the change is on main (one that queue-add.py moved down a place meanwhile is found by the
  rest of its name), and a push that cannot happen stops the runner with the files kept. When an item is being shipped,
  the pass first waits for that ship to end (its push and release, about a minute; longer if its parse check needs a fix
  session), because the change replayed over a main without that item clashes on WORK.md's renumbered list: a pass with
  a queue change no longer builds beside the ship before it. queue.log says " pushed the queue change to main: <sha>".
  Live at the runners' restart.
- **/progress is laid out in named sections, one line per thing.** *(S · polish)* 021c66a: /progress now answers in the
  look the maintainer accepted (specs/progress-format.txt): the header with the time; "Released today: N (first to
  last)" with the last three in columns, newest first; Running now, a row each for Build, Tests, Tools and Bugs (a stop
  or a pause first), the label in a fixed column and a second indented line only when needed; Needs your answer,
  numbered: the groom's asks ("Drop bug "…"? Fixed in 37281a8.") and every parked item of WORK.md and work.md with its
  own question; Usage in one line, the gate on a second when both do not fit in 100 columns. A section with nothing in
  it is left out, and titles are cut with "…". Released now counts today's releases (--since and --all count from their
  time); the board still marks as new what came since the last look. progress.py prints the same through progress.mjs.
  Board 1.11.0: the board reloads by itself, no runner restart needed. Waits: the progress skill's SKILL.md in pr-watch
  (local, not in git) still looks for "the runner is NOT running", which /progress no longer says; it should look for
  "stopped since" or "not running".
- **The dev board's words follow the writing standard.** *(M · polish)* a49061b: Every text the dev board draws or
  prints now follows specs/writing-std.md: a stopped or stopping runner says what to do ("Start it again with
  run-queue.sh start.", "Press Start to go on."), one wording for starting a runner on the cards, the status line and
  /progress, active lines ("The usage gate pauses builds"), no arrow joining ideas, no stale progress.py on the cards
  ("Not read yet."), and board/progress.py's no-node error says how to fix it. No line got longer where the board would
  cut it. A new test (devboard/tests/writing.test.ts, tests/sentences.ts) runs the standard's sentence check, no
  sentence over 25 words, on everything the board draws in every test state (60 to 1000 columns), its toasts, status
  line, questions and /progress. The board reloads by itself (devboard 1.11.1); nothing waits for the runners' restart.
  Before → after: - Runner stopped banner: "Nothing builds until run-queue.sh start." → "Start it again with
  run-queue.sh start." - Stopping banner: "Nothing new starts until run-queue.sh start." (cut at 80 columns) → "Then
  start it with run-queue.sh start." - Gate banner: "Builds are paused by the usage gate until about …" → "The usage
  gate pauses builds until about …" - Stopped by you banner: "Nothing runs until Start." → "Press Start to go on." - Bug
  runner and Tests job cards with nothing read: "progress.py says nothing of it yet" → "Not read yet." - Bug runner
  stopped: "run-queue.sh start starts it again." → "Start it again with run-queue.sh start." - Tests job not running:
  "run-queue.sh start starts it." → "Start it with run-queue.sh start." - Bug runner waiting: "No bug in its list. It
  looks at main every 5 min." → "No bug queued. It looks at main every 5 min." - Tests job failed: "1 failed → 1 bug
  item queued" → "1 failed · 1 bug item queued" - Usage with no numbers: "usage.py gave nothing" → "usage.py gave no
  numbers yet." - Session settings: "bug runner its builds, fixes, rebases run on" → "bug runner builds, fixes, rebases
  run on"; "tools runner work.md: its builds, fixes run on" → "tools runner builds, fixes run on" - Read error: "could
  not read the runners' state: …" → "Could not read the runners' state: …" - Toast: "Tests failed on v1.72.3: test_x → 1
  bug item queued" → "Tests failed on v1.72.3: test_x · 1 bug item queued" - Stop question: "Stop everything the dev
  flow runs? Stop now: every runner session ends; a push or release under way finishes first. After the current items:
  each loop finishes its item first. Your own sessions stay." → "Stop everything the development flow runs? Stop now:
  every runner session ends, but a push or release under way finishes first. After the current items: everything that
  runs finishes its item first. Your own sessions stay." - Status line: "■ stopped by you at 18:03 · Start starts it all
  again" → "■ stopped by you at 18:03 · press Start to go on" - /progress: "(run-queue.sh start starts it)" → "(start it
  with run-queue.sh start)" (Build, Tests, Bugs, the watchdog); "Start (run-queue.sh start) starts it all again; …" →
  "press Start (or run-queue.sh start) to go on; …"; "/progress --since takes a time as 2026-10-07T08:00; nothing read."
  → "Nothing read. Give --since a time like 2026-10-07T08:00."; its description "How the runners do, in plain lines:
  released, shipped, built, tests, usage" → "How the runners do: released, running now, what needs your answer, usage" -
  board/progress.py: "progress.py: no node that runs TypeScript (22.18 or newer); the read runs in node now
  (devboard/progress.mjs)" → "progress.py: no node 22.18 or newer found. Install one (brew install node), then run
  progress.py again." Kept as they are: the queue.log lines the board shows (other scripts read them word for word); "No
  Claude session starts until Resume." and "Goes on when the health check is green." (more words would be cut at 80
  columns); /progress's "in its list" (its approved layout); the card titles in capitals (a look, not words); "workflows
  off" (a switch shows its state, as the gate's [on] does); the "Could not …" toasts (their error says what failed).
- **Release notes are written to the writing-std skill.** *(S · docs)* 4ba7c87: Build sessions now write each CHANGELOG
  section to the writing-std skill of the build they ship (runner/prompt.md step 5): the first bullet says what changes
  for the user, or "Nothing changes for you" for a test-only or internal fix, with commands, settings, files and
  versions exact, in backticks. ship.py runs the build's own skills/writing-std/check.py on the section
  (runner/writingcheck.py) and refuses it while a sentence is over 25 words, writing nothing and naming the line; an
  untagged bullet is still refused, both named at once; a missing or crashing check.py is refused and named as such;
  past sections are not checked. Live at the next build session after the merge (prompt.md and ship.py are read at each
  build, no restart). What waits: the pr-watch-dev session adds one line to the note at the top of PR Watch's
  CHANGELOG.md, each entry is written to the writing-std skill.
