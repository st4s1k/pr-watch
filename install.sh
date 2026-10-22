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
#   ./install.sh --skills            also install the repo's skills for Claude (a copy you may edit, see docs/reviews/)
#   ./install.sh --force-skills      like --skills, and replace existing skill folders (moved to a backup)
#   ./install.sh --ticket-workflow   also install the ticket-workflow skill (optional; your team's details go in its TEAM.md)
#   ./install.sh --ticket-board      also install the ticket board, a Claude Code plugin (implies --ticket-workflow)
#   ./install.sh --no-ticket-board   remove the ticket board plugin
#   ./install.sh --rules             print the permission rules a coding agent needs for this install
#   ./install.sh --jira              ask for your Jira email and API token and save them (mode 600)
#   ./install.sh --no-app            skip the Desktop app (bin/build-app.sh --link: it needs swiftc)
#   ./install.sh --no-wait           do not wait for the first check at the end
# PR_WATCH_LAUNCHCTL replaces launchctl (the tests use a fake one).
set -euo pipefail

REPO_DIR=$(cd "$(dirname "$0")" && pwd)
DRY=0; SESSION_LIST=0; SKILLS=0; FORCE_SKILLS=0; APP=1; CHECK=0; RULES=0; JIRA=0; WAIT=1; SETUP=0; TICKET_WORKFLOW=0; TICKET_BOARD=0; NO_TICKET_BOARD=0
while [ $# -gt 0 ]; do
  case "$1" in
    --check) CHECK=1 ;;
    --dry-run) DRY=1 ;;
    --setup) SETUP=1 ;;
    --session-list) SESSION_LIST=1 ;;
    --skills) SKILLS=1 ;;
    --force-skills) SKILLS=1; FORCE_SKILLS=1 ;;
    --ticket-workflow) TICKET_WORKFLOW=1 ;;
    --ticket-board) TICKET_BOARD=1; TICKET_WORKFLOW=1 ;;
    --no-ticket-board) NO_TICKET_BOARD=1 ;;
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
CONFIG=$("$PY" "$REPO_DIR/bin/prwatch.py" config-path)     # ~/.pr-watch/config.json, or the file $PR_WATCH_CONFIG names
CONFIG_ENV=$("$PY" "$REPO_DIR/bin/prwatch.py" plist-env)   # the LaunchAgent names the config only when it is not ~/.pr-watch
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
if [ ! -f "$CONFIG" ]; then
  if [ $DRY = 1 ]; then
    say "no config yet: a real run asks for the GitHub host, your login and your repos, then writes $CONFIG"
    echo; echo "Dry run: nothing was changed."; exit 0
  elif [ -t 0 ] && [ -z "${PR_WATCH_NONINTERACTIVE:-}" ]; then
    setup_py init || fail "no config written"
  else
    fail "no config.json yet: double-click \"Install PR Watch.command\", or run ./install.sh in a terminal"
  fi
fi
cfg() { "$PY" "$REPO_DIR/bin/prwatch.py" get "$1"; }
TITLE=$(cfg title); LABEL=$(cfg label); STATE=$(cfg state_dir); INTERVAL=$(cfg check_interval); ME=$(cfg me)
[ -n "$ME" ] || fail "set \"me\" in $CONFIG to your GitHub login"
setup_py examples || fail "fix the example values first"
if [ "$INTERVAL" = 0 ]; then EVERY="manual: checks only when you press Check now"; else EVERY="${INTERVAL}s between checks"; fi
say "config: $CONFIG ($TITLE, label $LABEL, $EVERY)"

# --jira and --rules work on their own: they do not install anything
if [ $JIRA = 1 ]; then setup_py jira; exit $?; fi
if [ $RULES = 1 ] && [ $SKILLS = 0 ]; then
  echo "Permission rules for a coding agent in auto mode (add to permissions.allow in ~/.claude/settings.json):"
  setup_py rules; exit 0
fi

# a pause an older version left is Manual now (the plist below follows); the page says it once too
WAS=; [ $DRY = 1 ] || WAS=$("$PY" "$REPO_DIR/bin/prwatch.py" pause-to-manual)
if [ -n "$WAS" ]; then
  INTERVAL=0
  if [ $((WAS % 3600)) = 0 ]; then BACK="$((WAS / 3600))h"; else BACK="$((WAS / 60))m"; fi
  say "Pause is now Manual: press Check now, or pick $BACK between checks to check by itself again"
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
else echo "$out" >&2; fail "gh must post as the login in config.json (\"me\"), or reviews would post under another name"; fi
if out=$(setup_py readable 2>&1); then say "every repo is readable"
elif [ $DRY = 1 ]; then echo "$out" | grep -v '^readable' | sed 's/^/• WARNING: /'
else echo "$out" | grep -v '^readable' >&2; fail "fix the repo names (owner/name) or your access, then run ./install.sh again"; fi
# 4. State folder
say "state folder: $STATE"
run mkdir -p "$STATE"

# 4b. bin/prw: PR Watch's own commands in Rust (a session reads a pinned library's files with `prw libfile`): built
#     here when cargo is, else the release's prebuilt. The app has its own. Never fails the install.
if [ $IN_APP = 0 ]; then
  if [ $DRY = 1 ]; then run "$PY" "$REPO_DIR/bin/update.py" prw
  elif out=$("$PY" "$REPO_DIR/bin/update.py" prw 2>&1); then say "$out"
  else say "WARNING: no bin/prw: sessions cannot read a library's files (install Rust from https://rustup.rs, then ./install.sh). $out"; fi
fi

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
      -e "s|__CONFIG_ENV__|${CONFIG_ENV//&/\\&}|g" -e "s|__STATE_DIR__|$STATE|g" \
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
# the first check runs at load, as Check now's does, also when the last one ended less than an interval ago
if [ "$INTERVAL" != 0 ]; then run touch "$STATE/.pr-watchd.check-now"; fi
if "$LAUNCHCTL" print "$DOMAIN/$LABEL" > /dev/null 2>&1; then run "$LAUNCHCTL" bootout "$DOMAIN/$LABEL"; fi
run "$LAUNCHCTL" enable "$DOMAIN/$LABEL"
run "$LAUNCHCTL" bootstrap "$DOMAIN" "$PLIST"
if [ "$INTERVAL" = 0 ]; then say "manual checking: no check until you press Check now on the dashboard"; fi

# 6. Desktop app: the dashboard in a window, the "your turn" count in the menu bar (this checkout's files and config)
if [ $APP = 1 ]; then
  APP_PATH="$HOME/Desktop/$TITLE.app"
  if [ $DRY = 1 ]; then echo "  would run: bin/build-app.sh --link \"$APP_PATH\""
  elif out=$("$REPO_DIR/bin/build-app.sh" --link "$APP_PATH" 2>&1); then say "Desktop app: $APP_PATH"
  else echo "$out" | tail -3 | sed 's/^/  /'; say "WARNING: Desktop app not built; the dashboard opens with: $PY dashboard/server.py --open"; fi
fi

# 7. Optional: skills for a coding agent: a writable copy of each in <state_dir>/skills, linked from
#    ~/.claude/skills; an update merges your edits with the new release (bin/skillsync.py)
if [ $SKILLS = 1 ] || [ $TICKET_WORKFLOW = 1 ]; then
  SKILL_ARGS=(); [ $DRY = 1 ] && SKILL_ARGS+=(--dry-run); [ $FORCE_SKILLS = 1 ] && SKILL_ARGS+=(--force)
  [ $TICKET_WORKFLOW = 1 ] && SKILL_ARGS+=(--ticket-workflow); [ $SKILLS = 0 ] && SKILL_ARGS+=(--only-extras)
  setup_py skills ${SKILL_ARGS[@]+"${SKILL_ARGS[@]}"} | sed 's/^/• /' || say "WARNING: the skills were not installed"
fi
#    The ticket board: a Claude Code plugin from this copy's marketplace (bin/skills/ticketboard.py); off removes it
if [ $TICKET_BOARD = 1 ] || [ $NO_TICKET_BOARD = 1 ]; then
  BOARD_ARGS=(); [ $NO_TICKET_BOARD = 1 ] && BOARD_ARGS+=(--off)
  if [ $DRY = 1 ]; then say "ticket board: would $([ $NO_TICKET_BOARD = 1 ] && echo remove || echo install) the Claude Code plugin"
  else setup_py ticket-board ${BOARD_ARGS[@]+"${BOARD_ARGS[@]}"} | sed 's/^/• /' || say "WARNING: the ticket board was not changed"; fi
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
