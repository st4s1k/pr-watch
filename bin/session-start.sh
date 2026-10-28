#!/bin/bash
# SessionStart hook for a coding-agent session (one hook in ~/.claude/settings.json, nothing in the repo): says
# what the watcher found while the session was closed, whether the session should review automatically, and how to
# follow new events. Its output goes into the session's context. The hook's JSON on stdin gives the session id
# (PR_WATCH_SESSION when run by hand; characters outside A-Za-z0-9._- become _) and its folder (cwd): only one live
# session follows the events (the watch owner, <state_dir>/watch-owner.json); an open session waits in the
# background and takes over when the owner stops.
# This hook only reads the owner file: bin/watch-events.sh writes it. It also runs at each prompt (UserPromptSubmit):
# then it says only, once per review head, the open findings of the PR on this folder's branch when that PR's own
# Auto-fix is on and pr-watch has not told this session yet (bin/threadhint.py); a session's start says it too, after
# the list.
# While the watcher starts the review sessions itself (bin/background.py active), no session follows the events:
# a session opened by hand reviews only when asked, and a background session (PR_WATCH_BACKGROUND, the tmux
# session's name) only the PR its prompt names.
HERE=$(cd "$(dirname "$0")" && pwd)
SHOWN=$(printf '%q' "$HERE")                           # as a command to copy: a space in the path escaped
PY=/usr/bin/python3
export PATH="$(dirname "$(command -v gh 2>/dev/null || echo /opt/homebrew/bin/gh)"):/usr/bin:/bin:/usr/sbin:/sbin:$PATH"
SESSION= CWD= EVENT=
[ -t 0 ] || { read -r SESSION; read -r CWD; read -r EVENT; } < <("$PY" -c 'import json, sys
hook = json.load(sys.stdin)
for key in ("session_id", "cwd", "hook_event_name"): print(str(hook.get(key) or "").replace("\n", " "))' 2>/dev/null)
if [ "$EVENT" = UserPromptSubmit ]; then             # each prompt: only the findings, and never in pr-watch's own
  [ -n "${PR_WATCH_BACKGROUND:-}" ] || "$PY" -B "$HERE/threadhint.py" "${SESSION:-pid-$PPID}" "${CWD:-$PWD}" 2>/dev/null
  exit 0
fi
# Run as the user-level hook (~/.claude/settings.json, --watched-only), it starts every Claude session: it speaks only
# in a clone of a watched repo (its git origin; the hook's cwd, else this folder), with "Show waiting PRs when you
# start Claude" on; anywhere else, or when that cannot be told, it prints nothing.
if [ -z "${PR_WATCH_BACKGROUND:-}" ] && { [ "${1:-}" = --watched-only ] || [ -n "$CWD" ]; }; then
  "$PY" -B "$HERE/prwatch.py" session-repo "${CWD:-$PWD}" >/dev/null 2>&1 || exit 0
fi
SESSION=${SESSION:-${PR_WATCH_SESSION:-pid-$PPID}}
SESSION=$(printf '%s' "$SESSION" | LC_ALL=C tr -c 'A-Za-z0-9._-' '_' | cut -c 1-128)
STATE=$("$PY" "$HERE/prwatch.py" get state_dir) || exit 0
if [ -z "${PR_WATCH_BACKGROUND:-}" ]; then             # the waiting list reads GitHub (seconds): it starts now, beside
  exec 3< <("$PY" "$HERE/watch-prs.py" waiting 2>/dev/null)   # the steps below, and is printed in its place
fi
TITLE=$("$PY" "$HERE/prwatch.py" get title)
LABEL=$("$PY" "$HERE/prwatch.py" get label)
echo "$TITLE runs as LaunchAgent $LABEL over the repos in $("$PY" "$HERE/prwatch.py" config-path)."
echo "This session: $SESSION (claim and release a review pass with it)."
if [ -n "${PR_WATCH_BACKGROUND:-}" ]; then
  echo "This is a background review session that $TITLE started (tmux session $PR_WATCH_BACKGROUND): review only"
  echo "the PR your prompt names, with the claim and release it gives. Do not arm the monitor."
  echo "It runs in don't-ask mode: each Bash call is one plain command with its values written in (no ;, &&, \$(...)"
  echo "or VAR=value in front, no backslash before a space: quote that argument), or it is refused. The pr-review"
  echo "skill's \"In a background session\" has each step."
  exit 0
fi
"$PY" "$HERE/prwatch.py" auto-review
BACKGROUND=$("$PY" "$HERE/background.py" active 2>&1)
if [ "$BACKGROUND" = on ]; then
  echo "Automatic review runs in background sessions: the watcher starts one per PR, in tmux (review-<repo>-<pr>)."
  echo "Do NOT arm the monitor. Review only when the person asks; the list below is for reference."
elif [ "$("$PY" -B -c 'import sys; sys.path.insert(0, sys.argv[1]); import prwatch; print(prwatch.settings_api.switch_on(prwatch.load(), "auto_review"))' "$HERE")" = True ]; then
  case $BACKGROUND in
    *"not installed") echo "No background review sessions (${BACKGROUND#off: }), so this session follows the events." ;;
  esac
  owner=$("$PY" "$HERE/watch-prs.py" owner "$SESSION" 2>&1); rc=$?
  if [ $rc = 0 ]; then
    echo "No other session is watching: arm a Monitor (30 min, re-arm it when it expires) on"
    echo "  $SHOWN/watch-events.sh $SESSION"
    echo "It first prints the PRs waiting for a pass (the same list as below), then each new event."
  elif [ $rc = 3 ]; then
    echo "$owner. Instead, run this in the background (Bash, not a Monitor: it stays silent and"
    echo "prints one line once that session has been quiet for 3 minutes; then arm the Monitor it names):"
    echo "  $SHOWN/watch-events.sh --wait $SESSION"
  else
    echo "Could not check who watches the events: $owner"
    echo "Do not arm the monitor; tell the person."
  fi
  echo "Start a review pass only for event lines that end with 'review: auto'. Lines ending with"
  echo "'review: notify only (...)' need nothing: the person already got a notification."
else
  echo "Automatic review is OFF: do NOT arm the monitor. No session wake-ups, zero usage."
  echo "Review only when the person asks; the list below is for reference."
fi
cat <&3
exec 3<&-
echo "Before a pass: $SHOWN/watch-prs.py claim <repo> <pr> <head> $SESSION (exit 3: another session has it, skip;"
echo "any other failure: stop and tell the person)."
echo "After a pass: $SHOWN/watch-prs.py mark <repo> <pr> <head the pass read>, then release <repo> <pr> $SESSION."
echo "A pass that stops early after its claim (merged, closed, another pass found) releases too."
"$PY" -B "$HERE/threadhint.py" "$SESSION" "${CWD:-$PWD}" 2>/dev/null
