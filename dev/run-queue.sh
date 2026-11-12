#!/bin/bash
# The one entry of the pr-watch queue runner: it builds the Rust program and hands it every command (`prw-dev run <words>`).
# What each command does: run-queue.sh help. Why the parts are as they are: README.md.
set -u
T=$(cd "$(dirname "$0")" && pwd)    # the tools root: the program in board-window/, its state in state/ (not in git)
P="$T/board-window/target/release/prw-dev"
# Every headless page and test run uses Chrome for Testing's headless shell, which has no updater: the branded Chrome,
# started and killed many times an hour, left a half-copied GoogleUpdater that macOS refused ("Not Opened" popups,
# 2026-10-07). Updated by hand: npx @puppeteer/browsers install chrome-headless-shell@stable (see its wrapper).
[ -x "$HOME/.cache/chrome-headless-shell/current" ] && export CHROME="$HOME/.cache/chrome-headless-shell/current"
HOOK=0; case "${1:-}" in screenguard|session-size-reminder|changelog-merge|ratchet-merge) HOOK=1 ;; esac   # a hook or a merge driver: runs on every prompt, command or replay
if [ "$HOOK" = 0 ] || [ ! -x "$P" ]; then   # built first, a no-op when nothing changed; a hook never builds a program that is there
  mkdir -p "$T/state"
  "$HOME/.cargo/bin/cargo" build -q --release --manifest-path "$T/board-window/Cargo.toml" >>"$T/state/prw-dev.log" 2>&1 ||
    { echo "prw-dev did not build: see state/prw-dev.log" >&2; [ -x "$P" ] || exit 1; }   # the program there still runs; none: 1, never 2 (2 from the screenguard hook would refuse every Bash call)
fi
PR_WATCH_TOOLS="$T" "$P" run "$@"   # no exec: bash stays its parent, the readers find `bash .../run-queue.sh loop|tests|watch` in ps
