#!/bin/bash
# Installs the PR watcher for the current macOS user. The guided way: double-click "Install PR Watch.command".
# (The desktop app runs this from inside itself, from its setup page: then there is no Desktop app to build.)
#   ./install.sh                     install or update: LaunchAgent + Desktop app (the first run asks 3 questions)
#   ./install.sh --check             check every dependency, print OK / MISSING with the fix, change nothing
#   ./install.sh --dry-run           print every action, change nothing
#   ./install.sh --setup             open the setup wizard in the browser instead
#   ./install.sh --session-list      show the PRs waiting for you when you start Claude in a clone of a watched repo:
#                                    one SessionStart hook in ~/.claude/settings.json, nothing in the repos
#                                    (config.json "session_list"; the install follows it on or off)
#   ./install.sh --skills            also link the repo's skills into ~/.claude/skills (see README)
#   ./install.sh --force-skills      like --skills, and replace existing skill folders (moved to a backup)
#   ./install.sh --rules             print the permission rules a coding agent needs for this install
#   ./install.sh --jira              ask for your Jira email and API token and save them (mode 600)
#   ./install.sh --no-app            skip the Desktop app (bin/build-app.sh --link: it needs swiftc)
#   ./install.sh --no-wait           do not wait for the first check at the end
# PR_WATCH_LAUNCHCTL replaces launchctl (the tests use a fake one).
set -euo pipefail

REPO_DIR=$(cd "$(dirname "$0")" && pwd)
DRY=0; SESSION_LIST=0; SKILLS=0; FORCE_SKILLS=0; APP=1; CHECK=0; RULES=0; JIRA=0; WAIT=1; SETUP=0
while [ $# -gt 0 ]; do
  case "$1" in
    --check) CHECK=1 ;;
    --dry-run) DRY=1 ;;
    --setup) SETUP=1 ;;
    --session-list) SESSION_LIST=1 ;;
    --skills) SKILLS=1 ;;
    --force-skills) SKILLS=1; FORCE_SKILLS=1 ;;
    --rules) RULES=1 ;;
    --jira) JIRA=1 ;;
    --no-app) APP=0 ;;
    --no-wait) WAIT=0 ;;
    -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
    *) echo "unknown option $1 (see ./install.sh --help)"; exit 2 ;;
  esac
  shift
done

PY=/usr/bin/python3
LAUNCHCTL=${PR_WATCH_LAUNCHCTL:-launchctl}
say()  { echo "• $*"; }
run()  { if [ $DRY = 1 ]; then echo "  would run: $*"; else "$@"; fi; }
fail() { echo "✗ $*" >&2; exit 1; }
export PR_WATCH_CONFIG=${PR_WATCH_CONFIG:-$("$PY" "$REPO_DIR/bin/prwatch.py" config-path)}
IN_APP=0; case "$REPO_DIR" in *.app/Contents/Resources/pr-watch) IN_APP=1; APP=0 ;; esac   # inside the app: none to build
setup_py() { "$PY" "$REPO_DIR/bin/setup.py" "$@"; }

# --check: every dependency, one line each (bin/setup.py; the setup wizard shows the same list).
if [ $CHECK = 1 ]; then
  [ -x "$PY" ] || { echo "  MISSING   Python 3 at $PY"; echo "            fix: xcode-select --install"; exit 1; }
  exec "$PY" "$REPO_DIR/bin/setup.py" check
fi

# --setup: the wizard in the browser (the dashboard server in setup mode).
if [ $SETUP = 1 ]; then
  exec "$PY" "$REPO_DIR/dashboard/server.py" --setup --open
fi

# 1. Requirements
[ "$(uname -s)" = Darwin ] || fail "macOS only (it uses launchd and macOS notifications)."
[ -x "$PY" ] || fail "no $PY; install the Xcode command line tools: xcode-select --install"
GH=$(command -v gh || true)
for candidate in /opt/homebrew/bin/gh /usr/local/bin/gh; do
  if [ -z "$GH" ] && [ -x "$candidate" ]; then GH=$candidate; fi
done
[ -n "$GH" ] || fail "GitHub CLI not found; install it: brew install gh"
export PATH="$(dirname "$GH"):$PATH"

# 2. Config: the first run asks three questions (in a terminal), or points to the wizard.
if [ ! -f "$PR_WATCH_CONFIG" ]; then
  if [ $DRY = 1 ]; then
    say "no config yet: a real run asks for the GitHub host, your login and your repos, then writes $PR_WATCH_CONFIG"
    echo; echo "Dry run: nothing was changed."; exit 0
  elif [ -t 0 ] && [ -z "${PR_WATCH_NONINTERACTIVE:-}" ]; then
    setup_py init || fail "no config written"
  else
    fail "no config.json yet: double-click \"Install PR Watch.command\", or run ./install.sh in a terminal"
  fi
fi
cfg() { "$PY" "$REPO_DIR/bin/prwatch.py" get "$1"; }
TITLE=$(cfg title); LABEL=$(cfg label); STATE=$(cfg state_dir); INTERVAL=$(cfg check_interval); ME=$(cfg me)
[ -n "$ME" ] || fail "set \"me\" in $PR_WATCH_CONFIG to your GitHub login"
setup_py examples || fail "fix the example values first"
if [ "$INTERVAL" = 0 ]; then EVERY="manual: checks only when you press Check now"; else EVERY="every ${INTERVAL}s"; fi
say "config: $PR_WATCH_CONFIG ($TITLE, label $LABEL, $EVERY)"

# --jira and --rules work on their own: they do not install anything
if [ $JIRA = 1 ]; then setup_py jira; exit $?; fi
if [ $RULES = 1 ] && [ $SKILLS = 0 ]; then
  echo "Permission rules for a coding agent in auto mode (add to permissions.allow in ~/.claude/settings.json):"
  setup_py rules; exit 0
fi

# 3. GitHub: logged in on every host, as "me", and every repo readable (before the watcher is loaded)
for host in $("$PY" "$REPO_DIR/bin/prwatch.py" hosts); do
  if gh auth status --hostname "$host" > /dev/null 2>&1; then
    say "gh is logged in to $host"
  elif [ $DRY = 1 ]; then
    say "WARNING: gh is not logged in to $host (a real install stops here; run: gh auth login --hostname $host)"
  else
    fail "gh is not logged in to $host; run: gh auth login --hostname $host"
  fi
done
if out=$(setup_py logins 2>&1); then echo "$out" | sed 's/^/• /'
elif [ $DRY = 1 ]; then echo "$out" | sed 's/^/• WARNING: /'
else echo "$out" >&2; fail "gh must post as the login in config.json (\"me\"), or the guard would post a new hold every minute"; fi
if out=$(setup_py readable 2>&1); then say "every repo is readable"
elif [ $DRY = 1 ]; then echo "$out" | grep -v '^readable' | sed 's/^/• WARNING: /'
else echo "$out" | grep -v '^readable' >&2; fail "fix the repo names (owner/name) or your access, then run ./install.sh again"; fi
# 4. State folder
say "state folder: $STATE"
run mkdir -p "$STATE"

# 5. LaunchAgent: starts bin/pr-watchd.py every 10 s (prwatch.TICK), also after a restart or reboot; a start checks
#    only when a check is due, check_interval seconds after the end of the last one. Manual (check_interval 0): no
#    check at load, and a start every 5 min (prwatch.UPDATE_TICK) that only looks for updates, so only Check now
#    checks PRs.
PLIST=$HOME/Library/LaunchAgents/$LABEL.plist
PATH_FOR_AGENT="$(dirname "$GH"):/usr/bin:/bin:/usr/sbin:/sbin"
if [ "$INTERVAL" = 0 ]; then SCHEDULE="s|__INTERVAL__|300|g"; RUN_AT_LOAD=false
else SCHEDULE="s|__INTERVAL__|10|g"; RUN_AT_LOAD=true; fi
render_plist() {
  sed -e "s|__LABEL__|$LABEL|g" -e "s|__REPO_DIR__|$REPO_DIR|g" -e "$SCHEDULE" -e "s|__RUN_AT_LOAD__|$RUN_AT_LOAD|g" \
      -e "s|__PATH__|$PATH_FOR_AGENT|g" -e "s|__HOME__|$HOME|g" -e "s|__USER__|$USER|g" \
      -e "s|__CONFIG__|$PR_WATCH_CONFIG|g" -e "s|__STATE_DIR__|$STATE|g" \
      "$REPO_DIR/launchd/pr-watch.plist.template"
}
ELSEWHERE=$("$PY" "$REPO_DIR/bin/prwatch.py" watcher-elsewhere)   # installed from another copy (checkout or app)
[ -z "$ELSEWHERE" ] || say "the watcher runs $ELSEWHERE now: this install moves it here, and that copy stops checking"
say "LaunchAgent: $PLIST"
if [ $DRY = 1 ]; then
  echo "  would write:"; render_plist | sed 's/^/    /'
else
  mkdir -p "$(dirname "$PLIST")"
  render_plist > "$PLIST"
  plutil -lint "$PLIST" > /dev/null
fi
DOMAIN=gui/$(id -u)
START=$(date -u +%Y-%m-%dT%H:%M:%SZ)
# Install turns a watcher you shut down on again
[ -z "$("$PY" "$REPO_DIR/bin/prwatch.py" off-state)" ] || run "$PY" "$REPO_DIR/bin/prwatch.py" off-clear
PAUSED=$("$PY" "$REPO_DIR/bin/prwatch.py" pause-state)           # "since <iso> until <iso|resume>"
# the first check runs at load, as Check now's does, also when the last one ended less than an interval ago
if [ "$INTERVAL" != 0 ] && [ -z "$PAUSED" ]; then run touch "$STATE/.pr-watchd.check-now"; fi
if "$LAUNCHCTL" print "$DOMAIN/$LABEL" > /dev/null 2>&1; then run "$LAUNCHCTL" bootout "$DOMAIN/$LABEL"; fi
run "$LAUNCHCTL" enable "$DOMAIN/$LABEL"
run "$LAUNCHCTL" bootstrap "$DOMAIN" "$PLIST"
if [ -n "$PAUSED" ]; then                                         # the pause stays: it stops the PR checks only
  END=${PAUSED##* until }
  if [ "$END" = resume ]; then END="until you press Resume on the dashboard"
  else END="until $(date -r "$(date -j -u -f %Y-%m-%dT%H:%M:%SZ "$END" +%s)" +%H:%M), or Resume on the dashboard"; fi
  [ "$(cfg update_check_interval)" = 0 ] || END="$END; updates still run"
  say "watcher paused: no PR checks $END"
  WAIT=0
elif [ "$INTERVAL" = 0 ]; then say "manual checking: no check until you press Check now on the dashboard"; fi

# 6. Desktop app: the dashboard in a window, the "your turn" count in the menu bar (this checkout's files and config)
if [ $APP = 1 ]; then
  APP_PATH="$HOME/Desktop/$TITLE.app"
  if [ $DRY = 1 ]; then echo "  would run: bin/build-app.sh --link \"$APP_PATH\""
  elif out=$("$REPO_DIR/bin/build-app.sh" --link "$APP_PATH" 2>&1); then say "Desktop app: $APP_PATH"
  else echo "$out" | tail -3 | sed 's/^/  /'; say "WARNING: Desktop app not built; the dashboard opens with: $PY dashboard/server.py --open"; fi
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

# 8. Nothing in the repos: what older versions wrote there goes; the PR list for Claude sessions you open is one
#    hook in ~/.claude/settings.json (config.json "session_list"), added or taken out to follow the switch
HOOK_FAILED=0                                      # a failure here must not skip the first check
if [ $SESSION_LIST = 1 ]; then run "$PY" "$REPO_DIR/bin/prwatch.py" set-session-list true; fi
if [ $DRY = 1 ]; then setup_py clean-repos --dry-run | sed 's/^/• /' || true
else setup_py clean-repos | sed 's/^/• /' || true; fi
HOOK=unhook
if [ $SESSION_LIST = 1 ] || [ "$("$PY" "$REPO_DIR/bin/prwatch.py" get session_list)" = true ]; then HOOK=hook; fi
if [ $DRY = 1 ]; then setup_py $HOOK --dry-run | sed 's/^/• /' || true
else setup_py $HOOK | sed 's/^/• /' || HOOK_FAILED=1; fi
if [ $SKILLS = 1 ] || [ $RULES = 1 ]; then
  echo
  echo "A coding agent in auto mode needs these rules in permissions.allow (~/.claude/settings.json):"
  setup_py rules
fi

# 9. Show it working: wait for the first check (Manual: none to wait for), then one test notification
echo
if [ $DRY = 1 ]; then
  echo "Dry run: nothing was changed."
  exit 0
fi
if [ $WAIT = 1 ]; then
  if [ "$INTERVAL" != 0 ]; then
    say "waiting for the first check…"
    say "$(setup_py first-check "$START" "${PR_WATCH_FIRST_CHECK_TIMEOUT:-90}" || true)"
  fi
  say "$("$PY" "$REPO_DIR/bin/prwatch.py" notify-test)"
fi
[ $HOOK_FAILED = 0 ] || fail "installed and running, but the session hook in ~/.claude/settings.json was not changed (the line above)"
if [ $IN_APP = 1 ]; then echo "Done. The dashboard is in the app."
else echo "Done. Open the dashboard: the \"$TITLE\" app on your Desktop, or: bin/pr-watch-ctl.sh status"; fi
