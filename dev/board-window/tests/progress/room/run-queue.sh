#!/bin/bash
# stand-in for the tests: only `usage` answers, with the two lines run-queue.sh usage prints
[ "$*" = usage ] || exit 0
cat <<'EOF'
last 5 h 18.3 M · today 55.6 M · 7 days 400.1 M units
  71 % of this 5 h window (resets 17:10) · 52 % of the week (resets Mon 02 07:00), 4 % a day left to spend; calendar 40 %, 12 points ahead, on pace again about Sun 02:10, no pause from Sun 20:00, 52.4 % with this Mac's use since it reached 52 % (live, from Anthropic)
EOF
