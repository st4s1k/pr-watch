#!/bin/bash
# Waits for the hand-started ship to end (a release or a failure line), then starts the runner (it takes the inbox).
T=$(cd "$(dirname "$0")" && pwd); n=$(wc -l < "$T/queue.log")
until tail -n +$((n + 1)) "$T/queue.log" | grep -q "released\|failed\|stopping\|still failing"; do sleep 20; done
until ! tmux has-session -t pr-watch-ship 2>/dev/null; do sleep 10; done
tail -n +$((n + 1)) "$T/queue.log" | grep -q "released" && "$T/run-queue.sh" start
