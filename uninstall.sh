#!/bin/bash
# Removes what install.sh set up and stops everything of pr-watch that runs: the watcher, the review sessions it
# started in tmux, the app and every dashboard of this install. Ends by checking that nothing of it still runs.
# Keeps config.json and the state folder (your settings, presets and review marks) unless --purge; --purge also
# removes the app's settings folder and its logs.
#   ./uninstall.sh [--dry-run] [--purge] [--leave-app]
# --leave-app: the app runs this uninstall and quits by itself (the dashboard's Uninstall PR Watch…).
# PR_WATCH_LAUNCHCTL replaces launchctl (the tests use a fake one); PR_WATCH_UNINSTALL_BY: the pid of the dashboard
# that runs it (it stops once it answered).
set -euo pipefail
REPO_DIR=$(cd "$(dirname "$0")" && pwd)
DRY=0; PURGE=0; LEAVE_APP=0
for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY=1 ;; --purge) PURGE=1 ;; --leave-app) LEAVE_APP=1 ;;
    -h|--help) sed -n '2,9p' "$0"; exit 0 ;;
    *) echo "unknown option $arg"; exit 2 ;;
  esac
done
LAUNCHCTL=${PR_WATCH_LAUNCHCTL:-launchctl}
run() { if [ $DRY = 1 ]; then echo "  would run: $*"; else "$@"; fi; }
CONFIG=$(/usr/bin/python3 "$REPO_DIR/bin/prwatch.py" config-path)   # ~/.pr-watch/config.json, or $PR_WATCH_CONFIG
export PR_WATCH_ANY_CONFIG=1   # a config.json that does not parse: the version before the last save, else the defaults
APP=0; case "$REPO_DIR" in *.app/Contents/Resources/pr-watch) APP=1 ;; esac   # the desktop app runs this itself
[ -f "$CONFIG" ] || { echo "no config at $CONFIG: nothing to uninstall"; exit 0; }
PRWATCH=(/usr/bin/python3 "$REPO_DIR/bin/prwatch.py")
cfg() { "${PRWATCH[@]}" get "$1"; }
LABEL=$(cfg label); TITLE=$(cfg title); STATE=$(cfg state_dir); STATE=${STATE%/}
DOMAIN=gui/$(id -u)

if "$LAUNCHCTL" print "$DOMAIN/$LABEL" > /dev/null 2>&1; then       # a failure is named by the check at the end
  run "$LAUNCHCTL" bootout "$DOMAIN/$LABEL" || echo "  launchctl bootout failed"
fi
# the review sessions the watcher started in tmux: nothing closes them after this (a running pass is stopped,
# its claim released and its lock taken off the PR)
if [ -s "$STATE/background/sessions.json" ]; then
  run /usr/bin/python3 "$REPO_DIR/bin/background.py" end-all | sed 's/^/  /' || echo "  closing the review sessions failed"
fi
# the app (it would start its dashboard again) and every dashboard of this install but the one running this
BY=(); [ -n "${PR_WATCH_UNINSTALL_BY:-}" ] && BY=(--except "$PR_WATCH_UNINSTALL_BY")
if [ $LEAVE_APP = 1 ]; then BY+=(--leave-app); fi
STOP=(); if [ $PURGE = 1 ]; then STOP=(--purge); fi
run "${PRWATCH[@]}" stop-running ${BY[@]+"${BY[@]}"} ${STOP[@]+"${STOP[@]}"} | sed 's/^/  /' || echo "  stopping the dashboards failed"
if [ -e "$STATE/.pr-watchd.off" ]; then                    # Shut down disabled the job
  run "$LAUNCHCTL" enable "$DOMAIN/$LABEL"
  run rm -f "$STATE/.pr-watchd.off"
fi
if [ -e "$STATE/.pr-watchd.paused" ]; then
  run "$LAUNCHCTL" enable "$DOMAIN/$LABEL"                # a pause of an older version disabled the job
  run rm -f "$STATE/.pr-watchd.paused" "$STATE/.pr-watchd.pause-note"
fi
run rm -f "$HOME/Library/LaunchAgents/$LABEL.plist"
[ $APP = 1 ] || run rm -rf "$HOME/Desktop/$TITLE.app"
# the skill links: to the copies in the state folder (they stay, with your edits, unless --purge), or from an
# older install into this repo
for target in "$HOME"/.claude/skills/*; do
  [ -L "$target" ] || continue
  case "$(readlink "$target")" in
    "$STATE/skills/$(basename "$target")"|"$REPO_DIR/skills/$(basename "$target")") run rm "$target" ;;
  esac
done
# the session hook in ~/.claude/settings.json, and what an older version wrote in the repos' folders
SETUP=(/usr/bin/python3 "$REPO_DIR/bin/setup.py"); [ $DRY = 1 ] && SETUP_DRY=(--dry-run) || SETUP_DRY=()
"${SETUP[@]}" clean-repos --no-hook ${SETUP_DRY[@]+"${SETUP_DRY[@]}"} | sed 's/^/  /' || echo "  cleaning the repos' folders failed"
"${SETUP[@]}" unhook ${SETUP_DRY[@]+"${SETUP_DRY[@]}"} | sed 's/^/  /' || echo "  the session hook was not removed"
# Open on your phone: off, so the dashboard stops listening on the network
run /usr/bin/python3 "$REPO_DIR/bin/phonectl.py" off | sed 's/^/  /' || echo "  phone access was not switched off"
# the check, before a purge takes the files it reads: nothing of pr-watch may still run
[ $DRY = 1 ] || "${PRWATCH[@]}" still-running ${BY[@]+"${BY[@]}"} || true
if [ $PURGE = 1 ]; then                                    # everything pr-watch wrote: settings, state, the app's logs
  case "$STATE" in ""|/|"$HOME") echo "  not purging: the state folder is $STATE"; exit 1 ;; esac
  BUNDLE=$TITLE                                            # the app's logs: ~/Library/Logs/<its CFBundleName>
  if [ $APP = 1 ]; then
    APPDIR=${REPO_DIR%/Contents/Resources/pr-watch}
    BUNDLE=$(plutil -extract CFBundleName raw -o - "$APPDIR/Contents/Info.plist" 2>/dev/null) || BUNDLE=$(basename "$APPDIR" .app)
  fi
  run rm -rf "$STATE" "$HOME/Library/Logs/$BUNDLE"
  run rm -f "$CONFIG" "$CONFIG.bak"
  [ $DRY = 1 ] || rmdir "$(dirname "$CONFIG")" 2>/dev/null || true       # ~/.pr-watch itself, once nothing is left in it
fi
if [ $DRY = 1 ]; then
  echo "Dry run: nothing was removed."
else
  if [ $APP = 1 ]; then what="the LaunchAgent, the skill links and the session hook"
  else what="the LaunchAgent, the Desktop app, the skill links and the session hook"; fi
  echo "Removed $what$([ $PURGE = 1 ] && echo ", your settings, the state folder and the logs")."
  if [ $LEAVE_APP = 1 ]; then echo "The app moves itself to the Trash and quits."
  elif [ $APP = 1 ]; then echo "To remove the app itself (and its Open at Login), drag it from Applications to the Trash."; fi
fi
