#!/bin/bash
# The runner started before the "wait for GitHub" change stops when a push fails 5 times; restart it on that commit
# (the new code waits for GitHub and builds the next item meanwhile). Ends after the first push or stop.
T=$(cd "$(dirname "$0")" && pwd); REPO="$HOME/Workspace/pr-watch"; n=$(wc -l < "$T/queue.log")
until tail -n +$((n + 1)) "$T/queue.log" | grep -q "pushed \|push failed 5 times\|stopping\|stopped"; do sleep 20; done
new=$(tail -n +$((n + 1)) "$T/queue.log")
echo "$new" | grep -q "push failed 5 times" || exit 0
sha=$(echo "$new" | grep -o "replayed over the release: [0-9a-f]*" | tail -1 | awk '{print $NF}')
[ -z "$sha" ] && sha=$(echo "$new" | grep -o "suite [0-9a-f]*:" | tail -1 | awk '{print $2}' | tr -d :)
until ! tmux has-session -t pr-watch-queue 2>/dev/null; do sleep 10; done
"$T/run-queue.sh" start "$(git -C "$REPO" rev-parse "$sha")"
