# ts.sh: node for the runner, whose code is TypeScript (runner/ts/), run by node as it is: the first node that runs
# .ts files (22.18 or newer), on PATH, else Homebrew's, else nvm's newest. Sourced by run-queue.sh and
# runner/tools-runner.sh (run_node, which needs T) and devboard/check.sh (find_node); board/progress.py asks find_node
# too (specs/runner-typescript.md).
# macOS /bin/bash 3.2: no associative arrays, no ${var,,}, no mapfile.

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

run_node() {                        # run_node <args>: node runs runner/ts/cli.mjs <args> (the runner's command); its exit
  local node tag                    # status. No node that runs .ts files: said in queue.log and on the tmux pane, 1
  node=$(find_node) || {
    case "${LANE:-}" in bugs) tag="[bugs] " ;; testfix) tag="[testfix] " ;; tools) tag="[tools] " ;; *) tag="" ;; esac
    mkdir -p "$T/state"
    echo "$(date '+%Y-%m-%d %H:%M') ${tag}no node that runs TypeScript (22.18 or newer): ${1:-it} did not run" \
      | tee -a "$T/state/queue.log"
    return 1
  }
  "$node" --no-warnings "$T/runner/ts/cli.mjs" "$@"   # bash stays its parent: the board finds run-queue.sh <command>
}                                   # in ps
