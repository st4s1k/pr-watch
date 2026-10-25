#!/bin/bash
# sonar-rescan.sh: scans origin/main into the local SonarQube (project pr-watch, http://localhost:9000) and prints
# the open Reliability, Security and Maintainability counts and the quality gate. The scanner runs in Docker on a plain
# copy (it can't follow a worktree's git link); its token is a one-scan PROJECT_ANALYSIS_TOKEN, never printed, revoked
# on exit. Needs Docker running and the sonar CLI logged in (~/.local/share/sonarqube-cli/bin/sonar).
# --quiet: the scan only, nothing printed but an error (the tests job's, runner/ts/sonar.ts reads the issues itself);
# exit 3: Docker or the server is down (skipped), 1: the scan failed.
set -eo pipefail
cd "$(dirname "$0")/.."
SONAR=~/.local/share/sonarqube-cli/bin/sonar
quiet=; [ "$1" = --quiet ] && quiet=1
docker info >/dev/null 2>&1 || { echo "Docker not running"; exit 3; }    # first: the server runs in it
curl -sf http://localhost:9000/api/system/status | grep -q '"UP"' || { echo "SonarQube not running"; exit 3; }
json() { python3 -I -c "import json,sys; t=sys.stdin.read(); print(json.loads(t[t.index('{'):])$1)"; }

git fetch -q origin main
copy=$(mktemp -d) name="pr-watch-rescan-$(date +%s)"
cleanup() { "$SONAR" api post /api/user_tokens/revoke --data "{\"name\":\"$name\"}" >/dev/null 2>&1 || true; rm -rf "$copy"; }
trap cleanup EXIT
git archive origin/main | tar -x -C "$copy"
SONAR_TOKEN=$("$SONAR" api post /api/user_tokens/generate \
  --data "{\"name\":\"$name\",\"type\":\"PROJECT_ANALYSIS_TOKEN\",\"projectKey\":\"pr-watch\"}" | json "['token']")
export SONAR_TOKEN

[ -n "$quiet" ] || echo "scanning origin/main ($(git rev-parse --short origin/main)) …"
# qualitygate.wait: the scanner returns once the server has processed the scan, so the counts below are the new ones
docker run --rm -e SONAR_HOST_URL=http://host.docker.internal:9000 -e SONAR_TOKEN -v "$copy":/usr/src \
  sonarsource/sonar-scanner-cli -Dproject.settings=dev/sonar-project.properties -Dsonar.scm.disabled=true \
  -Dsonar.qualitygate.wait=true >"$copy.log" 2>&1 || grep -q "QUALITY GATE STATUS" "$copy.log" \
  || { tail -20 "$copy.log"; rm -f "$copy.log"; exit 1; }
rm -f "$copy.log"

[ -z "$quiet" ] || exit 0
for quality in Reliability Security Maintainability; do
  q=$(echo $quality | tr a-z A-Z)
  echo "$quality: $("$SONAR" api get "/api/issues/search?componentKeys=pr-watch&impactSoftwareQualities=$q&issueStatuses=OPEN,CONFIRMED&ps=1" | json "['total']") open"
done
echo "gate: $("$SONAR" api get "/api/qualitygates/project_status?projectKey=pr-watch" | json "['projectStatus']['status']")"
