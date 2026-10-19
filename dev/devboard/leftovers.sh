# leftovers.sh, sourced by check.sh: what a test part left behind in the temp folder it ran with (its TMPDIR). A
# process whose command names the folder, or that works in it, is said and stopped; whatever is still in the folder
# is said. The maintainer, 2026-10-14: "yes" to ending six runner loops a test run had left going for hours, and to
# this check.

cwd_lines() {                       # lsof's p<pid> / n<folder> lines; without lsof, from /proc (Linux)
  if command -v lsof >/dev/null 2>&1; then lsof -nP -d cwd -Fpn 2>/dev/null; return 0; fi
  local d p
  for d in /proc/[0-9]*; do
    p=$(readlink "$d/cwd" 2>/dev/null) && printf 'p%s\nn%s\n' "${d#/proc/}" "$p"
  done
  return 0
}

left_pids() {                       # left_pids <folder>: the pids of the processes in it, check.sh's own excepted
  local f=$1 procs cwds
  procs=$(ps -axww -o pid=,command=)                 # read first: the awk below names the folder too
  cwds=$(cwd_lines)                                  # each process's working folder: p<pid>, then n<folder>
  { printf '%s\n' "$procs" | awk -v f="$f" 'index($0, f "/") || index($0 " ", f " ") {print $1}'
    printf '%s\n' "$cwds" | awk -v f="$f/" '/^p/ {p = substr($0, 2)} /^n/ && index(substr($0, 2) "/", f) == 1 {print p}'
  } | sort -un | grep -vx "$$"
}

left_stop() {                       # left_stop <pid>...: asked to end, killed when still there 2 s later
  [ $# = 0 ] && return 0
  kill -TERM "$@" 2>/dev/null
  for _ in 1 2 3 4; do
    kill -0 "$@" 2>/dev/null || return 0               # true while any one is still there
    sleep 0.5
  done
  kill -KILL "$@" 2>/dev/null
  return 0
}

left_behind() {                     # left_behind <part> <folder>: what <part> left there, said and stopped; 1 if any
  local part=$1 f=$2 pids names p inside
  pids=$(left_pids "$f")
  names=$(ls -A "$f" 2>/dev/null | grep -vx node-compile-cache)   # node's own cache, left by a real claude run
  [ -z "$pids$names" ] && return 0
  echo "FAIL  $part left behind"
  for p in $pids; do
    echo "      a process, stopped now: $(ps -ww -o command= -p "$p" 2>/dev/null | awk '{sub(/^[^ ]*\//, "")} 1' | cut -c1-200)"
  done
  left_stop $pids
  [ -n "$names" ] && printf '%s\n' "$names" | while IFS= read -r n; do   # with what is in it: says which test made it
    inside=$( [ -d "$f/$n" ] && ls -A "$f/$n" | head -6 | tr '\n' ' ' | sed 's/ $//')
    echo "      left in its temp folder: $n${inside:+ ($inside)}"
  done
  return 1
}
