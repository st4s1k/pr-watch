#!/bin/bash
# How a coding-agent session follows the watcher; session-start.sh prints which of the two to run.
#   watch-events.sh <session>         the session's Monitor. While <session> owns the watch it prints every new
#                                     line of events.log and actions.log and sends a heartbeat every minute
#                                     (watch-prs.py heartbeat, with this loop's pid). When it takes the watch
#                                     (first arm, or after the wait below) it first prints the PRs waiting for a
#                                     pass (watch-prs.py waiting, the list session-start.sh prints): an event
#                                     logged while nobody watched is not lost. A re-arm while it still owns the
#                                     watch prints no list. tail's "==> file <==" headers and blank lines are
#                                     dropped: each line wakes the session. When another session holds or takes
#                                     the watch it prints one line and exits.
#   watch-events.sh --wait <session>  a background wait (not a Monitor: no expiry, silent while it waits). Exits
#                                     with one line once the owner has been silent 3 minutes: arm the Monitor.
# PR_WATCH_BEAT: seconds between two checks (default 60; the tests use less).
HERE=$(cd "$(dirname "$0")" && pwd)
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
  echo "the watch is free: arm the Monitor now: $HERE/watch-events.sh $SESSION"
  exit 0
fi

out=$("$PY" "$HERE/watch-prs.py" heartbeat "$SESSION" $$ 2>&1); rc=$?
if [ $rc = 3 ]; then
  echo "$out: this Monitor stopped; wait in the background instead: $HERE/watch-events.sh --wait $SESSION"
  exit 0
elif [ $rc != 0 ]; then
  echo "could not take the watch: $out"; exit 1
fi
# the log first, then the list: an event logged while the list is read shows at least once
tail -n 0 -F "$STATE/events.log" "$STATE/actions.log" 2> /dev/null > >(grep --line-buffered -v -E '^==> |^$') &
TAIL=$!
LIST=
trap 'kill $TAIL $LIST 2> /dev/null' EXIT
trap 'exit 143' TERM INT HUP
case $out in
  "took the watch"*) "$PY" "$HERE/watch-prs.py" waiting 2> /dev/null & LIST=$! ;;   # in the background: no late heartbeat
esac
while nap; do
  out=$("$PY" "$HERE/watch-prs.py" heartbeat "$SESSION" $$ 2>&1); rc=$?
  [ $rc = 0 ] || break
done
if [ $rc = 3 ]; then
  echo "another session took over the watch: this Monitor stopped; wait in the background instead:" \
    "$HERE/watch-events.sh --wait $SESSION"
else
  echo "could not keep the watch: $out"
fi
