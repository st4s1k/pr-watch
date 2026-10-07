# stop.sh: Stop and Start on the dev board, beside Pause (the maintainer, 2026-10-07: "a [ Stop ] button, which would
# also be a graceful shutdown of all devboard operations and sessions, different from pause ... Stop/Start would be a
# bit more agressive, terminal, still graceful"). Sourced by run-queue.sh (T, S, W, LOG, say, tests_state,
# save_queue).
#   stop_all now|after   writes state/STOPPED, then the end runs in tmux pr-watch-stop (the caller never waits)
#   stop_wait            the end: waits as Stop asked, then every loop ends, then what is left of the runners' sessions
#   start_again          Start, before run-queue.sh start starts everything: the stop is over
# Stop now: no Claude session and no push starts any more (runner/ts/waits.ts, hold.ts); a push or release under way (the
# ship lock, with a session it needs) or a tools merge (its land lock) finishes; then every loop ends (the three runners, the tests job and its
# suite, the errors loop, the health loop, the watchdog) and every runner session with it, not kept for a resume.
# After the current items: each loop finishes its item and ends by itself, then the same.
# state/STOPPED: "<time> now|after", a "waits: <what>" line for each wait, "ending" and "ended <time>" at the end.
# Kept: the queues (the inbox items a killed build had taken are pushed), the inbox, the logs, the branches; what a
# build left uncommitted goes on a new branch stopped/<folder>-<time>, so the next build starts clean. Never touched:
# the maintainer's own sessions (only a "claude -p" whose pid a runner wrote in sessions/*.pid, and the runners' own
# tmux sessions).

stopping_now() {                    # Stop now was pressed (state/STOPPED, its first line "<time> now"); runner/ts/waits.ts
  [ "$(sed -n '1s/^[^ ]* //p' "$S/STOPPED" 2>/dev/null)" = now ]   # reads it the same way (stopsNow), for ready and hold
}

LOOPS="pr-watch-queue pr-watch-bugs pr-watch-tools-runner pr-watch-tests pr-watch-errors pr-watch-watchdog"
BUILDS="pr-watch-dev pr-watch-bugs pr-watch-fix pr-watch-bugfix"   # the runners' build folders under ~/Workspace

stop_all() {                        # stop_all now|after: pressed again before the end, the latest way counts
  local TAG="stop: "
  case "${1:-}" in now|after) ;; *) echo "run-queue.sh stop-all now|after"; return 2 ;; esac
  grep -q '^ended ' "$S/STOPPED" 2>/dev/null && { echo "stopped already: run-queue.sh start starts everything"; return 0; }
  printf '%s %s\n' "$(date '+%Y-%m-%dT%H:%M:%S')" "$1" > "$S/STOPPED"
  if [ "$1" = now ]; then
    say "Stop pressed (now): a push, a release or a tools merge under way finishes, then everything ends"
  else
    touch "$S/STOP" "$S/STOP-bugs" "$S/STOP-tools"   # each runner ends after its item
    say "Stop pressed (after the current items): each loop finishes its item, then everything ends"
  fi
  tmux has-session -t pr-watch-stop 2>/dev/null || tmux new-session -d -s pr-watch-stop "LANE= $T/run-queue.sh stop-wait"
  echo "stopping $( [ "$1" = now ] && echo now || echo "after the current items") (state/STOPPED)"
}

under_way() {                       # what Stop now lets finish: a push or release (the ship lock), a tools merge (its lock)
  local l p out=""
  for l in "ship.lock:a push or release" "tools-land.lock:a tools merge"; do
    p=$(cat "$S/.${l%%:*}/pid" 2>/dev/null)
    [ -n "$p" ] && kill -0 "$p" 2>/dev/null && out="${out:+$out, }${l#*:}"
  done
  [ -n "$out" ] && echo "$out under way"
}

still_on() {                        # what After the current items waits for: each loop that has not ended yet
  local s out=""
  for s in $LOOPS; do
    tmux has-session -t "$s" 2>/dev/null || continue
    case "$s" in pr-watch-queue) s="the runner" ;; pr-watch-bugs) s="the bug runner" ;; pr-watch-tools-runner) s="the tools runner" ;;
      pr-watch-tests) s="the tests job" ;; pr-watch-errors) s="the errors loop" ;; *) s="the watchdog" ;; esac
    out="${out:+$out, }$s"
  done
  [ -n "$out" ] && echo "$out, on their items"
}

stop_wait() {                       # the end (tmux pr-watch-stop): a restart under way starts no runner again; each wait
  local TAG="stop: " what said=""   # is said once, in STOPPED and queue.log; after Start it ends nothing
  tmux kill-session -t pr-watch-restart 2>/dev/null; rm -f "$S"/.restart-* "$S/.restarting"
  while [ -f "$S/STOPPED" ]; do
    if stopping_now; then what=$(under_way); else what=$(still_on); fi
    [ -z "$what" ] && { end_all; return 0; }
    [ "$what" = "$said" ] || { echo "waits: $what" >> "$S/STOPPED"; say "waits: $what"; said=$what; }
    sleep 5
  done
}

ours() {                            # ours <pid file>: its pid is still the runner's session: a "claude -p" that started
  local p age run                   # before the file was written (a pid used again later is someone else's)
  p=$(cat "$1" 2>/dev/null)
  case "$(ps -o command= -p "$p" 2>/dev/null)" in "claude -p "*|*"/claude -p "*) ;; *) return 1 ;; esac
  age=$(( $(date +%s) - $(stat -f %m "$1") ))
  run=$(ps -o etime= -p "$p" | awk -F'[-:]' '{s = $NF + $(NF-1) * 60; if (NF > 2) s += $(NF-2) * 3600; if (NF > 3) s += $(NF-3) * 86400; print s}')
  [ "${run:-0}" -ge $((age - 2)) ]   # etime: [[days-]hours:]minutes:seconds
}

end_sessions() {                    # the runners' Claude sessions still alive (sessions/*.pid): ended, not kept for a
  local f p left="" alive n=0       # resume; then up to 10 s for them to be gone
  for f in "$T"/sessions/*.pid; do
    [ -f "$f" ] || continue
    p=$(cat "$f" 2>/dev/null)
    ours "$f" && kill "$p" 2>/dev/null && left="$left $p"
    rm -f "$f"
  done
  while [ -n "$left" ] && [ $n -lt 10 ]; do
    alive=""; for p in $left; do kill -0 "$p" 2>/dev/null && alive="$alive $p"; done
    left=$alive; n=$((n + 1)); [ -n "$left" ] && sleep 1
  done
  return 0
}

keep_work() {                       # keep_work <folder> [name]: what a build left uncommitted there goes on a new branch
  local d=$1 b                      # stopped/<name>-<time> made at its HEAD; the folder is left clean for the next build
  [ -d "$d" ] || return 0
  git -C "$d" rebase --abort >/dev/null 2>&1   # a rebase settled halfway: its commit stays as it was
  [ -n "$(git -C "$d" status --porcelain 2>/dev/null)" ] || return 0
  b="stopped/${2:-${d##*/}}-$(date +%Y%m%d-%H%M%S)"
  if git -C "$d" checkout -q -b "$b" && git -C "$d" add -A \
     && git -C "$d" commit -q --no-verify -m "Stopped by you: what the session left uncommitted"; then
    say "kept what ${d##*/} had uncommitted: branch $b"
  else
    say "could not keep what ${d##*/} had uncommitted (git -C $d status)"
  fi
  git -C "$d" checkout -q --detach 2>/dev/null
  return 0
}

end_all() {                         # every loop ends, then what is left of the runners' sessions; the queue items a killed
  local s d f="$S/tools-flight.json"   # build had taken and its work are kept; the tests job and the tools' In flight say
  echo "ending" >> "$S/STOPPED"        # nothing runs
  for s in $LOOPS pr-watch-health; do tmux kill-session -t "$s" 2>/dev/null; done
  end_sessions
  for s in "$S/.queue-base" "$S/.queue-base-bugs"; do   # its base: the inbox items applied to WORK.md (run-queue.sh loop)
    [ -f "$s" ] && save_queue "$(cat "$s")"; rm -f "$s"
  done
  for d in $BUILDS; do keep_work "$W/$d"; done
  keep_work "$T.wt/runner" tools
  tests_state off
  grep -q '"by": "runner"' "$f" 2>/dev/null && grep -qE '"stage": "(build|check)"' "$f" \
    && /usr/bin/python3 "$T/runner/tools-flight.py" clear   # the tools runner builds it again at Start
  echo "ended $(date '+%Y-%m-%dT%H:%M:%S')" >> "$S/STOPPED"
  say "everything ended (stopped by you); Start (run-queue.sh start) starts it all again"
}

start_again() {                     # Start: the stop ends. An end that runs finishes first (up to a minute); then STOPPED,
  local TAG="stop: " n=0            # the STOP files and a Pause go; run-queue.sh start starts the rest, and each
  while grep -qx 'ending' "$S/STOPPED" && ! grep -q '^ended ' "$S/STOPPED" && [ $n -lt 60 ]; do   # interrupted item
    sleep 1; n=$((n + 1))           # is built again from scratch
  done
  tmux kill-session -t pr-watch-stop 2>/dev/null
  rm -f "$S/STOPPED" "$S/STOP" "$S/STOP-bugs" "$S/STOP-tools" "$S/PAUSED"
  say "Start pressed: everything starts again"
}
