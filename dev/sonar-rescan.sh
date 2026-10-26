#!/bin/bash
# sonar-rescan.sh: scans origin/main into the local SonarQube (project pr-watch, http://localhost:9000) and prints
# the open Reliability, Security and Maintainability counts and the quality gate. The scanner (@sonar/scan, npm) runs on the
# Mac on a plain copy (it can't follow a worktree's git link); the Docker image is amd64 only and its emulated Node
# died in the JS/TS part. Its token is a one-scan PROJECT_ANALYSIS_TOKEN, never printed, revoked
# on exit. Needs Docker running (the server is in it), node 22.18+ and the sonar CLI logged in (~/.local/share/sonarqube-cli/bin/sonar).
# The JavaScript/TypeScript part gets 4 GB; a failed scan prints its first ERROR line, then the last 5 (20 with no ERROR line).
# --quiet: the scan only, nothing printed but an error (the tests job's, runner/ts/sonar.ts reads the issues itself);
# exit 3: Docker or the server is down (skipped), 1: the scan failed.
# A build's own check (runner/ts/sonarcheck.ts) adds: --project <key> (default pr-watch: the throwaway project),
# --dir <path> (scan that folder, not origin/main: no fetch) and --only <a,b> (just those files of it, plus the
# properties file). A killed scan stops at once and revokes its token at once (the trap).
set -eo pipefail
cd "$(dirname "$0")/.."
SONAR=~/.local/share/sonarqube-cli/bin/sonar
quiet= project=pr-watch dir= only=
while [ $# -gt 0 ]; do
  case "$1" in
    --quiet) quiet=1 ;;
    --project) project=$2; shift ;;
    --dir) dir=$2; shift ;;
    --only) only=$2; shift ;;
  esac
  shift
done
docker info >/dev/null 2>&1 || { echo "Docker not running"; exit 3; }    # first: the server runs in it
curl -sf http://localhost:9000/api/system/status | grep -q '"UP"' || { echo "SonarQube not running"; exit 3; }
json() { python3 -I -c "import json,sys; t=sys.stdin.read(); print(json.loads(t[t.index('{'):])$1)"; }

. dev/runner/ts.sh
node=$(find_node) || { echo "no node 22.18 or newer"; exit 1; }
copy=$(mktemp -d) scan= name="pr-watch-rescan-$(date +%s)-$$"  # short: a token name has a length limit
kill_tree() { local c; for c in $(pgrep -P "$1"); do kill_tree "$c"; done; kill "$1" 2>/dev/null || true; }   # npx > node > java
cleanup() {
  [ -z "$scan" ] || kill_tree "$scan"
  "$SONAR" api post /api/user_tokens/revoke --data "{\"name\":\"$name\"}" >/dev/null 2>&1 || true
  rm -rf "$copy" "$copy.log"
}
trap cleanup EXIT
trap 'exit 143' TERM INT                         # bash runs a trap between commands: the scan below runs in the background
if [ -n "$dir" ]; then
  # shellcheck disable=SC2086
  # the tsconfig files go along: the type-aware rules read them
  tar -C "$dir" -cf - ${only//,/ } dev/sonar-project.properties $(git -C "$dir" ls-files '*tsconfig*.json') | tar -x -C "$copy"
else
  git fetch -q origin main
  git archive origin/main | tar -x -C "$copy"
fi
# the devboard tsconfig extends the plugin types: the folder is git-excluded, so the copy lacks it (as in devboard/check.sh)
# (the ticket board's tsconfig extends them too)
for plugin in dev/devboard plugins/ticketboard/ticketboard; do
  [ -d "$copy/dev/devboard/plugin-types" ] && [ -d "$copy/$plugin" ] && mkdir -p "$copy/$plugin/.claude-plugin/types" \
    && cp -R "$copy/dev/devboard/plugin-types/." "$copy/$plugin/.claude-plugin/types/" || true
done
SONAR_TOKEN=$("$SONAR" api post /api/user_tokens/generate \
  --data "{\"name\":\"$name\",\"type\":\"PROJECT_ANALYSIS_TOKEN\",\"projectKey\":\"$project\"}" | json "['token']")
export SONAR_TOKEN

[ -n "$quiet" ] || echo "scanning ${dir:-origin/main ($(git rev-parse --short origin/main))} …"
# qualitygate.wait: the scanner returns once the server has processed the scan, so the counts below are the new ones
( cd "$copy" && PATH="$(dirname "$node"):$PATH" exec npx --yes @sonar/scan@5.0.2 -Dsonar.host.url=http://localhost:9000 \
  -Dproject.settings=dev/sonar-project.properties -Dsonar.projectKey="$project" -Dsonar.scm.disabled=true \
  -Dsonar.javascript.node.maxspace=4096 -Dsonar.qualitygate.wait=true >"$copy.log" 2>&1 ) &
scan=$!
wait $scan || grep -q "QUALITY GATE STATUS" "$copy.log" \
  || { grep -m1 'ERROR' "$copy.log" && tail -5 "$copy.log" || tail -20 "$copy.log"; exit 1; }

[ -z "$quiet" ] || exit 0
for quality in Reliability Security Maintainability; do
  q=$(echo $quality | tr a-z A-Z)
  echo "$quality: $("$SONAR" api get "/api/issues/search?componentKeys=pr-watch&impactSoftwareQualities=$q&issueStatuses=OPEN,CONFIRMED&ps=1" | json "['total']") open"
done
echo "gate: $("$SONAR" api get "/api/qualitygates/project_status?projectKey=pr-watch" | json "['projectStatus']['status']")"
