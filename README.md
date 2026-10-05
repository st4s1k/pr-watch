# pr-watch-tools

Tools for building pr-watch from a Claude session opened in ~/Workspace/pr-watch. Not part of the product (they
name this Mac's paths), so they live outside the repo.

Layout:
- At the top, what other things call by path: `run-queue.sh` and `runner-prompt.md` (the runner), `progress.py` and
  `usage.py` (the progress skill, the dev board, the usage hook), `session-size-reminder.py` (a hook), `gate.json`.
- `runner/`: the helpers run-queue.sh calls (queue-*, park, failed-tests, rebase-resolve, changelog-merge, live) and
  `ship.py` (build sessions run it).
- `pictures/`: screenshots and mockups (shoot, mock, page-shots, panel-states); their output goes to `shots/` and
  `mockups/` at the top (not in git).
- `devboard/`: the Claude Code mod (`/devboard`), installed from the local marketplace in `.claude-plugin/`.
- `specs/`, `examples/`, `notes/` (resume-here and the maintainer's notes), `old/` (scripts nothing calls any more,
  old backups; kept, not deleted).
- Runtime state at the top, not in git (`.gitignore`): `queue.log`, `live.log`, `flaky.log`, `sessions/`, `inbox/`,
  `parked/`, the usage caches, the runner's dot files.

- `old/build-queue-item.js`: the build workflow for one queue item (build → one reviewer → a skeptic for
  high findings only → fix, at most 2 rounds). Run with the Workflow tool: `scriptPath` this file, `args`
  `{key, branch, title, wt: ~/Workspace/pr-watch-dev, scr: <a scratch folder>, spec, tests, ui, lens}`.
- `specs/<item>.md`: the written-up specs of queued items; pass one as `spec` (or tell the workflow to read it).
- `runner/ship.py <worktree> [--changelog FILE] [--remove "Item title."] [--in-progress TEXT]`: applies a shipped item's
  docs: its CHANGELOG section under "## Unreleased", drops it from WORK.md's queue, sets "In progress".
- `pictures/shoot.py`: sandbox screenshots and a contrast scan of the pages (run from a worktree; `--help`).
- `usage.py`: Claude usage from the session logs, in % of the 5-hour window and of the week (calibrated from
  `/usage`: `usage.py --calibrate <week %> <5h %> <week reset ISO> <5h reset ISO>`); `usage.py --since ISO` gives a
  build's cost.

- `progress.py`: "how's the progress?" in a few plain lines (released since the last call, cut to their titles, being
  tested with its expected end, being built, waiting, inbox, usage, runner alive, and on what and why it stopped);
  `--peek` keeps the last-call time, `--since ISO`; `--json` gives the dev board everything it draws.
- `devboard/`: a Claude Code mod, `/devboard`: cards as in `specs/restyle-devboard-reference.png`: the runner's
  banner (red stopped, amber stopping or paused), In flight (the item's journey bar across build, tests, push and
  release, four stage boxes, the next build), Usage (the week against the calendar and the gate, the 5-hour window),
  Next up · Released · Waiting on the side, Sessions in three groups (End for the runner's own, asks first) and the
  log behind buttons; two columns from 110 columns. Bars are true-colour Raster cells in the theme's palette; the
  moving light, spinners and busy dots are blits, only while something runs. Reads progress.py every 5 s while open,
  one status line every 30 s. Only in interactive sessions in ~/Workspace/pr-watch or pr-watch-tools. Try it:
  `claude --plugin-dir ~/Workspace/pr-watch-tools/devboard`; tests: `claude plugin test` in that folder;
  `preview.txt` shows it as text. Spec: `specs/devboard.md`.
- `runner/queue-add.py <name> <item file>`: puts a new item in the inbox at the place the queue rule gives it, counted on the
  queue the runner sees at its next look (`--dry-run` prints the place only).
- `pictures/mock.py <folder>`: a mockup sheet from `<folder>/body.html` (+ `extra.css`) with the dashboard's real styles and
  icons, shot by headless Chrome at 144 dpi and opened (`--width`, `--height`, `--theme`, `--no-open`).

- `pictures/panel-states.py [--variant NAME=FILE.js] [--only 1,2] [--no-now] [--rows N] [--out DIR]`: the real menu-bar panel
  in every state of its top line as one sheet (sandbox + headless Chrome, no tokens); variants are JS files run on the
  page, one column each next to "Now". Run from a pr-watch folder.
- `pictures/page-shots.py <out> NAME=PATH[|JS] … [--width] [--height] [--clip x,y,w,h | #selector] [--open]`: screenshots of any
  page of the sandbox app after its first read, with optional JS run on it first.
- `runner/rebase-resolve.sh <worktree>`: finishes a stopped rebase whose conflicts are only docs pictures (main's kept); the
  runner calls it, and for any other clash `rebase_fix` starts one short session that settles it.
- `old/restart-on-rebase-stop.sh`: a one-shot guard (2026-10-02) that rebased a stopped item and restarted the runner;
  superseded by `rebase_fix` in run-queue.sh.

Automate what repeats (the maintainer, 2026-10-02: "if your doing something multiple times, the same thing with
configurable variables, then it can be code instead of ai, saving the tokens"): a step done by hand twice becomes a
script here (or a pr-watch command, when it runs inside a review pass).

Rules: check `usage.py` before each build; builds wait while the week's use runs more than 5 points ahead of the
calendar, and never from 95 % of the week (`usage.py --gate`, its numbers in `gate.json`; the maintainer, 2026-10-04:
"make it 5% ahead ... if we are at 95+% no need to stop, just squeeze it all"; it replaced 15 points, which replaced a
4 %-a-day cap on 2026-09-28); report
each build's cost when it ships; a new Claude session every 2–3 queue items (long sessions cost more per reply).

## The queue runner

`run-queue.sh start` works through WORK.md's queue in tmux (`tmux attach -t pr-watch-queue`), one item at a time:
the usage gate; a fresh headless session builds and commits the first item in ../pr-watch-dev (prompt:
`runner-prompt.md`) and ends with `READY <sha>`; the script (no tokens) runs the full suite in ../pr-watch-test,
reruns failed modules alone once (flakes under load; `runner/failed-tests.py` names each failed test and its first error line in queue.log), pushes, and releases (minor with an **Added**, else patch).
A real failure gets one short fix session. `run-queue.sh stop` stops after the current item; `status` shows the
log; `ship <sha>` / `push <sha>` do the second half by hand. Log: `queue.log` (one line per step, with each
session's cost); each session's answer in `sessions/`. Do not push WORK.md while it runs: an item's own WORK.md
change would conflict.

## Adding to the queue while the runner works (2026-10-01)
- Write the spec in `specs/<name>.md` and the item in `inbox/<pos>-<name>.item` (its bold title, `*(size · kind)*`,
  the maintainer's words, `Spec: ...`; lines after the first need no indent). The runner puts it at <pos> in the next
  build's base (a "WORK.md: queued ..." commit that ships with the next item); no stop needed. Position by the rule
  in DECISIONS (size ascending, then bug > behaviour > feature > docs > polish), counted on the queue as it will be
  when the runner next looks (the item being built has removed itself by then).
- `inbox/remove-<name>.txt`: its first line is the title start of a queued item to drop (also to move one: drop it,
  then add it again at the new place).
- `run-queue.sh start [sha]`: with a sha, that built commit is tested and shipped while the next item builds on it.
  It also starts the watchdog (tmux `pr-watch-watchdog`); `run-queue.sh unwatch` ends it (do that before working on
  a stopped runner by hand).
- Flaky tests (2026-10-04, DECISIONS "A flaky test is a bug"): a test that fails in the full run and passes alone
  (in the rerun, or 3 of 3 alone after a fix session) goes into `flaky.log` and becomes an S · bug queue item at once
  (`queue_flakes`, through `runner/queue-add.py`: "<test> passes every time."); a test flaky before gets "rewrite it or
  delete it". The rerun after a failed full run takes only the failed tests by name (their class when a setUpClass
  broke or a part hung); full runs and quick checks at TEST_JOBS=4.
- Settles by itself (2026-10-04, the maintainer: "I want to be sure that work is done, and problems are resolved ...
  when I clear the session and go to sleep"): a suite still red after its fix session ships when each failing test
  passes 3 of 3 alone (`flaky.log`), else the item is parked (`runner/park.py`: out of the queue into WORK.md's Waiting for
  the maintainer, its text in `parked/<slug>.item`, its build at `refs/parked/<slug>`, the queue goes on; two parked
  in a row stop it). A session stopped by the account's usage limit is tried again after 30 min, never parked. Any
  other stop (not STOP, not an empty queue): the watchdog starts one doctor session with the log (at most 3 in 12 h),
  which settles it (rebase, fix, ship through `run-queue.sh push`, or park) and ends READY <sha>, READY - or FAILED;
  the watchdog then starts the runner again or leaves it for the maintainer. All of it in queue.log; /progress names
  parked items and flaky tests.
- Pushes wait for GitHub (VPN off, outage) instead of stopping; a release commit on main is replayed over
  (CHANGELOG.md merged by `runner/changelog-merge.py`).
- Helpers: `runner/queue-insert.py`, `runner/queue-remove.py`, `runner/queue-order.py` (only while the runner is stopped).
- `usage.py`: live numbers from Anthropic (cached 5 min), else estimated forward from the last reading
  (`usage-anchor.json`), else from the calibration.
