#!/bin/bash
# check.sh: the dev side's check is `prw-dev run check` (board-window/src/cmds/check/). A forwarder until the Rust move's
# part 8 ends. The word runner is dropped: that part went with node's tests, and a runner started before still names it.
T=$(cd "$(dirname "$0")/.." && pwd)
args=(); for a in "$@"; do [ "$a" = runner ] || args+=("$a"); done
exec "$T/run-queue.sh" check ${args[@]+"${args[@]}"}
