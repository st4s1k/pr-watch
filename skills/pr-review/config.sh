#!/bin/bash
# Prints one value from the pr-watch config.json:  config.sh <key>
#   me, tickets_dir, jira_site, jira_team, state_dir, title, label, repo_dir (the pr-watch repo),
#   reference_repos and approval_skip_checks (one per line), services (the watched repos' names, one per line)
# Works through the ~/.claude/skills/<name> link: it resolves its real folder first.
DIR=$(cd "$(dirname "$0")" && pwd -P)
REPO=$(cd "$DIR/../.." && pwd -P)
case "${1:-}" in
  "") sed -n '2,5p' "$0"; exit 2 ;;
  services) exec /usr/bin/python3 "$REPO/bin/prwatch.py" services ;;
  *) exec /usr/bin/python3 "$REPO/bin/prwatch.py" get "$1" ;;
esac
