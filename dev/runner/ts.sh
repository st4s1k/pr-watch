# ts.sh: node for the checks that are still TypeScript (devboard/check.sh): the first node that runs .ts files (22.18 or
# newer), on PATH, else Homebrew's, else nvm's newest. Sourced by devboard/check.sh (find_node). The runner starts no node.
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
