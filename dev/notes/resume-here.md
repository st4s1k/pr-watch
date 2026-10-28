# Now (2026-10-28 01:05 EET, pr-watch-dev)

- The maintainer is asleep: "fix without asking, continue the work"; "I like waking up and seeing progress after many hours of sleep, so please don't disappoint". An hourly cron (:17, job 7d655368, session-only) checks the runners and fixes stalls; it does nothing when all is fine.
- VIP shipped (a1e1243): `run-queue.sh vip|unvip <lane> <item>`, marks in state/vip-<lane>.json; skips only the gate and Bugs first, every pause you set holds. build-now is gone. Restart ordered 00:51 (each runner after its item).
- VIPs all shipped by 04:28: sm-step5-1..3 (bugs); item-header, queue-lifecycle, login-wait, board-bugs-wait, devboard-cpu (tools). Tools goes on: lanes-table, then runner-holds-2.
- Shipped tonight: sm-step3, libfile --find (abeae4de8), tools Build now, keep-staircase (end of day learned; red stop line a staircase), VIP.
- Week chart top cut off: agent pushed 155eb1d7f (02:15): past 128 columns the picture kept full height while width capped at 2048, so the box cropped its top; now shrinks both ways. Not seen on screen: the maintainer checks the chart once (if the pane is under 128 columns, the cause is elsewhere).
- Queued tonight: rebased-not-pushed (bugs), recent-once (bugs, merge clean-up lines written twice), board-queue-counts (bugs), sprint-status-groups and settings-claude-section (app; the maintainer: not VIP), merged-row got #201's sighting. DECISIONS 0c12839fc: sprint groups by Jira status up to Pending open; instructions move to Claude Code.
- After step 3 ships: the state log "would refuse Held → Merging" (#201 at 21:03Z) is a missing row in the table; check it.
- PRs: #201 merged 23:04 (API-3939 Ready to Test); its after-merge runs in API-3939 · Implementing. #126 (API-5169) open. Never End tmux …-API-4951 (API-5169's live session).
- A Plan start died at 11:43 in the wrong repo; I moved it to the story's repo and ran it in the open 12:00: its session ran, but the tests subtask went before the code it tests (deadlock); 12:12 I swapped them: the code subtask plans now, the tests one waits for its PR with its plan kept. VIP bugs: start-dies, subtask-repo-from-story; queued subtask-triage (DECISIONS 900650d6a). Left: the dead start's empty worktree.
- WAITS for the maintainer: nothing.
- RULES kept: decisions as quizzes, my pick first; mockups before UI items; agents do the work (Sonnet, Opus for design). Queue: `dev/run-queue.sh queue-add <name> <file> --lane …`; `queuedir park|unpark`; edit items in dev/queue + commit + push origin HEAD:queue. DECISIONS: fetch, rebase --autostash origin/main, push origin HEAD:main. zsh: never `echo ===` (=cmd expansion). Private notes never in dev/notes.

This file holds only this block: each hand-over replaces it (the maintainer, 2026-10-20). After /clear or a restart the hook types "resume" and hands this block over.
