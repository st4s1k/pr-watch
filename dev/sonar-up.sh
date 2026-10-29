#!/bin/bash
# sonar-up.sh: makes sure the local SonarQube (http://localhost:9000) is up before a scan. Exit 0: up. Exit 3: it cannot
# be, and the one line it prints says why (Docker not running, no SonarQube container, the start failed, not up in 3 min).
# A stopped `sonarqube` container (a Docker restart does that) is started and waited for, the maintainer 2026-10-27:
# "not the stopped container, it's easily startable"; then it prints "sonar: started its stopped container" on stderr.
# SONAR_WAIT and SONAR_POLL (seconds) are for the tests.
wait=${SONAR_WAIT:-180} poll=${SONAR_POLL:-5}
up() { curl -sf http://localhost:9000/api/system/status | grep -q '"UP"'; }
docker info >/dev/null 2>&1 || { echo "Docker not running"; exit 3; }    # first: the server runs in it
up && exit 0
state=$(docker inspect -f '{{.State.Running}}' sonarqube 2>/dev/null) || { echo "no SonarQube container"; exit 3; }
if [ "$state" != true ]; then
  docker start sonarqube >/dev/null 2>&1 || { echo "SonarQube container did not start"; exit 3; }
  echo "sonar: started its stopped container" >&2
fi
for ((t = 0; t < wait; t += poll)); do    # running but not UP yet (just started, or still starting): wait
  up && exit 0
  sleep "$poll"
done
echo "SonarQube not up after $((wait / 60)) min"; exit 3
