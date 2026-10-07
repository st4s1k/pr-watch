# common.sh: what the runners share, sourced by run-queue.sh (the feature and bug runners, the tests job, the errors
# loop, the watchdog) and runner/tools-runner.sh (the tools runner): the log line, a loop run by node, one headless
# Claude session and how it ended, and a nap. The script that sources it sets first:
#   T     the tools root                  S    its state/            LOG  state/queue.log
#   REPO  ~/Workspace/pr-watch            LANE "" (the feature runner), bugs or tools: its sessions' settings
#   TAG   the start of its queue.log lines ("", "[bugs] ", "[tools] ", "errors: ")
# and may set SESSION_DIR, the folder a session runs in (REPO when not set), and STOP, the file that ends its loop after
# its item (nap wakes on it). The loops, the session and the waits themselves are TypeScript (runner/ts/buildloop.ts,
# toolsloop.ts, session.ts, waits.ts), run by node through ts (runner/ts.sh).
# macOS /bin/bash 3.2: no associative arrays, no ${var,,}, no mapfile.

say() { echo "$(date '+%Y-%m-%d %H:%M') $TAG$*" | tee -a "$LOG"; }
. "$T/runner/ts.sh"                 # ts: the runner's parts in TypeScript (runner/ts/), by node

answered() {                        # answered <file> <command> <args>: ts <command> <args> until node answered in <file>
  local rc                          # (or began to: a session that started is never run again). Node failing before:
  while :; do                       # said once (ts), again in 2 min; a wrong call (2) is not tried again
    ts "${@:2}"; rc=$?
    [ $rc = 0 ] || [ $rc = 2 ] || [ -s "$1" ] && return 0
    sleep 120
  done
}

run_loop() {                        # run_loop <words> <command> [args]: a runner's loop, by node until it ends (ts <command>
  local end rc how                  # [args] <end file>, which says "started", then stopped, done or stopping); the script
  end=$(mktemp "${TMPDIR:-/tmp}/loop.XXXXXX")   # then exits so (stopping: 1). Node failing before the loop began: said
  while :; do                       # once (ts), again in 2 min, and $STOP ends that wait with <words>; node failing after
    ts "${@:2}" "$end"; rc=$?       # it began: stopping, said (never run again: its item may be half built)
    [ $rc = 0 ] || [ $rc = 2 ] || [ -s "$end" ] && break
    nap 120
    [ -f "$STOP" ] && { rm -f "$STOP" "$end"; say "$1"; exit 0; }
  done
  how=$(cat "$end"); rm -f "$end"
  case "$how" in stopped|done) exit 0 ;; stopping) exit 1 ;; esac
  say "stopping: the loop failed in node (its error above in queue.log)"; exit 1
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

nap() {                             # nap <seconds> [file]: sleeps, 30 s at a time; $STOP (or that file) ends it early
  local f=${2:-${STOP:-}} n=$(( ($1 + 29) / 30 ))   # (runner/ts/waits.ts). Node failing: the same wait here, as the
  ts nap "$1" "$f" && return 0      # loops wait on nap while node is away (its twin in bash)
  while [ $n -gt 0 ] && [ ! -f "$f" ]; do sleep 30; n=$((n - 1)); done
}
