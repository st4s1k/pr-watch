#!/bin/bash
# check.sh [--no-update] [tests] [types] [plugin] [readers] [runner] [window] [strings]: the dev board's checks in one, all seven unless
# some are named: its tests and the settle mod's (claude plugin test), the type check (tsc -p devboard --noEmit: TypeScript 7, the native
# compiler; the .ts parts in runner/ts/, usage/, hooks/ and pictures/ too), the plugin check of both (claude plugin validate),
# the Python left (readers: no .py under dev/ but the kept ones of specs/ts-kept.txt, DECISIONS "The dev side is
# TypeScript", then their tests, Python's unittest, tests/test_*.py) and the runner's parts in TypeScript (runner: node --test,
# runner/ts/tests/*.test.mjs; the plugin's tests cannot import from outside devboard/), the board's window (window: cargo nextest run
# and cargo test --doc in board-window/, the Rust program the Devboard app opens: the full suite; the runner takes the cargo lock for it, builders run
# their own tests by name; a failed test reruns once alone, and one that then passes is named in flaky.log) and the personal and company
# strings check PR Watch's tests run (strings: tests/strings.sh, also run by the commit hook).
# Before the checks, once a day and only when online, tsc is updated to TypeScript's latest release (npm install -g
# typescript@<latest>; when it last looked: state/.tsc-updated); never during a check, and offline it waits for the
# next run. A failed check says so with the end of its output; a failed type check names the TypeScript version that
# raised it. Each test part (tests, readers, runner, window) runs with a temp folder of its own (TMPDIR): a process or a folder
# it left behind fails the run, is named and is stopped or deleted (devboard/leftovers.sh). Exits 0 when every check
# passed. --no-update: no look at npm. A clone has no .claude-plugin/types (Claude Code writes them when it loads the
# plugin): the type check then uses the repo's copy, devboard/plugin-types/.
set -u
D=$(cd "$(dirname "$0")" && pwd)    # the board's folder (devboard/)
T=$(dirname "$D")                   # the tools root
MARK="$T/state/.tsc-updated"
. "$T/runner/ts.sh"                 # find_node: the runner's own way to node
. "$D/leftovers.sh"                 # left_behind: what a test part left in its temp folder

tsc_version() { tsc --version 2>/dev/null | awk '{print $NF}'; }

update_tsc() {                      # at most once a day; offline or a failed install keeps the tsc there is
  [ -n "$(find "$MARK" -mtime -1 2>/dev/null)" ] && return 0
  local latest have
  latest=$(npm view typescript version --fetch-timeout=10000 --fetch-retries=0 2>/dev/null) || return 0
  [ -n "$latest" ] || return 0
  have=$(tsc_version)
  if [ "$latest" != "$have" ]; then
    npm install -g "typescript@$latest" --silent >/dev/null 2>&1 || { echo "tsc: the update to $latest failed: $have stays"; return 0; }
    echo "tsc updated: ${have:-none} -> $(tsc_version)"
  fi
  mkdir -p "$(dirname "$MARK")" && touch "$MARK"
}

python_left() {                     # no .py under dev/ (files git sees) but the kept ones; then their tests
  local extra
  extra=$(git -C "$T" ls-files --cached --others --exclude-standard --full-name -- '*.py' \
    | while IFS= read -r p; do [ -e "$T/../$p" ] && echo "$p"; done | grep -vxF -f "$T/specs/ts-kept.txt")
  if [ -n "$extra" ]; then
    echo "new Python in dev/: write it in TypeScript (DECISIONS: the dev side is TypeScript; the kept ones: specs/ts-kept.txt):"
    printf '%s\n' "$extra"
    return 1
  fi
  /usr/bin/python3 -m unittest discover -s "$D/tests" -p 'test_*.py'
}

flaky_log() {                       # the real flaky.log: also from a worktree (the main checkout's dev/state)
  [ -n "${PRW_FLAKY_LOG:-}" ] && { echo "$PRW_FLAKY_LOG"; return; }
  local common; common=$(git -C "$T" rev-parse --path-format=absolute --git-common-dir 2>/dev/null) || { echo "$T/state/flaky.log"; return; }
  echo "$(dirname "$common")/dev/state/flaky.log"
}

window_tests() {                    # nextest + doctests, as everywhere (DECISIONS: Rust tests run under nextest everywhere)
  local cargo="${CARGO:-$HOME/.cargo/bin/cargo}" m="$T/board-window/Cargo.toml" out tests filter t
  out=$(mktemp "${TMPDIR:-/tmp}/window-nextest.XXXXXX")
  if "$cargo" nextest run --manifest-path "$m" >"$out" 2>&1; then cat "$out"
  else                              # the tests it named run once more, alone (the maintainer, 2026-11-05): one that passes then is a flake
    cat "$out"
    tests=$(sed -nE 's/^ *(FAIL|TIMEOUT|SIGTERM|SIGKILL|SIGSEGV|ABORT|EXEC-FAIL) +\[[^]]*\] +(\( *[0-9]+\/[0-9]+\) +)?([^ ]+ [^ ]+).*$/\3/p' "$out" | sort -u)
    rm -f "$out"
    [ -n "$tests" ] || return 1
    filter=""
    while read -r t; do filter="${filter:+$filter | }(binary_id(=${t% *}) & test(=${t#* }))"; done <<< "$tests"
    echo "rerunning $(echo "$tests" | wc -l | tr -d ' ') failed test(s) alone"
    "$cargo" nextest run --manifest-path "$m" --no-fail-fast -E "$filter" || return 1
    mkdir -p "$(dirname "$(flaky_log)")"
    while read -r t; do
      echo "$(date '+%Y-%m-%d %H:%M') $(git -C "$T" rev-parse --short=7 HEAD) ${t% *}::${t#* }" >> "$(flaky_log)"
    done <<< "$tests"
    echo "flaky, passed alone: named in flaky.log"
  fi
  rm -f "$out"
  "$cargo" test --doc --manifest-path "$m"
}

run_check() {                       # run_check <name> <command...>: its output kept, its end shown when it fails
  local name=$1 out rc; shift
  out=$("$@" 2>&1); rc=$?
  if [ $rc = 0 ]; then echo "ok    $name"; return 0; fi
  echo "FAIL  $name$( [ "$name" = types ] && echo " (TypeScript $(tsc_version))")"
  printf '%s\n' "$out" | tail -25 | sed 's/^/      /'
  return 1
}

own_types() {                       # no types from Claude Code here: the repo's copy, never over what is there
  local t="$D/.claude-plugin/types" v
  [ -f "$t/tsconfig.json" ] || [ ! -f "$D/plugin-types/tsconfig.json" ] && return 0
  mkdir -p "$t" && cp -R "$D/plugin-types/." "$t/" && echo '*' > "$t/.gitignore" || return 0
  v=$(sed -n '1s/^.*Claude Code \([0-9][^ ]*\)\.$/\1/p' "$t/claude-code/index.d.ts" 2>/dev/null)
  echo "      types: none from Claude Code here; the repo's copy, from Claude Code ${v:-?}"
}

update=1; picked=()
for a in "$@"; do
  case "$a" in
    --no-update) update="" ;;
    tests|types|plugin|readers|runner|window|strings) picked+=("$a") ;;
    *) sed -n '2,17p' "$0"; exit 2 ;;
  esac
done
[ ${#picked[@]} = 0 ] && picked=(tests types plugin readers runner window strings)
[ -n "$update" ] && update_tsc

# the test parts' temp folders, one each; pwd -P: the folder as their processes see it (/private/var)
RUN=$(mktemp -d "${TMPDIR:-/tmp}/devboard-check.XXXXXX") && RUN=$(cd "$RUN" && pwd -P) || exit 1
trap 'left_stop $(left_pids "$RUN"); rm -rf "$RUN"' EXIT   # also after Ctrl-C
trap 'exit 130' INT TERM
tmp_for() { mkdir "$RUN/$1" && echo "$RUN/$1"; }

failed=""
for c in "${picked[@]}"; do
  case "$c" in
    tests) TMPDIR=$(tmp_for tests) run_check tests sh -c 'claude plugin test "$1" && claude plugin test "$2"' _ "$D" "$T/settle-mod" ;;
    types) own_types; run_check types tsc -p "$D" --noEmit ;;
    plugin) run_check plugin sh -c 'claude plugin validate "$1" && claude plugin validate "$2"' _ "$D" "$T/settle-mod" ;;
    readers) TMPDIR=$(tmp_for readers) run_check readers python_left ;;
    strings) run_check strings "$T/../tests/strings.sh" ;;
    window) TMPDIR=$(tmp_for window) run_check window window_tests ;;
    runner) TMPDIR=$(tmp_for runner) run_check runner \
      "$(find_node || echo node)" --no-warnings --test "$T"/runner/ts/tests/*.test.mjs ;;
  esac || failed="$failed $c"
  [ -d "$RUN/$c" ] && { left_behind "$c" "$RUN/$c" || failed="$failed $c-left-behind"; }
done
[ -z "$failed" ] && { echo "ALL BOARD CHECKS PASSED (TypeScript $(tsc_version))"; exit 0; }
echo "FAILED:$failed"; exit 1
