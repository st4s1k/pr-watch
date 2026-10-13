# Ticket board: work

## Now

Done 2026-10-09: 0.28.4, Refresh in the Stories view takes clicks and spins beside itself; 0.29.0, the start
question asks in the pane, and `/ticketboard KEY` asks too for a story with no branch; both checked with real mouse
events in tmux; 0.29.1, a subtask's state says "no branch", "drafted" or "ready for PR"; see DECISIONS.md. pr-watch-dev took devboard's same fault (queued in pr-watch-tools work.md, a6ac6ff)
and added the fault and the tmux click check to create-mod; it reports back only if its fix differs.

Done 2026-10-10: 0.30.0, a click on any card's heading folds the card, remembered for every session (the
maintainer's ask for the dev board, brought by pr-watch-dev, which builds the same there). Checked with real mouse
clicks in tmux. 0.31.0, the Sessions card shows only sessions that run (16 of 22 were dead, left by closed IntelliJ
tabs), with repeated names told apart; one rule with pr-watch-dev, which fixes PR Watch's sessionlist.py and the dev
board the same way; 0.31.1, one dim line says how many closed terminals the card hid.

Done 2026-10-12: 0.32.0, `/ticketboard KEY` outside a service repo (the maintainer hit "Unknown command" in
acme-architecture) shows the story from its own repo, and only shows it. 0.32.1, it names the session after its
own repo (`ABC-4766-architecture`). Both checked in tmux there. 0.33.0, a ticket with no subtasks is its own one
subtask (ABC-4766 showed planning 1 of 6 with PR #198 open); read on the real ABC-4766. 0.34.0, a subtask closed
in Jira with no PR of its own open is done (ABC-4655-billing's report: a bug fixed under other tickets' PRs showed
0/6); read on the real ABC-4655.

Done 2026-10-13: 0.35.0, a linked ticket's new status (a blocker moved, say) is told to the session as the plugin's
message; the story and its subtasks are not. Not yet seen live. 0.36.0, a linked ticket's PRs in any repo and their
deploy run on main, on the card and told the same way (ABC-4766-pricing's a and b). Not yet seen live. 0.37.0, a
check WORK.md declares (`Check: AC 5 waits on 404 from <urls>`), read every 2 minutes since 0.37.1 (the four ticket sessions told), its changes told (their c).
The skill's table and rule changed with it. Told the four ticket sessions about 0.36.0 and 0.37.0;
ABC-4766-pricing got the check syntax for AC 5 and drops its poller. Told the open ticket sessions (ABC-4766-pricing,
ABC-4766-platform, PRC-023-pricing, BIL-013-billing); no reply asked. Nothing in progress: pick from Open.
0.37.2, pr-watch-dev's read-under-way fault: a read asked for while one runs gets one more after it (the Jira card
after a pick, a planning step); "Starting" no longer ends on the last story's board. No reply asked.
0.37.3, no real names or machine paths in the current files, for the move into pr-watch (pr-watch-dev's ask).
The dev board's press counter (pr-watch-tools 20d8e2e) is not mirrored: here only read() writes the board's data, so
an old read never replaces a press's result; the pin guard and 0.37.2's read-again cover the rest.

## Open

- At 60 columns (the pane's floor) the subtasks card overflows: it needs about 76. Width tests start at 80 until then.
- Slack: thread links only. Reading replies needs a Slack token; the maintainer has not decided (asked 2026-10-06).
- Offered, not chosen: Claude starting the other repo's session itself (tmux) when none runs.
- check.sh's "ALL CHECKS PASSED" stays. If it ever changes, pr-watch-dev changes create-mod and the devboard first,
  then tells this session (agreed 2026-10-07; the board's three writing exceptions are now general rules in
  pr-watch-tools specs/writing-std.md, "Where a rule gives way").
- A linked ticket's PRs (0.36.0), known limits, left until a real case (the maintainer, 2026-10-13: "skip it"): the
  search asks gh's default host only, so a repo on another GitHub address shows no PRs; a deploy is only a workflow
  whose name says deploy; the search is not limited to an org.
- The move into the pr-watch repo (agreed with pr-watch-dev, 2026-10-13): this repo, with its history, goes to
  pr-watch/plugins/ticketboard/ with the tools move; pr-watch-dev says when it is done, and work goes on there after.
  Its cutover script re-points Claude Code's `skills/ticketboard` link; PR Watch's own marketplace lists the plugin
  (`./plugins/ticketboard/ticketboard`), nothing is installed from a marketplace on this Mac. After the move: delete
  `.claude-plugin/marketplace.json` (ticket-tools). The config stays read through jira-ticket's `config.sh`.
