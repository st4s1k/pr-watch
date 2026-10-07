# pr-watch-tools

Tools for building pr-watch from a Claude session opened in ~/Workspace/pr-watch. Not part of the product (they
name this Mac's paths), so they live outside the repo.

Layout:
- `run-queue.sh` at the top: the one entry the hooks and skills call (the queue runner, below).
- `runner/`: the helpers run-queue.sh calls (queue-*, park, rebase-resolve, changelog-merge, live,
  health, errorwatch and errorstore), `common.sh` (what the runners share: `say`, `run_loop`, `session`, `limited`,
  `offline`, `nap`; the loops, the session and the nap run by their parts in `ts/`; sourced by run-queue.sh and the
  tools runner), `ship.py` (build sessions run it), `prompt.md` (the build sessions' prompt) and `paths.py` (where
  every Python part finds the folders and the files they share; run-queue.sh has the same at its top: `T`, `S`); the
  tools runner: `tools-runner.sh` (a few lines: its loop runs in node, `ts/toolsloop.ts`), `prompt-tools.md` (its
  build sessions' prompt) and `tools-work.py` (work.md's first item, an item under Done or parked);
  `tools-flight.py <stage>` (whoever builds a tools item says each stage: build, check, merge, live, done; `--by hand`);
  `groom.py` (the one order of every list, and the grooming: below); `settings.py [bugs]` (a runner's session settings,
  below); `stop.sh` (the dev board's Stop and Start, sourced by run-queue.sh: below); `ts.sh` and `ts/`: the runner's
  parts in TypeScript, by node (below).
- `work.md`: the tools' own queue (never through PR Watch's queue), built by the tools runner (below), in the dev
  board's Dev tools fold.
- `board/`: `progress.py` only, for the progress skill (it lives in pr-watch's `.claude/skills/progress` and calls
  this file): it hands its arguments to `devboard/progress.mjs`, the board's own read run by node. The readers that
  were here (progress.py and its parts, testsjob, boardstate, suitelog, defaultmodel) moved into the board on
  2026-10-07: `devboard/hooks/reader/` (below).
- `usage/`: `usage.py` (the usage hook, the get-usage skill, the dev board) and its data, `usage-*.json` (not in git).
- `hooks/`: `session-size-reminder.py`, a hook of the dev session.
- `state/`: what the runners, the watchdog and the readers write as they run (not in git): `queue.log`, `live.log`,
  `gate.json`, `health.json`, `tests-job.json`, `flaky.log`, `tools-flight.json`, `groom.json`, `sessions.json`, the switches (`PAUSED`, `STOPPED`, `STOP`, `STOP-bugs`, `STOP-tools`,
  `.test-later`, `gate-override`) and the marks and caches (`.shipped`, `.tested-tag`, `.watchdog-*`, `.progress-*`, `.tsc-updated`,
  `.restart-<tmux session>`, `.tools-idle`, `.queue-base`, …).
- `sessions/`, `inbox/`, `parked/`: each session's answer and logs, new queue items, parked items (not in git).
- `pictures/`: screenshots and mockups (shoot, mock, page-shots, panel-states); their output goes to `shots/` and
  `mockups/` at the top (not in git).
- `devboard/`: a Claude Code mod, `/devboard`: cards as in `specs/restyle-devboard-reference.png`: under its top line
  (Pause or Resume, and Stop; stopped by you, Start; no Close button, the pane's own ✕ or Escape closes it)
  the runners' session settings, a line each (the runner's sessions, the bug runner's, the tools runner's: model, effort, workflows, each
  a button that moves it on: the model through Claude Code's own list, /config's model row, "default" saying which
  model it is, "default (Opus 5.5)": the one the lane's latest session on the default ran on, else Claude Code's own
  setting, else "not known yet" (`hooks/reader/defaultmodel.ts`); the effort low to max; workflows on and off; written to
  `state/sessions.json`), the runner's
  banner, Stuck (what waits on nobody: a stop, a failed test, the doctors used up, a channel message to PR Watch's
  review side or this dev session unanswered for 5 min (messages to your own repo sessions are theirs), input typed into a PR Watch session and not sent; one green line when calm), In flight (the journey bar,
  the stages Build, Check, Push, Release, the build's cost against the usual one; its edge pulses green while the
  runner works, a Claude session of its own or a stage running, steady green with reduced motion; grey while it
  restarts, red only when it stopped; the bug runner's and the tools' In flight the same), Bugs in flight under it (the bug
  runner's item, a stage a line, its state; red stopped, amber not running), Tests job beside them (the full
  suite on each release: running with its minutes of the last full suite's, passed, or failed with the tests it
  queued as bug items; idle with its last result; amber when not running; Log on a failed run opens a pane of its own,
  "Suite log · vX.Y.Z", that takes the keyboard and closes on Escape: what failed first, each failed test or check
  with its first error lines, then the whole log, scrollable; `hooks/reader/suitelog.ts` reads it), Usage (the week's bar with the off stretch
  from 100 − points % and the pause mark only when it comes before it, and the gate: a switch [on]/[off] and the
  points' box, ▲ ▼, the arrow keys or typed digits; shown at once, written to state/gate.json after a run of presses, the
  latest last), Queue · Bugs (each list as its runner works it, its counts in its title, "1 building · 29 waiting";
  its first row the item being built: a spinner, its title in blue with a light along it, "building"; the rest
  numbered from 1), Released (with each item's cost) · Waiting (the inbox, flaky tests, parked items, the doctors and
  what the weekly groom asks you about), and at the very bottom, below Sessions and the log, the dev tools in one fold
  ("DEV TOOLS  building: <item> · 1 parked · 3 waiting [ Show ]", folded by default; "devboard updated to <v>" first
  after the board loaded a newer version, with one toast; open, their In flight beside their Queue: work.md's item
  being built, "built by the tools runner" or "by hand", from `state/tools-flight.json`, its size, kind and stage and
  its stages Build, Check (tests and the type check), Merge (into the live folder) and Live (the runners after their
  restart; the board reloads by itself), the last two held while they wait; and work.md's queue, that item first;
  never a branch). The states line under the top: the runner's, the bug runner's, the tools runner's and the watchdog's. Bars are one row of ━ with the marks on it. Clicks: every card and line has a hit
  layer over it (hooks/hit.tsx, a Client that draws nothing) and the background one under it; a click in Queue, Bugs,
  the dev tools' Queue or Released selects it (its edge blue; one at a time): then the wheel over it moves it a row a step and the arrow
  and page keys move it, never spilling into the pane; a click anywhere else or Escape lets it go; buttons and the
  gate lie over the hit layers,
  Watch on each In flight card (a card of its own: its runner's Claude session, what it runs on, the last 12 steps, read
  only; live.py keeps each session's steps in <answer>.live; wide, under the two top columns across the full width,
  both open side by side; narrow, under its In flight card), Errors under Notifications (PR Watch's error records the errors loop triaged, see The queue runner: folded to one
  line, "3 handled today · 1 in progress"; open, newest first, each "HH:MM  severity  message" and under it what the
  triage decided and where it is now, "→ bug queued: <title> · building", "→ network drop, nothing queued · done",
  "… · fixed in v1.88.1 · done"; × on each finished one, `errorwatch.py --clear <id>`, and Clear done,
  `--clear-done`), and Sessions (the runners' and your pr-watch sessions; the installed PR Watch's own reviews and channels are no development and stay off) and the log behind buttons. Two columns from 110 columns, each ending at its own height (no card stretches to the other's); narrower,
  a stage per line and a calm week in one line. Nothing moves with /config's reduced motion. One toast per session for
  a stop (either PR Watch runner), a failed test, a release, a tests job run that failed, an inbox file a runner could
  not apply (its queue.log line, the last day's) or a new Stuck row. Reads the runners' files itself every 5 s while
  open, every 30 s for the status line and the toasts (`hooks/reader/`, in the session: no Python process; usage.py
  at most once a minute). `/progress` says the same read in a few plain lines, with no Claude turn (only where the
  board runs; it remembers the time of the look, `state/.progress-seen`; `--peek`, `--all`, `--since <ISO>` as
  progress.py took them). Only in
  interactive sessions in ~/Workspace/pr-watch or pr-watch-tools; there it names its session pr-watch-dev as it
  starts (/rename, so other sessions' messages find it; pr-watch-dev-2 when another live session has that name; a name
  given by hand stays; `hooks/sessionname.ts`). Code (TypeScript, 1.9.4): `hooks/register.tsx`
  the hooks (reads, timers, the pane, what each button does), `hooks/input.ts` the pane's clicks, keys and gate box,
  `hooks/components/` one TSX component per part of the board, `hooks/ui/` the pieces they share (Line, Card, the hit
  layers), `hooks/model.ts` the read as a type, `hooks/statefiles.ts` the runner's state files as it writes them
  (shared with the runner's TypeScript, `runner/ts/`); `hooks/reader/` the read itself, a file per part (the runners'
  lines, their processes and builds, the item in flight, the lists, releases, usage, sessions and their cost, the
  tests job, the tools, the stop, the errors, Stuck, which "default", the suite log; `progress.ts` puts it together,
  `words.ts` says it for /progress), through one Io register.tsx makes from `$` (`reader/io.ts`); `progress.mjs` the
  same read by node (`--peek`, `--json`, `--since`, `--all`, `--log`, `--work`, `--tests-job`, `--gate`); a read
  given whole in the file `DEVBOARD_READ` names is drawn instead (the tests, preview.mjs); `tsc -p devboard` checks
  it. Try it: `claude --plugin-dir
  ~/Workspace/pr-watch-tools/devboard`; its checks in one: `devboard/check.sh` (its tests, `claude plugin test`:
  `tests/*.test.ts`, `tests/kit.tsx`, the reader's in `tests/reader-*.test.ts` on a made-up world, `tests/world.ts`;
  the type check, `tsc -p devboard --noEmit` with TypeScript 7; the plugin check; the Python and bash parts'
  `python3 -m unittest discover -s tests -p 'test_*.py'`; the runner's parts in TypeScript, `node --test
  runner/ts/tests/*.test.mjs`; name some to run only those). Before them, once
  a day and only online, it updates tsc to TypeScript's latest release (never mid-check; `state/.tsc-updated`); a
  failed type check names the TypeScript version; `preview.txt` shows it as text (`node
  preview.mjs <json> <columns>`, which draws it through `claude plugin test`). Spec: `specs/devboard.md`.
- `runner/queue-add.py <name> <item file>`: puts a new item in the inbox at the place the queue rule gives it, counted on the
  queue the runner sees at its next look (`--dry-run` prints the place only). An item file the runner's apply cannot
  read (a number before its bold title, no bold title first) is refused with why.
- `pictures/mock.py <folder>`: a mockup sheet from `<folder>/body.html` (+ `extra.css`) with the dashboard's real styles and
  icons, shot by headless Chrome at 144 dpi and opened (`--width`, `--height`, `--theme`, `--no-open`).

- `pictures/panel-states.py [--variant NAME=FILE.js] [--only 1,2] [--no-now] [--rows N] [--out DIR]`: the real menu-bar panel
  in every state of its top line as one sheet (sandbox + headless Chrome, no tokens); variants are JS files run on the
  page, one column each next to "Now". Run from a pr-watch folder.
- `pictures/page-shots.py <out> NAME=PATH[|JS] … [--width] [--height] [--clip x,y,w,h | #selector] [--open]`: screenshots of any
  page of the sandbox app after its first read, with optional JS run on it first.
- `runner/rebase-resolve.sh <worktree>`: finishes a stopped rebase whose conflicts are only docs pictures (main's kept); the
  runner calls it, and for any other clash `rebase_fix` (`runner/ts/rebase.ts`) starts one short session that settles it.
- `old/restart-on-rebase-stop.sh`: a one-shot guard (2026-10-02) that rebased a stopped item and restarted the runner;
  superseded by `rebase_fix` (`runner/ts/rebase.ts`).

Automate what repeats (the maintainer, 2026-10-02: "if your doing something multiple times, the same thing with
configurable variables, then it can be code instead of ai, saving the tokens"): a step done by hand twice becomes a
script here (or a pr-watch command, when it runs inside a review pass).

Rules: check `usage/usage.py` before each build; builds wait while the week's use runs more than 15 % ahead of the
calendar, and never from 95 % of the week (`usage/usage.py --gate`, its numbers in `state/gate.json`; the maintainer, 2026-10-04:
"make it 5% ahead ... if we are at 95+% no need to stop, just squeeze it all"; it replaced 15 %, which replaced a
4 %-a-day cap on 2026-09-28); report
each build's cost when it ships; a new Claude session every 2–3 queue items (long sessions cost more per reply).

## The queue runner

`run-queue.sh start` works through WORK.md's queue in tmux (`tmux attach -t pr-watch-queue`), one item at a time:
the usage gate; a fresh headless session builds and commits the first item in ../pr-watch-dev (prompt:
`runner/prompt.md`) and ends with `READY <sha>`; the script (no tokens) checks that the item's changed Python and
shell scripts parse (`syntax_check`, `runner/ts/syntax.ts`, from git, seconds), pushes and releases (minor with an **Added**, else patch):
shipping never waits for tests. The tests job (tmux `pr-watch-tests`, started by `start`; the maintainer, 2026-10-06:
"tests can be a separate parallel job on the release tag or something, and you can add bugfixes to the queue later")
runs the full suite on each new release tag in ../pr-watch-test, one at a time (a newer tag waits; the tags in between
are covered by it), reruns failed tests alone, puts flakes in `state/flaky.log` and queues each real failure as an S · bug
item ("<test> fails on vX.Y.Z", at most 8 per run; `runner/ts/bugitems.ts`). Its state, for the devboard:
`state/tests-job.json` (written by `runner/ts/testsjob.ts`); the last tag tested: `state/.tested-tag`; `stop-tests`
ends it. While `state/.test-later` exists the build prompt says to write tests and run none.
The runner moves to TypeScript one part at a time while it runs (`specs/runner-typescript.md`). A part that moved is a
command of `runner/ts/cli.mjs` (node reads and writes the files, the part itself is a pure `.ts` file beside it), and
the bash that called it calls `ts <command>` (`runner/ts.sh`: the first node that runs `.ts` files, 22.18 or newer, on
PATH, else Homebrew's, else nvm's newest; board/progress.py finds node the same way). No node, or a part that fails,
says so in one queue.log line, not again while that part's trouble stays the same. The state files it writes are
described once, in `devboard/hooks/statefiles.ts`: the board's reader reads them with the same types. Moved so far:
`tests_state` (`ts tests-state`, tests-job.json); `queue_bugs` and `queue_flakes` (`ts queue-bugs`, `ts queue-flakes`: the failed
tests read as the board reads them, `devboard/hooks/reader/failedtests.ts`; the files and queue-add.py in
`runner/ts/world.mjs`; ts hands the part the runner's folders, T, S, LOG, TAG, DEV, REPO and TEST); the tests job
itself, `tests_job` with `suite`, `named` and `slept` (`ts tests-job`: the loop in `runner/ts/testsloop.ts`, the
suite and its rerun alone in `runner/ts/suite.ts`, git, tests/run.sh and the clocks in `runner/ts/testsworld.mjs`;
tests/run.sh never sees those folders; a node that fails or is not there is said once and tried again every 2 min);
one Claude session and its waits, common.sh's `session`, `ready`, `limited`, `offline`, `nap` and `hold` (`ts session`,
`ts ready`, `ts nap`, `ts hold`: `runner/ts/session.ts`, `runner/ts/waits.ts`, `runner/ts/hold.ts`; claude, live.py,
the settings and the cost in `runner/ts/sessionworld.mjs`, the health check and the clock in
`runner/ts/waitsworld.mjs`, the lock folders in `runner/ts/lockworld.mjs`; ts hands them the lane, LANE, and the lock the runner holds, HELD). `session` still sets
RESULT and LAST_OUT, and now CUT (limited, offline or both), which `limited` and `offline` read; claude and live.py run
side by side under node, claude's pid in `<answer>.pid` as before. A node that fails or is not there before a
session, a `ready` or a `hold` is said once and tried again every 2 min (a `ready` whose STOP came ends); `nap` then
waits the same way in bash. The errors loop, `errors_loop` with `triage_prompt` (`ts errors-loop`:
`runner/ts/errorsloop.ts`, errorwatch.py and the session in `runner/ts/errorsworld.mjs`), and the weekly groom session,
`groom_week` with `groom_prompt` (`ts groom-week`: `runner/ts/groom.ts`, `state/.groomed`, groom.py and the commit of
work.md in `runner/ts/groomworld.mjs`): node runs their sessions itself. A node that fails or is not there: the errors
loop tries again every 2 min (what it was triaging comes again); the groom runs inside the build loop (below). The shipping,
`syntax_check`, `push_only`, `release_cut`, `ship`, `park`, `fix_tree` and `rebase_fix` (`ts ship`, `ts park`, `ts push`,
`ts replay`, `ts fix-tree`: `runner/ts/ship.ts`, `syntax.ts`, `push.ts`, `release.ts`, `rebase.ts` and `park.ts`; git,
the merge drivers, the parsers, park.py, bin/release.sh and the ship lock in `runner/ts/shipworld.mjs`; ts hands them W,
FIX and SHIPPED): each writes its answer in a file the bash reads (`answer`, run-queue.sh), and node runs the fix and
rebase sessions itself; while one runs that file names it, so node failing then runs no session twice (a ship stops
the runner for the watchdog's doctor; the loop's replay parks the next item). The ship lock's pid is node's own, so a node that died lets go. The loop's move of the next item
onto a fixed one is `ts replay` too: the merge drivers are named once, in node. A node that fails or is not there is
said once and tried again every 2 min (a wrong call is not, nor now a wrong `session`: common.sh's `answered`). A park for a check still failing names the files that do
not parse (runner/failed-tests.py, which read a suite log and so named none, is gone).
The build loops, run-queue.sh's `loop` with `apply_inbox`, `next_item` and `save_queue` (`ts build-loop`:
`runner/ts/buildloop.ts`, the inbox, the first item and the save in `runner/ts/inbox.ts`, git, inbox-apply.py,
groom.py, the gate, the build session, the replay and the park in `runner/ts/buildworld.mjs`), and the tools runner
(`ts tools-loop`: `runner/ts/toolsloop.ts`, the check, the merge and the park in `runner/ts/toolsland.ts`, git,
tools-work.py, tools-flight.py, check.sh and the land lock in `runner/ts/toolsworld.mjs`): common.sh's `run_loop`
runs each. Node failing before the loop began is said once and tried again every 2 min (its STOP ends that wait);
after, the runner stops, said ("stopping: the loop failed in node"), so a half-built item never builds twice. The
item being shipped ships beside the next build in a node of its own (`ts ship`'s part, as bash's `( ship ) &`); the
weekly groom runs in the loop (`ts groom-week` by hand); `save_queue` stays for Stop's end (`ts save-queue`). The
queue change a pass took (the inbox, the order) is never lost: a build cut off builds again on it, and a loop that
ends or waits without building on it pushes it first. ts hands each part its STOP file too. The tools runner's land
lock holds node's own pid. common.sh's `ready`, `hold` and `quiet_git`, which only the loops called, are gone
(`ts ready`, `ts hold` stay).
`tsc -p devboard` checks the `.ts` parts in `runner/ts/` too (the `.mjs` files, plain JavaScript, it does not).
The errors loop (tmux `pr-watch-errors`, started by `start`, `stop-errors` ends it; the maintainer, 2026-10-06: "why
isn't it auto handled by the main job ... orchestrator") handles PR Watch's new error records: every 2 min, unless
paused or the health check is red, `runner/errorwatch.py --take` (through `pr-watch-ctl.sh errors --json`: new or
failing again, open, at most a batch per 10 min). A batch gets one short `triage` session (`runner/ts/session.ts`,
so Pause, a network drop and the cost line work as for the others): a PR Watch defect becomes an S · bug item
(`queue-add.py --force`, unless the Bugs list or inbox/bugs has it: "already"), a network drop or a known passing thing
queues nothing, and each outcome goes to `errorwatch.py --outcome` (`state/errors.json`, `runner/errorstore.py`).
After READY the records are acknowledged in PR Watch (`errorwatch.py --settle`, through `errors-ack`; one with no
outcome comes again); otherwise they come again in the next batch. Its queue.log lines start "errors: ". The dev
board's Errors card shows each record, what the triage decided and, for a bug, where it is (queued, building,
shipping, fixed in vX.Y.Z or parked, from the bug runner's lines).
Session settings (2026-10-06, the maintainer: "it's the model and effort for the spawned sessions for build test and
so on"; specs/session-settings.md): each session the runner starts (build, fix, rebase, doctor, triage; the bug runner
and the tools runner their own) reads its lane's settings from `state/sessions.json` (the dev board writes it; `runner/settings.py`) as it
starts and keeps them to its end: `--model` and `--effort` (none for default: Claude Code's own); with workflows on, a build's prompt
allows one workflow, for its review step only. What it runs on is in `sessions/<answer>.how` (Watch's header; its lane
on a second line) and at the end of its queue.log line ("· opus · xhigh · workflows off"); the model and effort Claude
Code started it on, from its init event, in `sessions/<answer>.model` and `.effort` (`runner/live.py`), for the dev
board's "default (Opus 5.5)" and "default (xhigh)".
A real failure gets one short fix session. `run-queue.sh stop` stops the three runners after their current items;
`stop-all now|after` is the dev board's Stop (below);
`restart` stops each runner that runs after its item and starts it again at once (new runner scripts; one that does
not run stays as it is); `status` shows the log; `ship <sha>` / `push <sha>` do the second half by hand. Log: `state/queue.log` (one line per step, with each
session's cost); each session's answer in `sessions/`. Do not push WORK.md while it runs: an item's own WORK.md
change would conflict.

## Stop and Start (2026-10-07)

The maintainer: "a [ Stop ] button, which would also be a graceful shutdown of all devboard operations and sessions,
different from pause". The dev board's Stop asks "Stop now" · "After the current items" · "Cancel" and runs
`run-queue.sh stop-all now|after` (`runner/stop.sh`): `state/STOPPED`, then the end in tmux `pr-watch-stop`. Stop now:
no Claude session and no push starts; a push or release under way (the ship lock) or a tools merge and its Done line
finishes; then every loop ends (the three runners, the tests job and its suite, the errors loop, the health loop, the
watchdog) and every runner session with it, not kept for a resume. After the current items: each loop finishes its
item and ends by itself, then the same. The inbox items a killed build had taken are pushed (`save_queue`); what a
build left uncommitted goes on a branch `stopped/<folder>-<time>`, its folder left clean. The board: an amber "Stopped by you at HH:MM", never red, and [ Start ]: `run-queue.sh start`,
which ends the stop (and a Pause) and starts everything; interrupted items build again from scratch. Kept: the
queues, the inbox, the logs, the branches. Never touched: your own sessions. Spec: `specs/stop-start.md`.

## The tools runner (2026-10-07)

The maintainer: "I hoped it would be automated", then a third runner, "tool runner". tmux `pr-watch-tools-runner`
(`runner/tools-runner.sh loop`, LANE=tools, run by node: `runner/ts/toolsloop.ts`; `run-queue.sh start` starts it,
`stop-tools` or `stop` ends it after its item) builds work.md's queue one item at a time: the same waits as the others (STOP-tools, Pause, the health check,
the usage gate), work.md put in order (`groomTools`, its alone now), then the first item: a fresh worktree of the
tools' main at `~/Workspace/pr-watch-tools.wt/runner` on branch `tools/<slug>` (the board's types copied in), one
build session there (`runner/prompt-tools.md`, the tools lane's settings) that commits ONE commit and ends `READY` or
`PARKED`; then the runner's own check (`devboard/check.sh --no-update`, a clean worktree, rebased on a main that
moved), one fix session when it fails, `git merge --ff-only` into main (held while the live folder's own edits are
in the way), the item under work.md's Done with its commit and the commit's paragraph (`runner/tools-work.py`), the
worktree and branch gone. Still failing, a clash with main or a session that asks: the item goes under work.md's
"Waiting for the maintainer", its branch kept. Runner files merged (run-queue.sh, runner/, board/, usage/, hooks/, and the board's reader and statefiles.ts, which
the runner's TypeScript reads with):
`run-queue.sh restart` (each runner that runs stops after its item and starts again on the new files; restart-wait
runs in its own tmux session, so the tools runner never waits on itself); the board reloads by itself. Each stage in
`state/tools-flight.json`, each step in queue.log ("[tools] "). The watchdog starts a tools runner that ended with no
word of its own again (at most 3 in 12 h). Spec: `specs/tools-runner.md`.

## Adding to the queue while the runner works (2026-10-01)
- Write the spec in `specs/<name>.md` and the item in `inbox/<pos>-<name>.item` (its bold title, `*(size · kind)*`,
  the maintainer's words, `Spec: ...`; lines after the first need no indent). The runner puts it at <pos> in the next
  build's base (a "WORK.md: queued ..." commit that ships with the next item); no stop needed. Position by the rule
  in DECISIONS (size ascending, then bug > behaviour > feature > docs > polish), counted on the queue as it will be
  when the runner next looks (the item being built has removed itself by then).
- `inbox/remove-<name>.txt`: its first line is the title start of a queued item to drop, from the Queue or Waiting for
  the maintainer (`inbox/bugs/remove-*.txt`: from the Bugs).
- The runner applies the inbox with `runner/inbox-apply.py` (2026-10-07: an item failed while the removal beside it
  went through, and the queue lost an item): a file applied moves to `inbox/done/`; one that is not moves there as
  `<name>.failed` with one plain queue.log line ("  not queued: 18-card-top.item: <why>", "  not dropped: ...") and a
  notification on the dev board. A removal and an item written within 10 minutes of each other go both or neither.
- Grooming by itself (2026-10-07, the maintainer: "you can even groom the queue"): `runner/groom.py` is the one order
  of a list: items whose line says "Pinned: first" on top, another Pinned item where it is, then the rule (size, then
  kind, move-outs last), equal ones as they came. At every apply (each pass of each runner's loop) the runner puts its
  list in that order in the same commit as the inbox's items ("WORK.md: queued …; groomed: N moved by the queue
  rule"), each move a queue.log line ("  groomed: 7 → 3 <title>"); the tools runner does the tools' own work.md
  (committed in the tools' git, never over an edit in progress or a merge). `queue-add.py` places a new item by the
  same order. Once a week (`state/.groomed`) the feature runner starts one short `groom` session: it drops only what
  it proves shipped or duplicated in the Queue, the Bugs, Waiting for the maintainer and the tools' queue
  (`groom.py drop`: through the inbox for WORK.md, straight from work.md for the tools), and asks you about the rest
  (`groom.py ask`): `state/groom.json`, on the dev board's Waiting on the side ("Groom") and in /progress.
- `run-queue.sh start [sha]`: with a sha, that built commit is tested and shipped while the next item builds on it.
  It also starts the watchdog (tmux `pr-watch-watchdog`); `run-queue.sh unwatch` ends it (do that before working on
  a stopped runner by hand).
- Flaky tests (2026-10-04, DECISIONS "A flaky test is a bug"): a test that fails in the full run and passes alone
  (in the rerun, or 3 of 3 alone after a fix session) goes into `state/flaky.log` and becomes an S · bug queue item at once
  (`runner/ts/suite.ts` and `runner/ts/bugitems.ts`, through `runner/queue-add.py`: "<test> passes every time."); a test
  flaky before gets "rewrite it or delete it". The rerun after a failed full run takes only the failed tests by name (their class when a setUpClass
  broke or a part hung); full runs and quick checks at TEST_JOBS=4.
- Settles by itself (2026-10-04, the maintainer: "I want to be sure that work is done, and problems are resolved ...
  when I clear the session and go to sleep"): a suite still red after its fix session ships when each failing test
  passes 3 of 3 alone (`state/flaky.log`), else the item is parked (`runner/park.py`: out of the queue into WORK.md's Waiting for
  the maintainer, its text in `parked/<slug>.item`, its build at `refs/parked/<slug>`, the queue goes on; two parked
  in a row stop it). A session stopped by the account's usage limit is tried again after 30 min, never parked. Any
  other stop (not STOP, not an empty queue): the watchdog starts one doctor session with the log (at most 3 in 12 h),
  which settles it (rebase, fix, ship through `run-queue.sh push`, or park) and ends READY <sha>, READY - or FAILED;
  the watchdog then starts the runner again or leaves it for the maintainer. All of it in queue.log; /progress names
  parked items and flaky tests.
- Paused (2026-10-06, the maintainer: "if connection disappears assume it's paused", "resumed automatically if
  healthcheck is green", "operations that don't require claude let them finish"): `runner/health.py` checks GitHub,
  Claude's servers and Claude's login (`state/health.json`, every 30 s from tmux `pr-watch-health`); while it is red,
  or while `state/PAUSED` exists (the dev board's Pause, `run-queue.sh pause`; `resume` ends it), no Claude session starts; a
  session the network or a Pause cut off goes on in the same session (`claude --resume`, its id from `runner/live.py`)
  once it is green. Suites, parse checks and git steps go on; Pause lets a running suite finish and starts no new one.
- Pushes wait for GitHub (VPN off, outage) instead of stopping; a release commit on main is replayed over
  (CHANGELOG.md merged by `runner/changelog-merge.py`).
- Helpers: `runner/queue-insert.py`, `runner/queue-remove.py`, `runner/queue-order.py` (only while the runner is stopped);
  the first two share `runner/queuefile.py`'s insert and remove with the runner's apply.
- `usage/usage.py`: live numbers from Anthropic (cached 5 min), else estimated forward from the last reading
  (`usage/usage-anchor.json`), else from the calibration.
