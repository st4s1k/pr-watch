#!/bin/bash
# The one entry of the pr-watch queue runner: it hands its arguments to runner/ts/cli.mjs (runner/ts.sh's run_node),
# which hands every command to the Rust program (`prw-dev run <command>`, runner/ts/rusttool.mjs).
# What each command does: run-queue.sh help. Why the parts are as they are: README.md.
set -u
T=$(cd "$(dirname "$0")" && pwd)    # the tools root: the runner in runner/ts/, its state in state/ (not in git)
. "$T/runner/ts.sh"                 # run_node: the runner's command by node
# Every headless page and test run uses Chrome for Testing's headless shell, which has no updater: the branded Chrome,
# started and killed many times an hour, left a half-copied GoogleUpdater that macOS refused ("Not Opened" popups,
# 2026-10-07). Updated by hand: npx @puppeteer/browsers install chrome-headless-shell@stable (see its wrapper).
[ -x "$HOME/.cache/chrome-headless-shell/current" ] && export CHROME="$HOME/.cache/chrome-headless-shell/current"
[ $# = 0 ] && { run_node help; exit 2; }   # no command is a wrong call: its help, exit 2
# The devboard's own commands run in Rust (board-window/src/cmds/) as `prw-dev run <command>`. An old window's press comes here
# too, and an old program has no `run`: so the program is built first (a no-op when nothing changed). PRW_DEV_RUN set: the
# Rust program handed the command back, so it is not sent again: refused with 75 (it has no such command).
# A build's two checks (sonar-check, linux-test) are here too: a tools build runs its check from its own fresh folder, so the
# program is built there first. The two daily jobs the watchdog starts (systems-day, refactor-find) are here too.
case "$1" in gate-set|lane-mark|endsession|set-setting|api-credit|antigravity|prw-dev|board-window|usage|progress|health-check|tools-flight|live|overlap|groom-check|sonar-up|sonar-rescan|sonar-check|linux-test|systems-day|refactor-find|git-hooks|release-mirror|source|buildcost|limit-alert|egui-version|screenguard|session-size-reminder|changelog-merge|ratchet-merge|side-by-side)
  if [ -z "${PRW_DEV_RUN:-}" ]; then
    mkdir -p "$T/state"
    P="$T/board-window/target/release/prw-dev"
    HOOK=0; case "$1" in screenguard|session-size-reminder|changelog-merge|ratchet-merge) HOOK=1 ;; esac   # a hook or a merge driver: runs on every prompt, command or replay
    HAS=0; grep -aq ratchet-merge "$P" 2>/dev/null && HAS=1                # the program knows them (a hook never builds one that does)
    if [ "$HOOK$HAS" != 11 ]; then
      "$HOME/.cargo/bin/cargo" build -q --release --manifest-path "$T/board-window/Cargo.toml" >>"$T/state/prw-dev.log" 2>&1 ||
        { echo "prw-dev did not build: see state/prw-dev.log" >&2; [ -x "$P" ] || exit 1; }   # the program there is still runs
      grep -aq ratchet-merge "$P" 2>/dev/null && HAS=1
    fi
    # a program that lacks them says so and exits 1, never 2 (2 would refuse every Bash call of a runner session)
    [ "$HOOK$HAS" = 10 ] && { echo "prw-dev has no $1 yet: build it (dev/setup.sh board)" >&2; exit 1; }
    PR_WATCH_TOOLS="$T" exec "$P" run "$@"
  else   # the program handed it back: it has no such command (node's rusttool.mjs builds it once and asks again)
    echo "prw-dev has no $1 yet: build it (dev/setup.sh board)" >&2; exit 75
  fi ;;
esac
# `queuedir`, `queue-add`, `unpark`, `inbox-take`, `target-sweep`, `test-sweep`, the runners' switches (pause, status, start-<runner>, ...) the starts (start, boot, restart, restart-wait) and the stops (stop, stop-all, stop-wait), the health loop, the lock on origin (origin-lock), health, vip, unvip, part-built, park, release, push, ship, ship-docs, session, settings, groom, docsweep, queue-propose, tools-land, tools-loop, gate-ask, loop (every runner's loop), tests (the tests job), errors (the errors loop), errorwatch and watch (the watchdog) run in Rust too (`prw-dev run <name> ...`); a program that lacks one hands the call back
# here, and node would hand it to the program again for ever: refused with 75 (node's rusttool.mjs builds it once and asks again)
case "$1" in queuedir|queue-add|unpark|inbox-take|target-sweep|test-sweep|pause|resume|pause-at|status|start-queue|start-bugs|start-testfix|start-tools|start-refactor|start-tests|stop-bugs|stop-testfix|stop-tools|stop-refactor|stop-tests|stop-errors|unwatch|start|boot|restart|restart-wait|stop|stop-all|stop-wait|health-loop|origin-lock|health|vip|unvip|part-built|park|release|push|ship|ship-docs|session|settings|groom|docsweep|queue-propose|tools-land|tools-loop|gate-ask|loop|tests|errors|errorwatch|watch)
  if [ -n "${PRW_DEV_RUN:-}" ]; then
    echo "prw-dev has no $1${2:+ $2} yet: build it (dev/setup.sh board)" >&2; exit 75
  fi ;;
esac
unset PRW_DEV_RUN                   # it marks one hand-back only: nothing below this line inherits it
run_node "$@"
