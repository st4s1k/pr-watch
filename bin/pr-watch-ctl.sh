#!/bin/bash
# Controls the PR watcher (the LaunchAgent named by "label" in config.json).
#   pr-watch-ctl.sh status | pause | resume | run | events | log
#                   blocker-on [repo] | blocker-off [repo]     no repo: the global switch; repo: its short name
#                   notify-on | notify-off
#                   auto-review-on [repo] | auto-review-off [repo]   automatic review by a coding agent
HERE=$(cd "$(dirname "$0")" && pwd)
PY=/usr/bin/python3
export PATH="$(dirname "$(command -v gh 2>/dev/null || echo /opt/homebrew/bin/gh)"):/usr/bin:/bin:/usr/sbin:/sbin:$PATH"
cfg() { "$PY" "$HERE/prwatch.py" get "$1"; }
LABEL=$(cfg label) || exit 1
STATE=$(cfg state_dir)
DOMAIN=gui/$(id -u)
PLIST=$HOME/Library/LaunchAgents/$LABEL.plist

loaded() { launchctl print "$DOMAIN/$LABEL" > /dev/null 2>&1; }
on_off() { [ -e "$STATE/$1" ] && echo off || echo on; }

status() {
  if loaded; then echo "Watcher: running (checks every $(cfg check_interval) s)"; else echo "Watcher: paused"; fi
  if [ -s "$STATE/.pr-watchd.last" ]; then
    last=$(cat "$STATE/.pr-watchd.last")
    ago=$(( $(date -u +%s) - $(date -u -j -f "%Y-%m-%dT%H:%M:%SZ" "$last" +%s) ))
    echo "Last check: $(date -j -f "%Y-%m-%dT%H:%M:%SZ" "$last" "+%H:%M" 2>/dev/null) UTC, ${ago}s ago"
  else
    echo "Last check: never"
  fi
  "$PY" "$HERE/update.py" summary 2>/dev/null || true
  echo "Rebase blocker: $(on_off .pr-watchd.no-block) (global)"
  echo "Notifications: $(on_off .pr-watchd.no-notify)"
  "$PY" "$HERE/prwatch.py" auto-review
  echo
  echo "Repos:"
  "$PY" "$HERE/prwatch.py" repos | while read -r name host repo blocker; do
    pending=$("$PY" "$HERE/watch-prs.py" check "$name" 2>/dev/null)
    count=$(printf '%s' "$pending" | grep -c '^PR ' || true)
    echo "  $name ($host/$repo): blocker $blocker, $count waiting for a review"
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

case "$1" in
  status)      status ;;
  pause)       launchctl bootout "$DOMAIN/$LABEL" && echo "Watcher paused" ;;
  resume)      loaded && echo "Watcher already running" || { launchctl bootstrap "$DOMAIN" "$PLIST" && echo "Watcher running"; } ;;
  run)         launchctl kickstart -k "$DOMAIN/$LABEL" && echo "Check started" ;;
  blocker-on)  if [ -n "$2" ]; then "$PY" "$HERE/prwatch.py" set-blocker "$2" true; else rm -f "$STATE/.pr-watchd.no-block" && echo "Rebase blocker on"; fi ;;
  blocker-off) if [ -n "$2" ]; then "$PY" "$HERE/prwatch.py" set-blocker "$2" false; else mkdir -p "$STATE" && touch "$STATE/.pr-watchd.no-block" && echo "Rebase blocker off"; fi ;;
  auto-review-on)  "$PY" "$HERE/prwatch.py" set-auto-review true ${2:+"$2"} ;;
  auto-review-off) "$PY" "$HERE/prwatch.py" set-auto-review false ${2:+"$2"} ;;
  notify-on)   rm -f "$STATE/.pr-watchd.no-notify" && echo "Notifications on" ;;
  notify-off)  mkdir -p "$STATE" && touch "$STATE/.pr-watchd.no-notify" && echo "Notifications off" ;;
  events)      open_log events.log ;;
  log)         open_log actions.log ;;
  *)           echo "usage: $0 status|pause|resume|run|blocker-on [repo]|blocker-off [repo]|notify-on|notify-off|auto-review-on [repo]|auto-review-off [repo]|events|log"; exit 2 ;;
esac
