# Now (2026-10-22 ~02:00, pr-watch-dev, before /clear)

This file holds only this block: each hand-over replaces it (the maintainer, 2026-10-20). After /clear the hook types "resume" and hands this block over.

RULE (memory one-job-per-session): this chat does no work. Investigations, builds, fixes, mockups and queuing go to background agents; the chat analyzes and discusses.

- API credit: $69.28 of $200 left at ~01:40, burning $5-18/h (80% is cache rereads). It likely runs out today. Stopgap watcher pid 96193 (scratchpad of session 5274216c: credit-watch.sh, credit-watch.log) removes dev/state/api-key.on on the first "Credit balance is too low" / billing_error and exits. When it fires: the feature and bug runners STOP and the tools runner PARKS its item. Resume them (dev/run-queue.sh) and put the parked tools item back from work.md's Waiting. The real fix is queued in tools, pinned 2nd.
- The dev checkout was 111 commits behind (since 2026-10-21 14:23: my local edits to dev/memory/MEMORY.md and queue-order.md blocked takeMain in dev/runner/ts/toolsworld.mjs). It was fast-forwarded by hand 2026-10-22 ~01:30, notes kept, nothing committed. `dev/run-queue.sh restart` was asked: queue, bugs and tools restart after their items. Commit dev/memory and dev/notes in the next batched queue push, or it stalls again.
- Tools queue (files in dev/queue/tools/, added with runner/queue-add.py --lane tools): 1 tests runner, 2 API-credit fallback, 3 queue as a folder (XL, 3 parts), then the rotation, then the three polish items last (NOW row, SETTINGS boxes, lane sections, now relabelled polish).
- Queued today (app and bugs inbox, not built): docker-logins stand-in (bugs 01); fold chevron stays (bugs 01, cause minerow.css padding); branch let-go (bugs 02); story-card-words (bugs 03, M: a delivered story leaves My PRs, the sentence owner matches the PR rows, the plan count uses the review verdict, …); jira-shortest-path (bugs 03, M); scroll-stays (bugs 04, L); interval "1m between checks" (01); PR card redesign (08, L, spec dev/specs/card-redesign.md; builds after scroll part 1); ticket card redesign (19, L, spec dev/specs/ticket-redesign.md); reduce-animations (being queued). The specs and pictures in dev/specs are untracked.
- In flight: mockups for the review-band cards (scratchpad/reviewing/ of session 5274216c: now, A spacing, B divider). Send them to the maintainer; queue after a yes.
- Waits for the maintainer:
  - PR card's ⋯ menu: drop "Open in Jira" (the key link opens Jira)? I recommended yes.
  - Ticket comments: show everyone's (the mockup) or only the maintainer's account's (the Oct 19 rule)? I recommended everyone's.
  - Tools item: the runner commits dev/memory and dev/notes itself, and a blocked self-update shows on the board and is reported here. Not answered yet.
  - Two queuing-agent choices on the PR card (Settled list into the Review, chat and plan fold; Copy all, Open terminal and Stop into ⋯): not objected to.
- API-4664: moved to Ready to Test by hand by the maintainer. API-4950 #120 has its fix session running. API-4953's ops change waits for the maintainer's go in the ops repo's session (ops-77).
- macOS "tmux would like to access data from other apps": tap Allow until bugs/01-docker-logins ships.
- Overnight (cron :17/:47 in pr-watch-dev): the company GitHub unreachable since 03:24 (VPN?); runners paused by the network pause, go on by themselves. Local DECISIONS/memory/notes/specs edits uncommitted, the cron pushes them when GitHub answers. 04:03: nothing else to do.
- Queued overnight (inbox, S · bug): first-state-no-row (app, bin/core/statemachine.py: a PR's first reading is never a forbidden move; stops the flow watch's "no row from none" lines); plan-session-in-flight (tools, the board shows a running plan as Build "planning", both lanes).
- 05:59: the Mac sleeps on and off (pmset: DarkWake from Deep Idle; load 30-47 on waking); GitHub still unreachable since 03:24, runners paused, nothing to do.
