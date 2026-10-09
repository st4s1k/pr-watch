# Ticket board: work

## Now

Done 2026-10-09: 0.28.4, Refresh in the Stories view takes clicks and spins beside itself; checked with real mouse
events in tmux; see DECISIONS.md. Nothing in progress: pick from Open.

## Open

- devboard likely has the same fault: a tall card scrolled down takes the clicks of what is under it. Sent to
  pr-watch-dev 2026-10-09: check devboard, add the fault and the tmux real-click check to create-mod. Waits on its reply.
- At 60 columns (the pane's floor) the subtasks card overflows: it needs about 76. Width tests start at 80 until then.
- Slack: thread links only. Reading replies needs a Slack token; the maintainer has not decided (asked 2026-10-06).
- Offered, not chosen: Claude starting the other repo's session itself (tmux) when none runs.
- check.sh's "ALL CHECKS PASSED" stays. If it ever changes, pr-watch-dev changes create-mod and the devboard first,
  then tells this session (agreed 2026-10-07; the board's three writing exceptions are now general rules in
  pr-watch-tools specs/writing-std.md, "Where a rule gives way").
