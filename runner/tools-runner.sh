#!/bin/bash
# The tools runner (tmux pr-watch-tools-runner, LANE=tools; the maintainer, 2026-10-07: "I hoped it would be automated",
# then a third runner, "tool runner"): the tools' own queue (work.md) built by itself, one item at a time, beside the
# feature and bug runners.
#   tools-runner.sh loop      the loop: run-queue.sh start starts it; stop-tools (or stop) ends it after its item
# Per item: the same waits as the others (STOP-tools, Pause, the health check, the usage gate); work.md put in order
# (groom.py); its first item built by one session (runner/prompt-tools.md, the lane's settings) in a fresh worktree of
# the tools' main (~/Workspace/pr-watch-tools.wt/runner, on branch tools/<slug>, the board's types copied in); then the
# runner's own check (devboard/check.sh, never the session's word), rebased on a main that moved, a fast-forward merge
# into the tools' main and the item under work.md's Done with its commit. A failed check gets one fix session; still
# failing, a clash with main, or a session that asks: the item goes under "Waiting for the maintainer", its branch kept.
# Runner files merged (run-queue.sh, runner/, board/, usage/, hooks/, the board's reader and statefiles.ts): every
# runner restarts after its item; the board reloads by itself. Each stage in state/tools-flight.json (the board's Tools
# In flight), each step in queue.log ("[tools] "). It runs in node: runner/ts/toolsloop.ts (the loop, each item's
# build), toolsland.ts (the check, the merge, the park), toolsworld.mjs (git, the Python it calls, check.sh, the land
# lock).
set -u
T=$(cd "$(dirname "$0")/.." && pwd)  # the tools root (the live folder): this file is in its runner/
S="$T/state"; mkdir -p "$S"
LOG="$S/queue.log"; STOP="$S/STOP-tools"
LANE=tools; TAG="[tools] "
. "$T/runner/common.sh"             # say, run_loop, nap, ts: as the other runners have them

loop() {                            # one item at a time, by node until STOP-tools (ts tools-loop: runner/ts/toolsloop.ts);
  run_loop "stopped (STOP-tools file)" tools-loop   # an empty queue waits, never stops
}

case "${1:-}" in
  loop) loop ;;
  *) sed -n '2,16p' "$0"; exit 2 ;;
esac
