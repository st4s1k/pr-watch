#!/bin/bash
# How a coding-agent session follows the watcher; session-start.sh prints which of the two to run.
#   watch-events.sh <session>         the session's Monitor. While <session> owns the watch it prints every new
#                                     line of events.log and actions.log and sends a heartbeat every minute
#                                     (watch-prs.py heartbeat, with this loop's pid). When it takes the watch
#                                     (first arm, or after the wait below) it first prints the PRs waiting for a
#                                     pass (watch-prs.py waiting, the list session-start.sh prints): an event
#                                     logged while nobody watched is not lost. A re-arm while it still owns the
#                                     watch prints no list but resumes the logs where its last Monitor stopped
#                                     (bin/follow.py keeps the offsets per session), so nothing written while
#                                     it was down is lost. Blank lines are dropped: each line wakes the session. When another session holds or takes
#                                     the watch it prints one line and exits. So it does when the session that
#                                     armed it has ended (the first process above this loop that is not a
#                                     shell: the coding agent): a session killed or closed without stopping its
#                                     Monitor leaves the loop running under launchd, and its heartbeat would
#                                     keep the watch for nobody. A process above the agent may end (its daemon
#                                     restarting for an update) while the session runs on: the loop goes on.
#   watch-events.sh --wait <session>  a background wait (not a Monitor: no expiry, silent while it waits). Exits
#                                     with one line once the owner has been silent 3 minutes: arm the Monitor.
# PR_WATCH_BEAT: seconds between two checks (default 60; the tests use less).
HERE=$(cd "$(dirname "$0")" && pwd)
SHOWN=$(printf '%q' "$HERE")                           # as a command to copy: a space in the path escaped
PY=/usr/bin/python3
BEAT=${PR_WATCH_BEAT:-60}
WAIT=
[ "${1:-}" = --wait ] && { WAIT=1; shift; }
SESSION=${1:?usage: watch-events.sh [--wait] <session>}
STATE=$("$PY" "$HERE/prwatch.py" get state_dir) || exit 1
nap() { sleep "$BEAT" & wait $!; }

if [ -n "$WAIT" ]; then
  while :; do
    out=$("$PY" "$HERE/watch-prs.py" owner "$SESSION" 2>&1); rc=$?
    [ $rc = 3 ] || break
    nap
  done
  [ $rc = 0 ] || { echo "could not check the watch: $out"; exit 1; }
  echo "the watch is free: arm the Monitor now: $SHOWN/watch-events.sh $SESSION"
  exit 0
fi

size() { stat -f %z "$1" 2> /dev/null || echo 0; }
AGENT=$(p=$PPID; while [ "${p:-1}" -gt 1 ]; do   # the session that armed us: skip the shells it ran us in
  case $(ps -o ucomm= -p "$p" | tr -d ' ') in
    (sh|bash|zsh|dash|ksh|fish) p=$(ps -o ppid= -p "$p" | tr -d ' ') ;;
    (*) echo "$p"; break ;;
  esac
done)
armed() { [ -z "$AGENT" ] || ps -p "$AGENT" > /dev/null; }   # that session still runs
EV0=$(size "$STATE/events.log"); AC0=$(size "$STATE/actions.log")   # before taking the watch: nothing is missed
out=$("$PY" "$HERE/watch-prs.py" heartbeat "$SESSION" $$ 2>&1); rc=$?
if [ $rc = 3 ]; then
  echo "$out: this Monitor stopped; wait in the background instead: $SHOWN/watch-events.sh --wait $SESSION"
  exit 0
elif [ $rc != 0 ]; then
  echo "could not take the watch: $out"; exit 1
fi
# the log first, then the list: an event logged while the list is read shows at least once.
# A session that just took the watch starts where the logs were before it took it (the list covers older
# lines); a re-arm by the owner resumes where its last Monitor stopped reading, so the lines written while it
# was down are printed, not lost.
case $out in "took the watch"*) MODE=from ;; *) MODE=resume ;; esac
SAFE=$(printf '%s' "$SESSION" | tr -c 'A-Za-z0-9._-' '_')
"$PY" "$HERE/follow.py" "$STATE/sessions/$SAFE.offsets" $MODE \
  "$STATE/events.log=$EV0" "$STATE/actions.log=$AC0" 2> /dev/null &
TAIL=$!
LIST=
trap 'kill $TAIL $LIST 2> /dev/null' EXIT
trap 'exit 143' TERM INT HUP
case $out in
  "took the watch"*) "$PY" "$HERE/watch-prs.py" waiting 2> /dev/null & LIST=$! ;;   # in the background: no late heartbeat
esac
while nap; do
  armed || { rc=ended; break; }
  out=$("$PY" "$HERE/watch-prs.py" heartbeat "$SESSION" $$ 2>&1); rc=$?
  [ $rc = 0 ] || break
done
if [ $rc = ended ]; then
  echo "the session that armed this Monitor has ended: this Monitor stopped (a session that still runs arms it" \
    "again: $SHOWN/watch-events.sh $SESSION)"
elif [ $rc = 3 ]; then
  echo "another session took over the watch: this Monitor stopped; wait in the background instead:" \
    "$SHOWN/watch-events.sh --wait $SESSION"
else
  echo "could not keep the watch: $out"
fi
