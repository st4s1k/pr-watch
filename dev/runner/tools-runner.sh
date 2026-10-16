#!/bin/bash
# The tools runner (tmux pr-watch-tools-runner, LANE=tools; the maintainer, 2026-10-07: "I hoped it would be automated",
# then a third runner, "tool runner"): the tools' own queue (work.md) built by itself, one item at a time, beside the
# feature and bug runners.
#   tools-runner.sh loop      the loop: run-queue.sh start starts it; stop-tools (or stop) ends it after its item
# Per item: the same waits as the others (STOP-tools, Pause, the health check, the usage gate); the tools' inbox
# (inbox/tools/) put in work.md and work.md put in order (groom.py), pushed to main alone; its first item (dev/work.md
# on main, as GitHub has it) built by one session (runner/prompt-tools.md, the lane's settings) in a fresh worktree of
# the pr-watch repo at main (../pr-watch-work/tools, on branch tools/<slug>, the board's types copied in); then the
# runner's own check (devboard/check.sh, never the session's word), rebased on a main that moved, the item under
# work.md's Done with its commit, both pushed to main under the ship lock; a change only under dev/ makes no release.
# Then the clone takes main (a fast-forward, never over its own commits or edits; it waits till then). A failed check
# gets one fix session; still failing, a clash with main, or a session that asks: the item goes under "Waiting for the
# maintainer", pushed too, its branch kept. Runner files taken by the clone (run-queue.sh, runner/, board/, usage/,
# hooks/, the board's reader and statefiles.ts): every runner restarts after its item; the board reloads by itself.
# With the lane's cloud setting on, a cloud session builds it instead (runner/ts/cloud.ts, specs/cloud-builds.md).
# Each stage in state/tools-flight.json (the board's Tools In flight), each step in queue.log ("[tools] "). It runs in
# node: this file hands loop to runner/ts/cli.mjs with LANE=tools (runner/ts.sh's run_node): runner/ts/toolsloop.ts
# (the loop, each item's build), toolsland.ts (the check, the landing, the park), toolsworld.mjs (git, the Python it
# calls, check.sh, the land lock).
set -u
T=$(cd "$(dirname "$0")/.." && pwd)  # the tools root (the live folder): this file is in its runner/
. "$T/runner/ts.sh"                 # run_node: the runner's command by node
[ "${1:-}" = loop ] || { sed -n '2,20p' "$0"; exit 2; }
LANE=tools run_node loop            # one item at a time until STOP-tools; an empty queue waits, never stops
