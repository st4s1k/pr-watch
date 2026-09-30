#!/bin/bash
# Removes what install.sh set up and stops everything of pr-watch that runs: the watcher, the review sessions it
# started in tmux, the app and every dashboard of this install. Ends by checking that nothing of it still runs.
# Keeps config.json and the state folder (your settings, presets and review marks) unless --purge; --purge also
# removes the app's settings folder and its logs.
#   ./uninstall.sh [--dry-run] [--purge] [--release-holds | --keep-holds | --release <repo#pr>...] [--leave-app]
# The Stale-main guard's holds stay on GitHub once the watcher is gone. In a terminal it lists them and asks
# "Release them now?"; --release-holds releases them without asking, --keep-holds keeps them without asking,
# --release only those listed. Only the guard's own holds are dismissed, after the watcher is removed; never a real
# finding. --leave-app: the app runs this uninstall and quits by itself (the dashboard's Uninstall PR Watch…).
# PR_WATCH_LAUNCHCTL replaces launchctl (the tests use a fake one); PR_WATCH_UNINSTALL_BY: the pid of the dashboard
# that runs it (it stops once it answered).
set -euo pipefail
REPO_DIR=$(cd "$(dirname "$0")" && pwd)
DRY=0; PURGE=0; HOLDS=ask; LEAVE_APP=0; LISTED=(); IN_LIST=0
for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY=1; IN_LIST=0 ;; --purge) PURGE=1; IN_LIST=0 ;; --release-holds) HOLDS=release; IN_LIST=0 ;;
    --keep-holds) HOLDS=keep; IN_LIST=0 ;; --release) HOLDS=listed; IN_LIST=1 ;; --leave-app) LEAVE_APP=1; IN_LIST=0 ;;
    -h|--help) sed -n '2,13p' "$0"; exit 0 ;;
    *) if [ $IN_LIST = 1 ] && [[ "$arg" != -* ]]; then LISTED+=("$arg"); else echo "unknown option $arg"; exit 2; fi ;;
  esac
done
LAUNCHCTL=${PR_WATCH_LAUNCHCTL:-launchctl}
run() { if [ $DRY = 1 ]; then echo "  would run: $*"; else "$@"; fi; }
export PR_WATCH_CONFIG=${PR_WATCH_CONFIG:-$(/usr/bin/python3 "$REPO_DIR/bin/prwatch.py" config-path)}
APP=0; case "$REPO_DIR" in *.app/Contents/Resources/pr-watch) APP=1 ;; esac   # the desktop app runs this itself
[ -f "$PR_WATCH_CONFIG" ] || { echo "no config at $PR_WATCH_CONFIG: nothing to uninstall"; exit 0; }
PRWATCH=(/usr/bin/python3 "$REPO_DIR/bin/prwatch.py")
cfg() { "${PRWATCH[@]}" get "$1"; }
LABEL=$(cfg label); TITLE=$(cfg title); STATE=$(cfg state_dir); STATE=${STATE%/}
DOMAIN=gui/$(id -u)

# The guard's holds, read from GitHub before anything is removed: nothing releases them after this.
HELD=(); RELEASE=0
if [ $HOLDS = listed ]; then                               # the page listed them and asked already
  [ ${#LISTED[@]} -gt 0 ] && { HELD=("${LISTED[@]}"); RELEASE=1; }
elif [ $HOLDS != keep ]; then
  listing=$("${PRWATCH[@]}" guard-holds) || listing=""   # a repo it cannot read is named on stderr
  while IFS=$'\t' read -r key title; do [ -n "$key" ] && HELD+=("$key"); done <<< "$listing"
  if [ ${#HELD[@]} -gt 0 ]; then
    count=${#HELD[@]}; [ "$count" = 1 ] && prs="1 PR" || prs="$count PRs"
    echo "The Stale-main guard still holds $prs under your name:"
    while IFS=$'\t' read -r key title; do [ -n "$key" ] && echo "  ${key/\#/ #}  $title"; done <<< "$listing"
    if [ $HOLDS = release ]; then
      RELEASE=1
    elif [ -t 0 ]; then
      printf "Nothing releases them after this. Release them now? [y/N] "
      read -r answer || answer=""
      case "$answer" in [yY]|[yY][eE][sS]) RELEASE=1 ;; esac
    fi
    [ $RELEASE = 1 ] || echo "Kept. To release them later: ./uninstall.sh --release-holds"
  fi
fi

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
  run rm -f "$STATE/.pr-watchd.paused"
fi
if [ $RELEASE = 1 ]; then                                  # after the bootout, so the watcher cannot hold them again
  if [ $DRY = 1 ]; then
    DRY_RUN=1 "${PRWATCH[@]}" release-holds "watcher removed" "${HELD[@]}" | sed 's/^/  /' || true
  else                                                     # a failed release must not stop the uninstall
    "${PRWATCH[@]}" release-holds "watcher removed" "${HELD[@]}" | sed 's/^/  /' || echo "  release failed"
  fi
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
run /usr/bin/python3 "$REPO_DIR/bin/phone.py" off | sed 's/^/  /' || echo "  phone access was not switched off"
# the check, before a purge takes the files it reads: nothing of pr-watch may still run
[ $DRY = 1 ] || "${PRWATCH[@]}" still-running ${BY[@]+"${BY[@]}"} || true
if [ $PURGE = 1 ]; then                                    # everything pr-watch wrote: settings, state, the app's logs
  BUNDLE=$TITLE                                            # the app's logs: ~/Library/Logs/<its CFBundleName>
  if [ $APP = 1 ]; then
    APPDIR=${REPO_DIR%/Contents/Resources/pr-watch}
    BUNDLE=$(plutil -extract CFBundleName raw -o - "$APPDIR/Contents/Info.plist" 2>/dev/null) || BUNDLE=$(basename "$APPDIR" .app)
  fi
  run rm -rf "$STATE" "$HOME/Library/Logs/$BUNDLE"
  run rm -f "$PR_WATCH_CONFIG" "$PR_WATCH_CONFIG.bak"
  if [ $APP = 1 ]; then run rm -rf "$HOME/Library/Application Support/PR Watch"; fi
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
