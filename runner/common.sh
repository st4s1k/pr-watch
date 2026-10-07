# common.sh: what the runners share, sourced by run-queue.sh (the feature and bug runners, the tests job, the errors
# loop, the watchdog) and runner/tools-runner.sh (the tools runner): the log line, git without its SSH noise, one
# headless Claude session, and the waits before one starts. The script that sources it sets first:
#   T     the tools root                  S    its state/            LOG  state/queue.log
#   REPO  ~/Workspace/pr-watch            LANE "" (the feature runner), bugs or tools: its sessions' settings
#   TAG   the start of its queue.log lines ("", "[bugs] ", "[tools] ", "errors: ")
# and may set SESSION_DIR, the folder a session runs in (REPO when not set; the tools runner: its worktree), and STOP,
# the file that ends its loop after its item (nap wakes on it).
# macOS /bin/bash 3.2: no associative arrays, no ${var,,}, no mapfile.

say() { echo "$(date '+%Y-%m-%d %H:%M') $TAG$*" | tee -a "$LOG"; }
quiet_git() {                       # git, without the SSH warnings; git's own exit status
  local out rc; out=$(git "$@" 2>&1); rc=$?
  [ -n "$out" ] && printf '%s\n' "$out" | grep -v 'post-quantum\|store now\|upgraded'
  return $rc
}

session() {                         # session <prompt file or text> <label>: runs one headless session, prints its last line.
  local start out prompt=$1 sid="" cuts=0 model effort flows   # It starts once ready; one the network or a Pause cut
  start=$(date -u +%Y-%m-%dT%H:%M:%SZ); mkdir -p "$T/sessions"   # off goes on in the same session when it is green again
  read -r model effort flows <<<"$(/usr/bin/python3 "$T/runner/settings.py" "$LANE" --says-default)"   # (at most 6 times). Its model,
  [ "$model" = default ] && model=""  # effort and workflows: the dev board's for this lane (state/sessions.json), read
  [ "$effort" = default ] && effort=""   # ("default": no --model, no --effort, Claude Code's own)
  if [ "$flows" = on ] && [ "$2" = build ]; then   # once: a session keeps them to its end
    prompt="$prompt

$(workflows_note)"
  fi
  while :; do
    ready
    out="$T/sessions/$(date +%Y%m%d-%H%M%S)-$2.txt"
    printf '%s\n%s\n' "${model:-default} · ${effort:-default} · workflows ${flows:-off}" "${LANE:-runner}" > "$out.how"   # the
    # dev board's Watch names it; with the lane, its "default (Opus 5.5)" and "default (xhigh)" find what live.py saw
    # (<answer>.model, <answer>.effort)
    (cd "${SESSION_DIR:-$REPO}" && sh -c 'echo $$ > "$0"; exec "$@"' "$out.pid" \
       claude -p "$prompt" ${sid:+--resume "$sid"} ${model:+--model "$model"} --permission-mode auto ${effort:+--effort "$effort"} \
       --output-format stream-json --verbose \
       2>>"$out.err" | /usr/bin/python3 "$T/runner/live.py" "$out" "$2")            # each step live: live.log, the tmux pane
    rm -f "$out.pid"                                                                  # (the pid: Pause ends it)
    RESULT=$(grep -E '^(READY|WAITING|FAILED|PARKED) ' "$out" | tail -1); LAST_OUT=$out   # PARKED: the tools runner's
    [ -n "$RESULT" ] && break
    { [ -f "$S/PAUSED" ] || offline; } && [ "$cuts" -lt 6 ] && [ -s "$out.sid" ] || break
    cuts=$((cuts + 1)); sid=$(head -1 "$out.sid")
    say "  $2 session cut off ($( [ -f "$S/PAUSED" ] && echo "paused by you" || echo "the network, the API or the login")): it goes on in the same session when it is green"
    prompt="You were cut off mid-work ($( [ -f "$S/PAUSED" ] && echo "the maintainer paused the runners" || echo "the network or Claude's servers dropped")); it is back now. A step of yours may have been stopped halfway (a command, an edit, a commit): look at the state of your folder first, then go on with your task from where you were. End as your task says, with its one last line."
    [ -f "$S/PAUSED" ] || sleep 60  # the API dropped with the network up: not at once
  done
  say "  $2 session: ${RESULT:-no result line (see $out)} · $(/usr/bin/python3 "$T/usage/usage.py" --since "$start") · $(head -1 "$out.how")"
}

workflows_note() {                  # the build prompt's words when the dev board turned workflows on for this lane
  printf '%s' "WORKFLOWS ON, overrides step 4's \"No Workflow tool\" for the review only (the maintainer, 2026-10-06: \"yes and it should be a part of the dashboard session configuration alonside model, effort, and workflows toggle\"; he turned it on in the dev board): run step 4's review as ONE workflow: 3 or 4 reviewers at once on the diff (correctness and edge cases; clean code and the house rules; docs and the tour; tests), then one more that checks their findings against the code and keeps only the real ones. Fix what it keeps (at most two rounds). No other workflow anywhere in your task."
}

ready() {                           # ready [file]: returns once a Claude session may start: not paused by the maintainer
  local why said=""                 # (PAUSED, the dev board's Pause), not stopping now (Stop now, runner/stop.sh; a step
  while :; do                       # that holds a lock goes on: it finishes first) and the health check green
    [ -n "${1:-}" ] && [ -f "$1" ] && return 1   # (runner/health.py; tmux pr-watch-health); 1 when that file came: a
    if stopping_now && [ -z "$HELD" ]; then why="Stop now pressed: no Claude session starts"   # loop's STOP. Never
    elif [ -f "$S/PAUSED" ]; then why="paused by you: no Claude session starts until Resume"   # "stopping": the watchdog's word
    elif ! why=$(/usr/bin/python3 "$T/runner/health.py" --cached 90); then why="paused: ${why#red: }; goes on by itself when green"
    else [ -n "$said" ] && say "resumed: nothing paused, the health check is green"; return 0; fi
    [ "$why" = "$said" ] || say "$why"; said=$why
    sleep 30
  done
}

limited() {                         # the last session stopped on the account's usage limit (the week's or the 5 h window's)
  tail -5 "$LAST_OUT" "$LAST_OUT.err" 2>/dev/null | grep -q -i "usage limit\\|hit your .*limit\\|limit reached\\|rate limit"
}

offline() {                         # the last session died on the network, the API or its login (no network, VPN off, an
  tail -q -n 3 "$LAST_OUT" "$LAST_OUT.err" 2>/dev/null \
    | grep -q -i "can't reach the api\\|ENOTFOUND\\|ECONNRESET\\|ETIMEDOUT\\|overloaded\\|network\\|not logged in"
}                                   # outage; "Not logged in" after the VPN dropped, 2026-10-06: the maintainer "retry on it too")

stopping_now() {                    # the dev board's Stop now was pressed (state/STOPPED, its first line "<time> now"):
  [ "$(sed -n '1s/^[^ ]* //p' "$S/STOPPED" 2>/dev/null)" = now ]   # nothing new starts, everything ends (runner/stop.sh)
}

HELD=""                             # the lock this shell holds (hold): its sessions may start while stopping now
hold() {                            # hold <lock folder>: one step at a time (the ship lock: the two runners and a doctor take
  local p                           # turns to push and release); a holder that is gone lets go. While stopping now none is
  while :; do                       # taken: a step under way finishes, then the stop ends everything (runner/stop.sh)
    if ! stopping_now && mkdir "$1" 2>/dev/null; then
      echo "$$" > "$1/pid"          # the runner's own process: bash 3.2 has no BASHPID
      stopping_now || { HELD=$1; return 0; }
      rm -rf "$1"                   # Stop now came this moment: let go again
    fi
    p=$(cat "$1/pid" 2>/dev/null)
    [ -n "$p" ] && ! kill -0 "$p" 2>/dev/null && { rm -rf "$1"; continue; }   # its holder is gone
    sleep 5
  done
}
let_go() { rm -rf "$1"; HELD=""; }

nap() {                             # nap <seconds> [file]: sleeps, 30 s at a time; $STOP (or that file) ends it early
  local n=$(( ($1 + 29) / 30 ))
  while [ $n -gt 0 ] && [ ! -f "${2:-$STOP}" ]; do sleep 30; n=$((n - 1)); done
}
