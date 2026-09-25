#!/bin/bash
# SessionStart hook for a coding-agent session: says what the watcher found while the session was closed,
# whether the session should review automatically, and how to follow new events. Its output goes into
# the session's context. The hook's JSON on stdin gives the session id (PR_WATCH_SESSION when run by hand):
# only one live session follows the events (the watch owner, <state_dir>/watch-owner.json).
HERE=$(cd "$(dirname "$0")" && pwd)
PY=/usr/bin/python3
export PATH="$(dirname "$(command -v gh 2>/dev/null || echo /opt/homebrew/bin/gh)"):/usr/bin:/bin:/usr/sbin:/sbin:$PATH"
SESSION=
[ -t 0 ] || SESSION=$("$PY" -c 'import json, sys; print(json.load(sys.stdin).get("session_id", ""))' 2>/dev/null)
SESSION=${SESSION:-${PR_WATCH_SESSION:-pid-$PPID}}
STATE=$("$PY" "$HERE/prwatch.py" get state_dir) || exit 0
TITLE=$("$PY" "$HERE/prwatch.py" get title)
LABEL=$("$PY" "$HERE/prwatch.py" get label)
echo "$TITLE runs as LaunchAgent $LABEL over the repos in $("$PY" -c 'import sys; sys.path.insert(0, sys.argv[1]); import prwatch; print(prwatch.config_path())' "$HERE")."
echo "This session: $SESSION (claim and release a review pass with it)."
"$PY" "$HERE/prwatch.py" auto-review
if [ "$("$PY" -c 'import sys; sys.path.insert(0, sys.argv[1]); import prwatch; print(prwatch.load()["auto_review"].get("enabled", True))' "$HERE")" = True ]; then
  if owner=$("$PY" "$HERE/watch-prs.py" heartbeat "$SESSION"); then
    echo "This session is the watch owner: arm the Monitor on its events (re-arm it when it expires):"
    echo "  tail -n 0 -F \"$STATE/events.log\" \"$STATE/actions.log\" & while \"$HERE/watch-prs.py\" heartbeat $SESSION > /dev/null; do sleep 60; done; kill \$!; echo 'another session took over the watch: stop this Monitor'"
    echo "Start a review pass only for event lines that end with 'review: auto'. Lines ending with"
    echo "'review: notify only (...)' need nothing: the person already got a notification."
  else
    echo "$owner"
    echo "It passes to the next session that starts after 3 minutes without its heartbeat."
  fi
else
  echo "Automatic review is OFF: do NOT arm the monitor. No session wake-ups, zero usage."
  echo "Review only when the person asks; the list below is for reference."
fi
pending=$("$PY" "$HERE/watch-prs.py" check 2>/dev/null)
if [ -n "$pending" ]; then
  echo "PRs waiting for a review pass (one at a time, smallest first, in that repo's folder):"
  echo "$pending"
fi
echo "Before a pass: $HERE/watch-prs.py claim <repo> <pr> <head> $SESSION (exit 3: another session has it, skip)"
echo "After a pass: $HERE/watch-prs.py mark <repo> <pr> <head the pass read>, then release <repo> <pr> $SESSION"
