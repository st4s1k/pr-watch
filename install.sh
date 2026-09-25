#!/bin/bash
# Installs the PR watcher for the current macOS user.
#   ./install.sh                     install or update: LaunchAgent + Desktop app
#   ./install.sh --dry-run           print every action, change nothing
#   ./install.sh --claude-hook DIR   also print the SessionStart hook for DIR/.claude/settings.local.json
#   ./install.sh --skills            also link the repo's skills into ~/.claude/skills (see README)
#   ./install.sh --force-skills      like --skills, and replace existing skill folders (moved to a backup)
#   ./install.sh --no-app            skip the Desktop app
#   ./install.sh --check             check every dependency, print OK / MISSING with the fix, change nothing
set -euo pipefail

REPO_DIR=$(cd "$(dirname "$0")" && pwd)
DRY=0; HOOK_DIR=""; SKILLS=0; FORCE_SKILLS=0; APP=1; CHECK=0
while [ $# -gt 0 ]; do
  case "$1" in
    --check) CHECK=1 ;;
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

# --check: every dependency, one line each. Required ones make the exit code non-zero.
if [ $CHECK = 1 ]; then
  BAD=0
  ok()   { printf '  OK        %s\n' "$1"; }
  miss() { printf '  MISSING   %s\n            fix: %s\n' "$1" "$2"; BAD=1; }
  opt()  { printf '  OPTIONAL  %s\n            to enable: %s\n' "$1" "$2"; }
  echo "Required"
  [ "$(uname -s)" = Darwin ] && ok "macOS $(sw_vers -productVersion 2>/dev/null) (launchd, osascript)" || miss "macOS" "runs on macOS only"
  command -v osascript > /dev/null && ok "osascript (notifications, Desktop app)" || miss "osascript" "part of macOS; check your PATH"
  if [ -x /usr/bin/python3 ]; then ok "$(/usr/bin/python3 --version 2>&1) at /usr/bin/python3 (3.9 or newer)"
  else miss "Python 3 at /usr/bin/python3" "xcode-select --install"; fi
  GH=$(command -v gh || true)
  if [ -n "$GH" ]; then ok "gh $(gh --version | head -1 | awk '{print $3}') at $GH"; else miss "GitHub CLI (gh)" "brew install gh"; fi
  CFG=${PR_WATCH_CONFIG:-$REPO_DIR/config.json}
  if [ ! -f "$CFG" ]; then
    miss "config.json" "./install.sh (creates it from config.example.json), then edit it"
  else
    ok "config at $CFG"
    export PR_WATCH_CONFIG=$CFG
    if [ -n "$GH" ]; then
      AGENT_PATH="$(dirname "$GH"):/usr/bin:/bin:/usr/sbin:/sbin"
      for host in $(/usr/bin/python3 "$REPO_DIR/bin/prwatch.py" hosts); do
        status=$(env -i HOME="$HOME" USER="$USER" PATH="$AGENT_PATH" gh auth status --hostname "$host" 2>&1 || true)
        if echo "$status" | grep -q "Logged in"; then
          scopes=$(echo "$status" | grep -i 'scopes' | head -1)
          if echo "$scopes" | grep -q "'repo'" && echo "$scopes" | grep -q "read:org"; then
            ok "gh logged in to $host, scopes repo + read:org, works without a login shell"
          else
            miss "gh scopes on $host ($scopes)" "gh auth refresh --hostname $host --scopes repo,read:org"
          fi
        else
          miss "gh login for $host (checked the way launchd runs it: no login shell)" "gh auth login --hostname $host"
        fi
      done
      /usr/bin/python3 "$REPO_DIR/bin/prwatch.py" repos | while read -r name host repo blocker; do
        push=$(GH_HOST=$host gh api "repos/$repo" --jq '.permissions.push' 2>/dev/null || echo error)
        case "$push" in
          true)  ok "write access to $host/$repo (reviews can be posted and dismissed)" ;;
          false) miss "write access to $host/$repo" "ask a repo admin for write (or triage) access" ;;
          *)     miss "read access to $host/$repo" "check the repo name, or ask for access" ;;
        esac
      done
    fi
    LABEL=$(/usr/bin/python3 "$REPO_DIR/bin/prwatch.py" get label)
    if launchctl print "gui/$(id -u)/$LABEL" > /dev/null 2>&1; then ok "watcher loaded ($LABEL)"
    else miss "watcher not loaded ($LABEL)" "./install.sh"; fi
  fi
  echo "Optional (review skills, coding agent)"
  if [ -f "$HOME/.config/jira/credentials" ]; then
    mode=$(stat -f %Lp "$HOME/.config/jira/credentials")
    keys=$(grep -c -E '^(JIRA_SITE|JIRA_EMAIL|JIRA_TOKEN)=' "$HOME/.config/jira/credentials" || true)
    if [ "$keys" = 3 ] && [ "$mode" = 600 ]; then ok "Jira credentials (~/.config/jira/credentials, mode 600)"
    else miss "Jira credentials incomplete (keys $keys/3, mode $mode)" "see README → Jira credentials; chmod 600 ~/.config/jira/credentials"; fi
  else
    opt "Jira credentials for the jira-ticket skill" "README → Jira credentials"
  fi
  command -v claude > /dev/null && ok "Claude Code $(claude --version 2>/dev/null | head -1)" || opt "Claude Code" "https://docs.claude.com/en/docs/claude-code"
  for skill in "$REPO_DIR"/skills/*/; do
    [ -d "$skill" ] || continue
    name=$(basename "$skill")
    if [ -L "$HOME/.claude/skills/$name" ] && [ "$(readlink "$HOME/.claude/skills/$name")" = "${skill%/}" ]; then ok "skill $name linked"
    else opt "skill $name not linked" "./install.sh --skills"; fi
  done
  command -v docker > /dev/null && ok "Docker (optional; e.g. promtool checks in reviews)" || opt "Docker" "brew install --cask docker"
  echo
  [ $BAD = 0 ] && echo "Everything required is in place." || echo "Fix the MISSING lines above, then run ./install.sh --check again."
  exit $BAD
fi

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
        backup="$HOME/.claude/skill-backups/$name-$(date +%Y%m%d%H%M%S)"   # outside skills/: no duplicate skill
        run mkdir -p "$HOME/.claude/skill-backups"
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
