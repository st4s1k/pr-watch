#!/bin/bash
# Waits for the runner's next "stopped (STOP file)" line, then starts it again (it reloads run-queue.sh).
T=$(cd "$(dirname "$0")" && pwd); n=$(wc -l < "$T/queue.log")
until tail -n +$((n + 1)) "$T/queue.log" | grep -q "stopped (STOP file)\|stopping"; do sleep 30; done
tail -n +$((n + 1)) "$T/queue.log" | grep -q "stopped (STOP file)" && "$T/run-queue.sh" start
