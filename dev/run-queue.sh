#!/bin/bash
# The one entry of the pr-watch queue runner: it hands its arguments to runner/ts/cli.mjs (runner/ts.sh's run_node).
# What each command does: run-queue.sh help. Why the parts are as they are: README.md.
set -u
T=$(cd "$(dirname "$0")" && pwd)    # the tools root: the runner in runner/ts/, its state in state/ (not in git)
. "$T/runner/ts.sh"                 # run_node: the runner's command by node
# Every headless page and test run uses Chrome for Testing's headless shell, which has no updater: the branded Chrome,
# started and killed many times an hour, left a half-copied GoogleUpdater that macOS refused ("Not Opened" popups,
# 2026-10-07). Updated by hand: npx @puppeteer/browsers install chrome-headless-shell@stable (see its wrapper).
[ -x "$HOME/.cache/chrome-headless-shell/current" ] && export CHROME="$HOME/.cache/chrome-headless-shell/current"
[ $# = 0 ] && { run_node help; exit 2; }   # no command is a wrong call: its help, exit 2
case "$1" in start|boot) run_node queuedir ensure >/dev/null 2>&1 || true ;; esac   # the queue folder is there before the runners read it
# The devboard's own commands run in Rust (board-window/src/cmds/) as `prw-dev run <command>`. An old window's press comes here
# too, and an old program has no `run`: so the program is built first (a no-op when nothing changed). PRW_DEV_RUN set: the
# Rust program handed the command back, so it is not sent again.
C=$1                            # the command that goes to Rust: usage only plain, with --series or --figures; the rest of usage is node's
case "$1 ${2:-}" in "usage "|"usage --series"|"usage --figures") C=usage-series ;; esac
case "$C" in gate-set|session-window|follow|lane-mark|endsession|set-setting|api-credit|antigravity|prw-dev|board-window|usage-series)
  if [ -z "${PRW_DEV_RUN:-}" ]; then
    mkdir -p "$T/state"
    P="$T/board-window/target/release/prw-dev"
    "$HOME/.cargo/bin/cargo" build -q --release --manifest-path "$T/board-window/Cargo.toml" >>"$T/state/prw-dev.log" 2>&1 ||
      { echo "prw-dev did not build: see state/prw-dev.log" >&2; [ -x "$P" ] || exit 1; }   # the program there is still runs
    PR_WATCH_TOOLS="$T" exec "$P" run "$@"
  fi ;;
esac
unset PRW_DEV_RUN                   # it marks one hand-back only: nothing below this line inherits it
run_node "$@"
