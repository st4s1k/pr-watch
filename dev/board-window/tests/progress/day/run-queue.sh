#!/bin/bash
# stand-in for the tests: only `usage` answers, with the two lines run-queue.sh usage prints
[ "$*" = usage ] || exit 0
cat <<'EOF'
last 5 h 12.3 M · today 45.6 M · 7 days 300.1 M units
  45 % of this 5 h window (resets 17:30) · 37 % of the week (resets Mon 02 07:00), 6 % a day left to spend; calendar 33 %, 4 points ahead, no pause from Sun 20:00, 37.4 % with this Mac's use since it reached 37 % (live, from Anthropic)
EOF
