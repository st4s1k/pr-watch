# ts.sh: the runner's parts in TypeScript (runner/ts/), from bash: node found, one part run. Sourced by run-queue.sh
# (ts needs T, S, LOG and say: common.sh; it hands the part T, S, LOG, TAG, DEV, REPO and TEST) and devboard/check.sh;
# board/progress.py asks find_node too. The runner moves to TypeScript one part at a time (specs/runner-typescript.md):
# a part that moved is a command of runner/ts/cli.mjs, and the bash that called it calls ts instead.
# macOS /bin/bash 3.2: no associative arrays, no ${var,,}, no mapfile.

NODE=""                             # node, found at the first ts
TS_SAID=""                          # the last trouble ts said: not said again until it changes or a part runs well

runs_ts() {                         # runs_ts <node>: it runs .ts files as they are (node 22.18 and up)
  case "$("$1" -p 'process.features.typescript' 2>/dev/null)" in strip|transform) return 0 ;; esac
  return 1
}

nvm_nodes() {                       # nvm's nodes, newest first: v24 before v9, by number, not by name
  ls -d "$HOME"/.nvm/versions/node/v*/bin/node 2>/dev/null \
    | awk '{ v = $0; sub(/\/bin\/node$/, "", v); sub(/.*\/v/, "", v); split(v, n, ".")
             printf "%06d%06d%06d %s\n", n[1], n[2], n[3], $0 }' | sort -r | cut -d' ' -f2-
}

find_node() {                       # the first node that runs .ts files: on PATH, else Homebrew's, else nvm's newest;
  local p                           # 1 when there is none
  while IFS= read -r p; do
    [ -n "$p" ] && [ -x "$p" ] && runs_ts "$p" && { echo "$p"; return 0; }
  done <<EOF
$(command -v node)
/opt/homebrew/bin/node
/usr/local/bin/node
$(nvm_nodes)
EOF
  return 1
}

first_error() {                     # first_error <stderr file>: node's error line or usage line, else its first line
  { grep -m1 -E '^[A-Za-z]*Error|^usage' "$1" || grep -m1 . "$1"; } | cut -c1-200
}

ts_say() {                          # ts_say <trouble>: one queue.log line; the same trouble again is not said again
  [ "$1" = "$TS_SAID" ] || say "  $1"
  TS_SAID=$1
}

ts() {                              # ts <command> <args>: that part of the runner, by node (runner/ts/cli.mjs); its own
  local err rc                      # exit status; a failure says its first error in queue.log
  [ -n "$NODE" ] || NODE=$(find_node) || {
    ts_say "no node that runs TypeScript (22.18 or newer): the runner's parts in TypeScript do not run"; return 1
  }
  err=$(mktemp "${TMPDIR:-/tmp}/ts.XXXXXX")
  T=$T S=${S:-} LOG=${LOG:-} TAG=${TAG:-} DEV=${DEV:-} REPO=${REPO:-} TEST=${TEST:-} \
    "$NODE" --no-warnings "$T/runner/ts/cli.mjs" "$@" 2>"$err"; rc=$?   # the part gets the runner's folders
  if [ $rc = 0 ]; then TS_SAID=""
  else ts_say "$1 failed in node ($rc): $(first_error "$err")"
  fi
  [ $rc = 127 ] && NODE=""          # that node is gone (an nvm update): the next ts looks again
  rm -f "$err"
  return $rc
}
