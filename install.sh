#!/bin/bash
# Installs the PR watcher for the current macOS user.
#   ./install.sh                     install or update: LaunchAgent + Desktop app
#   ./install.sh --dry-run           print every action, change nothing
#   ./install.sh --claude-hook DIR   also print the SessionStart hook for DIR/.claude/settings.local.json
#   ./install.sh --skills            also link the repo's skills into ~/.claude/skills (see README)
#   ./install.sh --force-skills      like --skills, and replace existing skill folders (moved to a backup)
#   ./install.sh --no-app            skip the Desktop app
set -euo pipefail

REPO_DIR=$(cd "$(dirname "$0")" && pwd)
DRY=0; HOOK_DIR=""; SKILLS=0; FORCE_SKILLS=0; APP=1
while [ $# -gt 0 ]; do
  case "$1" in
    --dry-run) DRY=1 ;;
    --claude-hook) HOOK_DIR=${2:?--claude-hook needs a directory}; shift ;;
    --skills) SKILLS=1 ;;
    --force-skills) SKILLS=1; FORCE_SKILLS=1 ;;
    --no-app) APP=0 ;;
    -h|--help) sed -n '2,8p' "$0"; exit 0 ;;
    *) echo "unknown option $1"; exit 2 ;;
  esac
  shift
done

say()  { echo "• $*"; }
run()  { if [ $DRY = 1 ]; then echo "  would run: $*"; else "$@"; fi; }
fail() { echo "✗ $*" >&2; exit 1; }

# 1. Requirements
[ "$(uname -s)" = Darwin ] || fail "macOS only (it uses launchd and macOS notifications)."
PY=/usr/bin/python3
[ -x "$PY" ] || fail "no $PY; install the Xcode command line tools: xcode-select --install"
GH=$(command -v gh || true)
[ -n "$GH" ] || fail "GitHub CLI not found; install it: brew install gh"

# 2. Config
export PR_WATCH_CONFIG=${PR_WATCH_CONFIG:-$REPO_DIR/config.json}
if [ ! -f "$PR_WATCH_CONFIG" ]; then
  say "no config yet: creating $PR_WATCH_CONFIG from config.example.json"
  run cp "$REPO_DIR/config.example.json" "$PR_WATCH_CONFIG"
  echo "Edit config.json (me, github_host, repos), then run ./install.sh again."
  exit 0
fi
cfg() { "$PY" "$REPO_DIR/bin/prwatch.py" get "$1"; }
TITLE=$(cfg title); LABEL=$(cfg label); STATE=$(cfg state_dir); INTERVAL=$(cfg check_interval); ME=$(cfg me)
[ -n "$ME" ] && [ "$ME" != your-github-login ] || fail "set \"me\" in $PR_WATCH_CONFIG to your GitHub login"
say "config: $PR_WATCH_CONFIG ($TITLE, label $LABEL, every ${INTERVAL}s)"

# 3. GitHub login for every host the config uses
for host in $("$PY" "$REPO_DIR/bin/prwatch.py" hosts); do
  if gh auth status --hostname "$host" > /dev/null 2>&1; then
    say "gh is logged in to $host"
  elif [ $DRY = 1 ]; then
    say "WARNING: gh is not logged in to $host (a real install stops here; run: gh auth login --hostname $host)"
  else
    fail "gh is not logged in to $host; run: gh auth login --hostname $host"
  fi
done

# 4. State folder
say "state folder: $STATE"
run mkdir -p "$STATE"

# 5. LaunchAgent: runs bin/pr-watchd.py every check_interval seconds, also after a restart or reboot
PLIST=$HOME/Library/LaunchAgents/$LABEL.plist
PATH_FOR_AGENT="$(dirname "$GH"):/usr/bin:/bin:/usr/sbin:/sbin"
render_plist() {
  sed -e "s|__LABEL__|$LABEL|g" -e "s|__REPO_DIR__|$REPO_DIR|g" -e "s|__INTERVAL__|$INTERVAL|g" \
      -e "s|__PATH__|$PATH_FOR_AGENT|g" -e "s|__HOME__|$HOME|g" -e "s|__USER__|$USER|g" \
      -e "s|__CONFIG__|$PR_WATCH_CONFIG|g" -e "s|__STATE_DIR__|$STATE|g" \
      "$REPO_DIR/launchd/pr-watch.plist.template"
}
say "LaunchAgent: $PLIST"
if [ $DRY = 1 ]; then
  echo "  would write:"; render_plist | sed 's/^/    /'
else
  mkdir -p "$(dirname "$PLIST")"
  render_plist > "$PLIST"
  plutil -lint "$PLIST" > /dev/null
fi
DOMAIN=gui/$(id -u)
if launchctl print "$DOMAIN/$LABEL" > /dev/null 2>&1; then run launchctl bootout "$DOMAIN/$LABEL"; fi
run launchctl bootstrap "$DOMAIN" "$PLIST"

# 6. Desktop app that opens the dashboard
if [ $APP = 1 ]; then
  APP_PATH="$HOME/Desktop/$TITLE.app"
  say "Desktop app: $APP_PATH"
  SCRIPT=$(mktemp -t pr-watch-launch).applescript
  sed -e "s|__REPO_DIR__|$REPO_DIR|g" -e "s|__STATE_DIR__|$STATE|g" -e "s|__CONFIG__|$PR_WATCH_CONFIG|g" \
      "$REPO_DIR/dashboard/launch.applescript" > "$SCRIPT"
  if [ $DRY = 1 ]; then echo "  would run: osacompile -o \"$APP_PATH\" $SCRIPT"; else rm -rf "$APP_PATH"; osacompile -o "$APP_PATH" "$SCRIPT"; fi
  rm -f "$SCRIPT"
fi

# 7. Optional: skills for a coding agent (links, never copies)
if [ $SKILLS = 1 ]; then
  for skill in "$REPO_DIR"/skills/*/; do
    [ -d "$skill" ] || continue
    name=$(basename "$skill"); target="$HOME/.claude/skills/$name"
    if [ -L "$target" ]; then
      run ln -sfn "${skill%/}" "$target"; say "skill $name: link updated"
    elif [ -e "$target" ]; then
      if [ $FORCE_SKILLS = 1 ]; then
        backup="$target.backup-$(date +%Y%m%d%H%M%S)"
        run mv "$target" "$backup"; run ln -s "${skill%/}" "$target"; say "skill $name: old folder moved to $backup, linked"
      else
        say "skill $name: $target is a real folder, left alone (use --force-skills to replace it)"
      fi
    else
      run mkdir -p "$HOME/.claude/skills"; run ln -s "${skill%/}" "$target"; say "skill $name: linked"
    fi
  done
fi

# 8. Optional: SessionStart hook snippet (printed, not written)
if [ -n "$HOOK_DIR" ]; then
  echo
  echo "Add this to $HOOK_DIR/.claude/settings.local.json (merge with what is there):"
  cat <<EOF
{
  "hooks": {
    "SessionStart": [
      { "hooks": [ { "type": "command", "command": "PR_WATCH_CONFIG=$PR_WATCH_CONFIG $REPO_DIR/bin/session-start.sh" } ] }
    ]
  }
}
EOF
fi

echo
[ $DRY = 1 ] && echo "Dry run: nothing was changed." || echo "Done. Open the dashboard: the \"$TITLE\" app on your Desktop, or: bin/pr-watch-ctl.sh status"
