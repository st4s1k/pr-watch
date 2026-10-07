# common.sh: what the runners share, sourced by run-queue.sh (the feature and bug runners, the tests job, the errors
# loop, the watchdog) and runner/tools-runner.sh (the tools runner): the log line, git without its SSH noise, one
# headless Claude session, and the waits before one starts. The script that sources it sets first:
#   T     the tools root                  S    its state/            LOG  state/queue.log
#   REPO  ~/Workspace/pr-watch            LANE "" (the feature runner), bugs or tools: its sessions' settings
#   TAG   the start of its queue.log lines ("", "[bugs] ", "[tools] ", "errors: ")
# and may set SESSION_DIR, the folder a session runs in (REPO when not set; the tools runner: its worktree), and STOP,
# the file that ends its loop after its item (nap wakes on it). The session and the waits themselves are TypeScript
# (runner/ts/session.ts, waits.ts, hold.ts), run by node through ts (runner/ts.sh).
# macOS /bin/bash 3.2: no associative arrays, no ${var,,}, no mapfile.

say() { echo "$(date '+%Y-%m-%d %H:%M') $TAG$*" | tee -a "$LOG"; }
quiet_git() {                       # git, without the SSH warnings; git's own exit status
  local out rc; out=$(git "$@" 2>&1); rc=$?
  [ -n "$out" ] && printf '%s\n' "$out" | grep -v 'post-quantum\|store now\|upgraded'
  return $rc
}
. "$T/runner/ts.sh"                 # ts: the runner's parts in TypeScript (runner/ts/), by node

answered() {                        # answered <file> <command> <args>: ts <command> <args> until node answered in <file>
  local rc                          # (or began to: a session that started is never run again). Node failing before:
  while :; do                       # said once (ts), again in 2 min; a wrong call (2) is not tried again
    ts "${@:2}"; rc=$?
    [ $rc = 0 ] || [ $rc = 2 ] || [ -s "$1" ] && return 0
    sleep 120
  done
}

session() {                         # session <prompt file or text> <label>: one headless Claude session (runner/ts/session.ts:
  local end                         # once ready; cut off by the network or a Pause, it goes on in the same session; the
  end=$(mktemp "${TMPDIR:-/tmp}/session.XXXXXX")   # lane's model, effort and workflows). Sets RESULT, its last READY,
  answered "$end" session "$2" "${SESSION_DIR:-$REPO}" "$end" "$1"   # WAITING, FAILED or PARKED line; LAST_OUT, its
                                    # answer file; CUT: limited, offline or both
  { IFS= read -r LAST_OUT; IFS= read -r RESULT; IFS= read -r CUT; } < "$end"
  rm -f "$end"
}

limited() {                         # the last session stopped on the account's usage limit (the week's or the 5 h window's)
  case " ${CUT:-} " in *" limited "*) return 0 ;; esac; return 1
}
offline() {                         # the last session died on the network, the API or its login (no network, VPN off, an
  case " ${CUT:-} " in *" offline "*) return 0 ;; esac; return 1   # outage, "Not logged in")
}

ready() {                           # ready [file]: returns once a Claude session may start (runner/ts/waits.ts: not paused,
  until ts ready "${1:-}"; do       # not stopping now, the health check green); 1 when that file came (a loop's STOP).
    [ -n "${1:-}" ] && [ -f "$1" ] && return 1   # Node failing: said once (ts), again in 2 min
    sleep 120
  done
  [ -z "${1:-}" ] || [ ! -f "$1" ]
}

HELD=""                             # the lock this shell holds (hold): its sessions may start while stopping now
hold() {                            # hold <lock folder>: one step at a time (runner/ts/hold.ts: the ship lock, the tools'
  until ts hold "$1" "$$"; do sleep 120; done   # land lock; a holder that is gone lets go; none taken while stopping
  HELD=$1                           # now). Its pid: the runner's own process (bash 3.2 has no BASHPID)
}
let_go() { rm -rf "$1"; HELD=""; }

nap() {                             # nap <seconds> [file]: sleeps, 30 s at a time; $STOP (or that file) ends it early
  local f=${2:-${STOP:-}} n=$(( ($1 + 29) / 30 ))   # (runner/ts/waits.ts). Node failing: the same wait here, as the
  ts nap "$1" "$f" && return 0      # loops wait on nap while node is away (its twin in bash)
  while [ $n -gt 0 ] && [ ! -f "$f" ]; do sleep 30; n=$((n - 1)); done
}
