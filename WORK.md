# Ticket board: work

## Now

Done 2026-10-09: 0.28.3, the buttons under the cards get a width, so they should take clicks; see DECISIONS.md.
Waits on the maintainer's click (Open, first item).

## Open

- Refresh under the Stories card took no hover or click in the real pane. 0.28.3 gives the loose row's box the card's
  width, as devboard does. The maintainer clicks Refresh, "Open WORK.md" and "▸ 7 closed" to confirm.
- At 60 columns (the pane's floor) the subtasks card overflows: it needs about 76. Width tests start at 80 until then.
- Slack: thread links only. Reading replies needs a Slack token; the maintainer has not decided (asked 2026-10-06).
- Offered, not chosen: Claude starting the other repo's session itself (tmux) when none runs.
- check.sh's "ALL CHECKS PASSED" stays. If it ever changes, pr-watch-dev changes create-mod and the devboard first,
  then tells this session (agreed 2026-10-07; the board's three writing exceptions are now general rules in
  pr-watch-tools specs/writing-std.md, "Where a rule gives way").
