#!/bin/bash
# stand-in for the tests: only `usage` answers, with the two lines run-queue.sh usage prints
[ "$*" = usage ] || exit 0
cat <<'EOF'
last 5 h 3.3 M · today 15.6 M · 7 days 100.1 M units
  12 % of this 5 h window (resets 14:10) · 30 % of the week (resets Mon 02 07:00), 10 % a day left to spend; calendar 33 %, 3 points to spare, no pause from Sun 20:00, 30.4 % with this Mac's use since it reached 30 % (live, from Anthropic)
EOF
