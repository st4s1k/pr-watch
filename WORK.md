# Ticket board: work

## Now

Done 2026-10-07: read.py in TypeScript (0.20.0), and the slow, silent story pick (0.21.0); see DECISIONS.md. Nothing
in progress: pick from Open.

## Open

- At 60 columns (the pane's floor) the subtasks card overflows: it needs about 76. Width tests start at 80 until then.
- The Channels card, auto-rejoin and join tracking go once the pr-watch session says its channel-free release is out;
  ask it when unsure.
- Slack: thread links only. Reading replies needs a Slack token; the maintainer has not decided (asked 2026-10-06).
- Offered, not chosen: Claude starting the other repo's session itself (tmux) when none runs.
- check.sh's "ALL CHECKS PASSED" stays. If it ever changes, pr-watch-dev changes create-mod and the devboard first,
  then tells this session (agreed 2026-10-07; the board's three writing exceptions are now general rules in
  pr-watch-tools specs/writing-std.md, "Where a rule gives way").
