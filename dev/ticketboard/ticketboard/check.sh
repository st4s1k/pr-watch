#!/bin/bash
# check.sh: every check of ticketboard in one run: its tests (claude plugin test), the type check (tsc), the plugin
# check (claude plugin validate), and that the program's recorded answers
# (board.js whole, boards.js as what differs in each made-up world) are current (its `answer` tests). One line each; a
# failed one shows the end of its output.
# Exits 0 when all passed.
set -u
D=$(cd "$(dirname "$0")" && pwd)
failed=""; skipped=""

run() {                             # run <name> <command...>
  local name=$1 out; shift
  if out=$("$@" 2>&1); then echo "ok    $name"; return; fi
  echo "FAIL  $name"; printf '%s\n' "$out" | tail -25 | sed 's/^/      /'; failed="$failed $name"
}

types() {                           # the engine writes the types when it first loads the mod; till then the repo's copy serves
  local own="$D/.claude-plugin/types"
  command -v tsc >/dev/null || { echo "tsc is not installed. Run npm install -g typescript."; return 1; }
  if [ ! -f "$own/tsconfig.json" ]; then
    mkdir -p "$own" && cp -R "$D/../../settle-mod/plugin-types/." "$own/" || return 1
  fi
  tsc -p "$D" --noEmit
}

run tests claude plugin test "$D"
run types types
run plugin claude plugin validate "$D"
CARGO=$(command -v cargo || echo "$HOME/.cargo/bin/cargo")
if [ -x "$CARGO" ]; then   # a stale recording leaves the hook tests answering from old answers
  run answers "$CARGO" test -q --manifest-path "$D/../crates/ticketboard/Cargo.toml" answer
else
  echo "skip  answers: cargo is not installed."; skipped="$skipped (answers skipped)"
fi
[ -z "$failed" ] && { echo "ALL CHECKS PASSED$skipped"; exit 0; }
echo "FAILED:$failed"; exit 1
