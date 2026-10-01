#!/bin/bash
# Prints one value from the pr-watch config.json:  config.sh <key>
#   me, tickets_dir, jira_site, jira_team, state_dir, title, label, repo_dir (the pr-watch repo),
#   reference_repos and approval_skip_checks (one per line), services (the watched repos' names, one per line),
#   folders (each repo a session may sit in, one per line: <name> <tab> <folder>)
# Works through the ~/.claude/skills/<name> link: it resolves its real folder first, then finds pr-watch through
# ../.pr-watch (the installed copy in pr-watch's state folder), ../.. (the skill inside pr-watch itself) or the app.
DIR=$(cd "$(dirname "$0")" && pwd -P)
REPO=$(head -1 "$DIR/../.pr-watch" 2>/dev/null || true)
[ -f "$REPO/bin/prwatch.py" ] || REPO=$(cd "$DIR/../.." && pwd -P)
[ -f "$REPO/bin/prwatch.py" ] || REPO="/Applications/PR Watch.app/Contents/Resources/pr-watch"
case "${1:-}" in
  "") sed -n '2,6p' "$0"; exit 2 ;;
  services) exec /usr/bin/python3 "$REPO/bin/prwatch.py" services ;;
  folders) exec /usr/bin/python3 "$REPO/bin/prwatch.py" folders ;;
  *) exec /usr/bin/python3 "$REPO/bin/prwatch.py" get "$1" ;;
esac
