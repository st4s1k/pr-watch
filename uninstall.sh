#!/bin/bash
# Removes what install.sh set up. Keeps config.json and the state folder unless --purge.
#   ./uninstall.sh [--dry-run] [--purge]
# PR_WATCH_LAUNCHCTL replaces launchctl (the tests use a fake one).
set -euo pipefail
REPO_DIR=$(cd "$(dirname "$0")" && pwd)
DRY=0; PURGE=0
for arg in "$@"; do
  case "$arg" in --dry-run) DRY=1 ;; --purge) PURGE=1 ;; -h|--help) sed -n '2,4p' "$0"; exit 0 ;; *) echo "unknown option $arg"; exit 2 ;; esac
done
LAUNCHCTL=${PR_WATCH_LAUNCHCTL:-launchctl}
run() { if [ $DRY = 1 ]; then echo "  would run: $*"; else "$@"; fi; }
export PR_WATCH_CONFIG=${PR_WATCH_CONFIG:-$REPO_DIR/config.json}
[ -f "$PR_WATCH_CONFIG" ] || { echo "no config at $PR_WATCH_CONFIG: nothing to uninstall"; exit 0; }
cfg() { /usr/bin/python3 "$REPO_DIR/bin/prwatch.py" get "$1"; }
LABEL=$(cfg label); TITLE=$(cfg title); STATE=$(cfg state_dir)
DOMAIN=gui/$(id -u)

if "$LAUNCHCTL" print "$DOMAIN/$LABEL" > /dev/null 2>&1; then run "$LAUNCHCTL" bootout "$DOMAIN/$LABEL"; fi
if [ -e "$STATE/.pr-watchd.paused" ]; then
  run "$LAUNCHCTL" enable "$DOMAIN/$LABEL"                # a pause disabled the job: leave launchd clean
  run rm -f "$STATE/.pr-watchd.paused"
fi
run rm -f "$HOME/Library/LaunchAgents/$LABEL.plist"
run rm -rf "$HOME/Desktop/$TITLE.app"
for skill in "$REPO_DIR"/skills/*/; do
  [ -d "$skill" ] || continue
  target="$HOME/.claude/skills/$(basename "$skill")"
  if [ -L "$target" ] && [ "$(readlink "$target")" = "${skill%/}" ]; then run rm "$target"; fi
done
[ $PURGE = 1 ] && run rm -rf "$STATE"
if [ $DRY = 1 ]; then
  echo "Dry run: nothing was removed."
else
  echo "Removed the LaunchAgent, the Desktop app and the skill links$([ $PURGE = 1 ] && echo ", and the state folder")."
  echo "If you added the SessionStart hook, remove it from that repo's .claude/settings.local.json (a backup is next to it)."
fi
