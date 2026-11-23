#!/bin/bash
# check.sh: every check of ticketboard in one run: its tests (claude plugin test), the type check (tsc), the plugin
# check (claude plugin validate), that data.js is current (tools/fixture.mjs), and that the program's recorded answers
# (board.js, boards.js) are current (its `answer` tests). One line each; a failed one shows the end of its output.
# Exits 0 when all passed.
set -u
D=$(cd "$(dirname "$0")" && pwd)
failed=""; skipped=""

run() {                             # run <name> <command...>
  local name=$1 out; shift
  if out=$("$@" 2>&1); then echo "ok    $name"; return; fi
  echo "FAIL  $name"; printf '%s\n' "$out" | tail -25 | sed 's/^/      /'; failed="$failed $name"
}

run tests claude plugin test "$D"
if ! command -v tsc >/dev/null; then
  echo "skip  types: tsc is not installed. Run npm install -g typescript."; skipped=" (types skipped)"
elif [ ! -f "$D/.claude-plugin/types/tsconfig.json" ]; then   # the engine writes it when it first loads the mod
  echo "skip  types: .claude-plugin/types/ is missing. Load the mod once, or copy the folder from a loaded copy."
  skipped=" (types skipped)"
else
  run types tsc -p "$D" --noEmit
fi
run plugin claude plugin validate "$D"
run fixture node "$D/tools/fixture.mjs" --check
CARGO=$(command -v cargo || echo "$HOME/.cargo/bin/cargo")
if [ -x "$CARGO" ]; then   # a stale recording leaves the hook tests answering from old answers
  run answers "$CARGO" test -q --manifest-path "$D/../crates/ticketboard/Cargo.toml" answer
else
  echo "skip  answers: cargo is not installed."; skipped="$skipped (answers skipped)"
fi
[ -z "$failed" ] && { echo "ALL CHECKS PASSED$skipped"; exit 0; }
echo "FAILED:$failed"; exit 1
