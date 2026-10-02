#!/bin/bash
# Controls the PR watcher (the LaunchAgent named by "label" in config.json).
#   pr-watch-ctl.sh status | run | events | log | notify-test
#                   pause [seconds]      no seconds: until you resume (also after a restart); seconds: a timed
#                                        pause, the watcher starts again by itself when it ends. Either way it
#                                        stays loaded: a pause stops the PR checks, never updates
#                   resume               and a check at once, as Check now (Manual: none)
#                   shutdown             stops everything (PR checks, reviews, updates): the job is disabled and
#                                        booted out, and stays off after a login or a restart until power-on
#                   power-on             loads it again and checks at once, as resume (Manual or paused: none)
#                   quit                 the app's Quit: shutdown (it stays off: the app's next start powers it on,
#                                        unless you had shut it down), every review session and the timer ended,
#                                        every dashboard of this install stopped
#                   reopen               the app's start: power-on when its Quit turned the watcher off, else nothing
#                   notify-on | notify-off
#                   auto-review-on [repo] | auto-review-off [repo]   automatic review by a coding agent
#                   auto-review-hours <from> <to>|on|off the working hours, local time, 24 h (08:00 19:00),
#                                                        or their switch (off: always working)
#                   auto-rebase-on | auto-rebase-off     Auto-rebase (bin/rebase.py): your PRs behind main rebased
#                                        and pushed by the watcher's check; on starts a check at once (not while
#                                        paused or off, nor in Manual)
#                   review-stop <repo> <pr>              a background review session (bin/background.py): ends its
#                                        pass now (claim released, lock dismissed), or closes its finished window
#                   review-now <repo> <pr>               puts that PR in the queue for a background review pass,
#                                        asks in press order, as its event would at any hour (nothing new,
#                                        size, daily limit say at once why it does not start); on a PR
#                                        queued already it sends it to the front (Go first)
#                   review-mine <repo> <pr>              a private review of your own PR (My PRs): nothing goes
#                                        to GitHub; its findings show on the dashboard's My PRs page
#                   queue-order <repo> <pr> [<repo> <pr> ...] | reset   your own order of the review queue (the
#                                        dashboard's drag); reset: back to the automatic order
# PR_WATCH_LAUNCHCTL replaces launchctl (the tests use a fake one).
HERE=$(cd "$(dirname "$0")" && pwd)
PY=/usr/bin/python3
export PATH="$(dirname "$(command -v gh 2>/dev/null || echo /opt/homebrew/bin/gh)"):/usr/bin:/bin:/usr/sbin:/sbin:$PATH"
LAUNCHCTL=${PR_WATCH_LAUNCHCTL:-launchctl}
export PR_WATCH_BY=${PR_WATCH_BY:-pr-watch-ctl}           # settings.log says who changed a setting
cfg() { "$PY" "$HERE/prwatch.py" get "$1"; }
LABEL=$(cfg label) || exit 1
STATE=$(cfg state_dir)
DOMAIN=gui/$(id -u)
PLIST=$HOME/Library/LaunchAgents/$LABEL.plist

loaded() { "$LAUNCHCTL" print "$DOMAIN/$LABEL" > /dev/null 2>&1; }
on_off() { [ -e "$STATE/$1" ] && echo off || echo on; }
paused() { "$PY" "$HERE/prwatch.py" pause-state; }
off() { "$PY" "$HERE/prwatch.py" off-state; }                   # "since <iso> by <shut down|quit>" while off
manual() { [ "$(cfg check_interval)" = 0 ]; }                   # check_interval 0: only Check now checks
hhmm() { date -j -u -f "%Y-%m-%dT%H:%M:%SZ" "$1" +%s 2>/dev/null | xargs -I{} date -r {} "+%H:%M"; }
looks() { [ "$(cfg update_check_interval)" != 0 ]; }            # update_check_interval 0: no update look by itself

status() {
  held=$(paused); down=$(off)
  if [ -n "$down" ]; then
    set -- $down
    echo "Watcher: off since $(hhmm "$2"): no PR checks, no reviews, no updates ($0 power-on)"
  elif [ -n "$held" ]; then
    set -- $held
    if [ "$4" = resume ]; then end="until you resume"; else end="until $(hhmm "$4")"; fi
    if ! loaded; then end="$end (not loaded, so no update runs either: $0 resume)"   # a pause of an older version
    elif looks; then end="$end (updates still run)"; fi
    echo "Watcher: paused since $(hhmm "$2"), $end"
  elif loaded && manual; then echo "Watcher: on, manual (checks only when you press Check now, or: $0 run$(looks && echo "; updates still run"))"
  elif loaded; then echo "Watcher: running (checks $(cfg check_interval) s after the end of the last check)"
  else echo "Watcher: stopped (./install.sh or: $0 resume)"; fi
  last=$("$PY" "$HERE/prwatch.py" last-end)
  if [ -n "$last" ]; then
    ago=$(( $(date -u +%s) - $(date -u -j -f "%Y-%m-%dT%H:%M:%SZ" "$last" +%s) ))
    echo "Last check: ended $(hhmm "$last"), ${ago}s ago"
  else
    echo "Last check: never"
  fi
  "$PY" "$HERE/update.py" summary 2>/dev/null || true
  echo "Notifications: $(on_off .pr-watchd.no-notify)"
  "$PY" "$HERE/prwatch.py" auto-review
  "$PY" "$HERE/background.py" list
  echo
  echo "Repos:"
  "$PY" "$HERE/prwatch.py" repos | while read -r name host repo; do
    pending=$("$PY" "$HERE/watch-prs.py" check "$name" 2>/dev/null)
    count=$(printf '%s' "$pending" | grep -c '^PR ' || true)
    echo "  $name ($host/$repo): $count waiting for a review"
    [ -n "$pending" ] && echo "$pending" | sed 's/^/    /'
  done
  echo
  echo "Last events:"
  if [ -s "$STATE/events.log" ]; then tail -5 "$STATE/events.log" | sed 's/^/  /'; else echo "  none"; fi
  echo "Last actions:"
  if [ -s "$STATE/actions.log" ]; then tail -5 "$STATE/actions.log" | sed 's/^/  /'; else echo "  none"; fi
}

open_log() {
  mkdir -p "$STATE" && touch "$STATE/$1"
  if [ -d "/Applications/Visual Studio Code.app" ]; then open -a "Visual Studio Code" "$STATE/$1"; else open -t "$STATE/$1"; fi
}

off_first() { [ -z "$(off)" ] || { echo "The watcher is off: Power on first"; exit 1; }; }

shutdown() {
  # the marker first: a start that comes meanwhile does nothing (pr-watchd.py, tick_due), and a check that runs skips
  # what is left of it; it is waited for (up to 45 s), so no review starts half recorded and no update stops half way.
  # disable keeps launchd from loading the job at the next login, bootout ends it. $1: who ("quit": the app's Quit)
  "$PY" "$HERE/prwatch.py" off-write --by "${1:-shut down}" || exit 1
  rm -f "$STATE/.pr-watchd.check-now"
  "$PY" "$HERE/prwatch.py" wait-idle 45 || true
  "$LAUNCHCTL" disable "$DOMAIN/$LABEL"
  out=$("$LAUNCHCTL" bootout "$DOMAIN/$LABEL" 2>&1)
  for _ in 1 2 3 4 5 6 7 8 9 10; do loaded || break; sleep 0.5; done
  if loaded; then                                    # the marker stays: every start does nothing while it is there
    echo "Watcher off, but launchd still lists it: ${out:-still loaded}"; exit 1
  fi
  echo "Watcher off: no PR checks, no reviews, no updates until you power it on"
}

power_on() {
  # a Power on that fails leaves it off, as it was (the marker put back, the job disabled again)
  since=$(off); by=${since#* by }; since=${since#since }; since=${since%% by *}
  "$LAUNCHCTL" enable "$DOMAIN/$LABEL"
  if [ -n "$(paused)" ]; then check=; running="Watcher on, still paused: Resume to check PRs"
  elif manual; then check=; running="Watcher on, manual: checks only when you press Check now"
  else
    check=1; running="Watcher on, checking now"
    mkdir -p "$STATE" && : > "$STATE/.pr-watchd.check-now"
  fi
  if loaded; then
    "$PY" "$HERE/prwatch.py" off-clear
    [ -n "$check" ] && "$LAUNCHCTL" kickstart "$DOMAIN/$LABEL" > /dev/null 2>&1
    echo "$running"; return
  fi
  failed() {
    rm -f "$STATE/.pr-watchd.check-now"
    [ -z "$since" ] || "$LAUNCHCTL" disable "$DOMAIN/$LABEL"      # still off: also after a restart
    echo "$1"; exit 1
  }
  [ -f "$PLIST" ] || failed "Watcher not installed: run the setup's Install"
  "$PY" "$HERE/prwatch.py" off-clear               # RunAtLoad: the start the bootstrap makes must find it gone
  out=$("$LAUNCHCTL" bootstrap "$DOMAIN" "$PLIST" 2>&1) && { echo "$running"; return; }
  [ -z "$since" ] || "$PY" "$HERE/prwatch.py" off-write "$since" --by "$by"
  failed "Could not start the watcher: $out"
}

quit_all() {
  # the app's Quit: nothing of PR Watch runs after it. Off as Shut down, marked "quit" (one you shut down yourself
  # stays yours: then the app's next start leaves it off); a running pass is stopped as its Stop (claim released,
  # lock dismissed) and every session and the timer closed; the dashboards last (the app's own runs this). A step
  # that fails never keeps the next from running. No watcher installed: nothing to turn off
  failed=
  if [ -z "$(off)" ] && { loaded || [ -f "$PLIST" ]; }; then (shutdown quit) || failed=1; fi
  "$PY" "$HERE/background.py" end-all --by Quit || { echo "Closing the review sessions failed"; failed=1; }
  "$PY" "$HERE/prwatch.py" stop-running --leave-app || { echo "Stopping the dashboards failed"; failed=1; }
  [ -z "$failed" ] || exit 1
  echo "Everything stopped: the watcher starts again when you open the app"
}

reopen() {
  # the app's start: a watcher its Quit turned off goes on again (a Shut down of yours stays, until Power on)
  case "$(off)" in
    *" by quit") power_on ;;
    *) echo "Nothing to do" ;;
  esac
}

pause() {
  off_first
  # the pause file stops the PR checks, also after a restart; the watcher stays loaded, so updates go on
  # (pr-watchd.py runs only its update step while paused), and a timed pause ends by itself
  if [ -n "${1:-}" ] && [ "$1" -gt 0 ] 2>/dev/null; then
    until=$("$PY" "$HERE/prwatch.py" pause-write "$1") || exit 1
  else
    "$PY" "$HERE/prwatch.py" pause-write 0 > /dev/null || exit 1
  fi
  "$LAUNCHCTL" enable "$DOMAIN/$LABEL"
  if ! loaded && [ -f "$PLIST" ]; then "$LAUNCHCTL" bootstrap "$DOMAIN" "$PLIST" > /dev/null 2>&1; fi
  if [ -n "${until:-}" ]; then echo "Watcher paused until $(hhmm "$until")"; else echo "Watcher paused until you resume"; fi
}

resume() {
  off_first
  # a check at once, as Check now asks for one (the flag): the last one may have ended a minute ago, and the next
  # would come only an interval after it. Manual: no check by itself
  "$PY" "$HERE/prwatch.py" pause-clear
  "$LAUNCHCTL" enable "$DOMAIN/$LABEL"
  if manual; then
    check=; running="Watcher on, manual: checks only when you press Check now"
  else
    check=1; running="Watcher running, checking now"
    mkdir -p "$STATE" && : > "$STATE/.pr-watchd.check-now"
  fi
  if loaded; then
    [ -n "$check" ] && "$LAUNCHCTL" kickstart "$DOMAIN/$LABEL" > /dev/null 2>&1
    echo "$running"; return
  fi
  [ -f "$PLIST" ] || { rm -f "$STATE/.pr-watchd.check-now"; echo "Watcher not installed: run ./install.sh"; exit 1; }
  out=$("$LAUNCHCTL" bootstrap "$DOMAIN" "$PLIST" 2>&1) && echo "$running" \
    || { rm -f "$STATE/.pr-watchd.check-now"; echo "Could not start the watcher: $out"; exit 1; }
}

run_now() {
  off_first
  if [ -n "$(paused)" ] || ! loaded; then echo "Resume first"; exit 1; fi
  mkdir -p "$STATE" && : > "$STATE/.pr-watchd.check-now"       # this start checks PRs (Manual: the others do not)
  # no -k: a start that runs goes on (launchd starts no second copy of it), and checks again at its end for the flag
  out=$("$LAUNCHCTL" kickstart "$DOMAIN/$LABEL" 2>&1) && echo "Check started" \
    || { rm -f "$STATE/.pr-watchd.check-now"; echo "Could not start a check: $out"; exit 1; }
}

rebase_soon() {                                                 # Auto-rebase on: a check now, quietly
  [ -z "$(off)" ] && [ -z "$(paused)" ] && ! manual && loaded || return 0   # Manual: only Check now checks
  mkdir -p "$STATE" && : > "$STATE/.pr-watchd.check-now"
  "$LAUNCHCTL" kickstart "$DOMAIN/$LABEL" > /dev/null 2>&1 || rm -f "$STATE/.pr-watchd.check-now"
}

case "$1" in
  status)      status ;;
  pause)       pause "${2:-}" ;;
  resume)      resume ;;
  shutdown)    shutdown ;;
  power-on)    power_on ;;
  quit)        quit_all ;;
  reopen)      reopen ;;
  run)         run_now ;;
  auto-review-on)  "$PY" "$HERE/prwatch.py" set-auto-review true ${2:+"$2"} ;;
  auto-review-off) "$PY" "$HERE/prwatch.py" set-auto-review false ${2:+"$2"} ;;
  auto-rebase-on)  "$PY" "$HERE/prwatch.py" set-auto-rebase true && rebase_soon ;;
  auto-rebase-off) "$PY" "$HERE/prwatch.py" set-auto-rebase false ;;
  auto-review-hours) "$PY" "$HERE/prwatch.py" set-auto-review-hours ${2:+"$2"} ${3:+"$3"} ;;
  review-stop) "$PY" "$HERE/background.py" stop ${2:+"$2"} ${3:+"$3"} ;;
  review-now)  "$PY" "$HERE/background.py" review-now ${2:+"$2"} ${3:+"$3"} ;;
  review-mine) "$PY" "$HERE/background.py" review-mine ${2:+"$2"} ${3:+"$3"} ;;
  queue-order) shift; "$PY" "$HERE/background.py" order "$@" ;;
  notify-on)   rm -f "$STATE/.pr-watchd.no-notify" && echo "Notifications on" ;;
  notify-off)  mkdir -p "$STATE" && touch "$STATE/.pr-watchd.no-notify" && echo "Notifications off" ;;
  notify-test) "$PY" "$HERE/prwatch.py" notify-test ;;
  events)      open_log events.log ;;
  log)         open_log actions.log ;;
  *)           me=$(basename "$0")
               echo "usage: $me status | run | events | log | notify-test"
               echo "       $me pause [seconds] | resume"
               echo "       $me shutdown | power-on    off: no checks, reviews or updates, also after a restart"
               echo "       $me notify-on | notify-off"
               echo "       $me auto-review-on [repo] | auto-review-off [repo] | auto-review-hours <from> <to>|on|off"
               echo "       $me review-stop <repo> <pr>    ends a background review session (or closes its window)"
               echo "       $me review-now <repo> <pr>     puts that PR in the queue for a background review"
               echo "       $me review-mine <repo> <pr>    a private review of your own PR (nothing on GitHub)"
               echo "       $me queue-order <repo> <pr> ... | reset   your own order of the review queue"
               exit 2 ;;
esac
