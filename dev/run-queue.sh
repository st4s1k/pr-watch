#!/bin/bash
# The pr-watch queue runner: one fresh Claude Code session per queue item, one after another, in tmux.
#   run-queue.sh start [sha]  start it in tmux session pr-watch-queue (watch: tmux attach -t pr-watch-queue);
#                             with a sha: test and ship that built commit first
#   run-queue.sh boot         at login (the LaunchAgent local.pr-watch-runner, dev/setup.sh): start, unless you stopped
#                             them (the dev board's Stop)
#   run-queue.sh stop         stop the five runners after the item each runs now (stop-bugs, stop-testfix, stop-tools, stop-rust: that
#                             one only)
#   run-queue.sh stop-all now|after   the dev board's Stop: every loop and runner session ends (runner/ts/stop.ts); start
#                             starts them all again
#   run-queue.sh restart      each runner that runs, unless you stopped it, restarts after its item (new runner scripts)
#   run-queue.sh status       running or not, who holds the lock on origin, and the log's last lines
#   inbox/<pos>-<name>.item   a new queue item, put at <pos> before the next build (no stop needed);
#   tail -F state/live.log    each step of the running session as it happens
#   run-queue.sh ship <sha>   the runner's second half by hand: the parse check, push, release
#   run-queue.sh release      main's head cut as the next release (the watchdog, once a doctor fixed a failed one)
#   run-queue.sh park <sha|-> <why> [title]   an item out of the queue, under Waiting for the maintainer; the queue goes on
#   run-queue.sh unwatch      end the watchdog (start starts it), e.g. before working on a stopped runner by hand
#   run-queue.sh watch        the watchdog: every lane's trouble gets a doctor session (specs/watchdog.md)
#   run-queue.sh start-queue | start-bugs | start-testfix | start-tools | start-rust   that runner alone runs (the board's Start on its row)
#   run-queue.sh start-tests  the tests job runs (the board's Start on its card)
#   run-queue.sh stop-tests   end the tests job (start starts it; the watchdog leaves it off); state/tests-job.json
#   run-queue.sh pause|resume [queue|bugs|testfix|tools|rust]  Pause and Resume: the Claude sessions stop now, go on at Resume
#                             (that runner's only, its In flight card's Pause; none named: all of them)
#   run-queue.sh vip|unvip <queue|bugs|testfix|tools|rust> <item name or title start>   mark that item VIP, or take the mark off: VIP items
#                             build first in their lane, in the order marked, past the usage gate and the Bugs wait only
#                             (the board's [ VIP ]); your Pause, Pause here and Stop still hold them; runner/ts/vip.ts
#   run-queue.sh pause|resume tests   the tests job's own: the suite running now ends, the newest release at Resume
#   run-queue.sh health-loop  the health loop (start starts it): state/health.json every 30 s
#   run-queue.sh health [--json]   green, or the dev side's problems, one line each (runner/ts/devhealth.ts)
#   run-queue.sh errors       the errors loop (start starts it, stop-errors ends it): PR Watch's new error records triaged
# The runner runs in node: this file hands its arguments to runner/ts/cli.mjs (runner/ts.sh's run_node: the first
# node that runs .ts files, 22.18 or newer), whose commands are runner/ts/commands.mjs (specs/runner-typescript.md).
# Per item: the usage gate (run-queue.sh usage --gate: usage/usage.ts, its numbers in state/gate.json; paused, it looks again after 30 min, or within
# 30 s once state/gate.json changes); a session builds and commits
# the first queue item in ../pr-watch-work/dev and ends with READY <sha>; the runner (no tokens) checks that its changed
# Python and shell scripts parse (seconds), pushes and releases: shipping never waits for tests. A failed check gets
# one short fix session, then the check again; still failing parks the item (park) and the queue goes on. The loop:
# runner/ts/buildloop.ts, its inbox runner/ts/inbox.ts; the shipping: runner/ts/ship.ts and the parts it calls.
# The tests job (tmux pr-watch-tests, beside the builds; the maintainer, 2026-10-06: "tests can be a separate parallel
# job on the release tag or something, and you can add bugfixes to the queue later"): the full suite on each new
# release tag in ../pr-watch-work/test (one at a time: a newer tag waits, tags in between are covered by it); failed tests
# are rerun alone; a flake goes to flaky.log, a real failure becomes an S · bug queue item ("<test> fails on vX.Y.Z").
# Its state is in tests-job.json for the devboard.
# The bug runner (tmux pr-watch-bugs, LANE=bugs; the maintainer, 2026-10-06: "I want a separate queue for the bugs,
# given that we have a separate runner for them"): the same loop on the queue folder dev/queue/bugs/, beside the
# feature runner, in its own folders (../pr-watch-work/bugs, ../pr-watch-work/bugfix, inbox/bugs/, STOP-bugs, lane-bugs.json);
# its queue.log lines start "[bugs] "; an empty Bugs list waits, never stops. run-queue.sh queue-add puts an item tagged
# *(<size> · bug)* in dev/queue/bugs/. The two take turns to push and release (.ship.lock), and each replays its item
# over what the other pushed.
# The tests runner (tmux pr-watch-testfix, LANE=testfix; the maintainer, 2026-10-21: "I basically want to take the tests
# from the bug runner queue and put them in a separate runner to run in parallel, and not pile up"): the same loop on its
# own queue, the folder dev/queue/tests/, in its own folders (../pr-watch-work/testfix, testfix-fix, queue-testfix, park-testfix,
# inbox/tests/, STOP-testfix, lane-testfix.json); its queue.log lines start "[testfix] "; an empty queue waits, never stops.
# The tests job's failures go there (queue-add --lane tests), no longer to the Bugs. It runs only the failing test's file, never the full suite, and starts an
# item only while the load average is under its limit (state/sessions.json's testfix load, default 20; "waiting: load N").
# The Rust runner (tmux pr-watch-rust, LANE=rust; the maintainer, 2026-10-29: "yes to all four": a migration lane, each
# item moves one piece of PR Watch into `prw`, dev/specs/rust-migration.md): the same loop on its own queue, the folder
# dev/queue/rust/, in its own folders (../pr-watch-work/rust, rust-fix, inbox/rust/, STOP-rust, lane-rust.json); its
# queue.log lines start "[rust] "; an empty queue waits, never stops. A commit that touches rust/ ships only when cargo fmt
# --check, clippy --all-targets -D warnings and test pass on it (runner/ts/cargo.ts, `$HOME/.cargo/bin/cargo`): one fix
# session, then parked. Its piece is released at once, as the bug runner's.
# The tools runner (tmux pr-watch-tools-runner, LANE=tools, runner/tools-runner.sh; the maintainer, 2026-10-07: "I
# hoped it would be automated", then a third runner): the tools' own queue (dev/queue/tools/), one item at a time, in a worktree
# of the tools, merged into the tools' main; its queue.log lines start "[tools] "; it shares the session and the waits
# (runner/ts/session.ts, waits.ts), the start, stop and restart (runner/ts/control.ts, restart.ts), and the watchdog
# (runner/ts/watchdog.ts).
# It stops when the queue
# is empty, when STOP exists, when an item does not move twice (its text and its Next line the same: a part built
# changes one of them), or after two parked items in a row. A session stopped
# by the account's usage limit is tried again once the limit resets, never parked. The watchdog (tmux pr-watch-watchdog,
# runner/ts/watchdog.ts) gives any other stop, not STOP and not an empty queue, one doctor session (at most 3 in 12 h),
# then starts it again.
# One line per step in queue.log, with each session's cost.
# Each Claude session takes its lane's settings from the dev board (state/sessions.json, run-queue.sh settings) as it
# starts: --model, --effort, and with workflows on a build may run its review as one workflow.
# Groomed by itself (the maintainer, 2026-10-07: "you can even groom the queue"): the lists are read in one order
# (devboard/hooks/reader/order.ts: "Pinned: first" items on top, then size, then kind, move-outs last), the
# tools runner's too; after each add one short groom session (runner/ts/groom.ts) drops what it proves
# shipped or there twice, and asks the maintainer about the rest (state/groom.json, the dev board's Waiting on the side).
# Paused (the maintainer, 2026-10-06: "if connection disappears assume it's paused, to avoid a multitude of errors",
# "when connection reappears resume", "resumed automatically if healthcheck is green", "operations that don't require
# claude let them finish"): no Claude session starts while PAUSED exists (the dev board's Pause) or the health check
# (run-queue.sh health-check: GitHub, Claude's servers, Claude's login; health.json, kept by tmux pr-watch-health) is red; a
# session the network or a Pause cut off goes on in the same session once it is green (or at Resume), and so does one
# whose background task claude -p stopped (told to run it in the foreground; runner/ts/session.ts). Suites, parse
# checks and git steps go on; a push waits for GitHub as before; a pause the maintainer pressed waits for Resume.
# The errors loop (tmux pr-watch-errors; the maintainer, 2026-10-06: "why isn't it auto handled by the main job ...
# orchestrator"): every 2 min, unless paused or the health check is red, PR Watch's new error records
# (run-queue.sh errorwatch --take, at most a batch per 10 min); a batch gets one short triage session that queues a
# PR Watch defect as an S · bug item, or says why nothing is queued, and records each outcome (state/errors.json, the
# dev board's Errors card); after READY the records are acknowledged in PR Watch, otherwise they come again in the
# next batch. Its queue.log lines start "errors: ". It runs in node (runner/ts/errorsloop.ts).
set -u
T=$(cd "$(dirname "$0")" && pwd)    # the tools root: the runner in runner/ts/, its state in state/ (not in git)
. "$T/runner/ts.sh"                 # run_node: the runner's command by node
# Every headless page and test run uses Chrome for Testing's headless shell, which has no updater: the branded Chrome,
# started and killed many times an hour, left a half-copied GoogleUpdater that macOS refused ("Not Opened" popups,
# 2026-10-07). Updated by hand: npx @puppeteer/browsers install chrome-headless-shell@stable (see its wrapper).
[ -x "$HOME/.cache/chrome-headless-shell/current" ] && export CHROME="$HOME/.cache/chrome-headless-shell/current"
[ $# = 0 ] && { sed -n '2,24p' "$0"; exit 2; }   # what it does: the lines above
case "$1" in start|boot) run_node queuedir ensure >/dev/null 2>&1 || true ;; esac   # the queue folder is there before the runners read it
run_node "$@"
