# Now (2026-10-19 ~17:50, pr-watch-dev, before /clear)

- 22:30 tests: about 19 test classes fail on v1.201-v1.203 with the disk quiet, so real. test_update.Release fails on "no cargo" (release.sh now needs cargo for the Rust trial; the test sandbox has none). The tests job queues what still fails after its rerun of v1.203.2 (~22:28): next round, check they are queued.

- 21:15 Start on API-4953 (pressed by dev via the dashboard's POST /api/tickets/start, token + Origin) refused: "Your session is on it" (the maintainer's own session named with the key, and its WORK.md in the tickets folder: bin/ticketfacts.py). Asked the maintainer: end that session + rename its WORK.md to NOTES.md, then Start again. Proposed item: Start reachable remotely and a Hand over to PR Watch on a ticket you began.

- 21:07 On the maintainer's word ("gotta allow multiple ticket implementation at the same time"): Sessions at once (tickets.at_once) 1 -> 2 in the app's config; a check-now made My tickets read Jira again (18:04Z): API-4953 Reopened, startable. Plan would not take it by itself: its sprint (22) is future, Plan takes active sprints only. The maintainer presses Start.

- 20:55 the API-4953 session asked how PR Watch takes API-4953 end to end (the maintainer: "undo all and let pr watch app auto build and review the ticket"). Answered: Start needs To Do category (move it back, e.g. Reopened); one session = one repo, so the ops line (the ops repo, auto_review off) best as its own ticket, the maintainer's call; Plan waits (at_once 1, API-4664 holds it, working hours), so Start by hand once in To Do. #107: h3/h5 closed; queued bug 'handed change done that is already on the PR says done, on the PR'. Disk: 2 rounds above 6000 ops/s, no strays but the old test run.

- 20:45 STATE for a new session: the maintainer is away; I am in charge (watch job every 20 min: runners, Mac load, app+dashboard, ticket board, sessions; it is session-only, so after /clear set it again with CronCreate from the same 6 steps). #109: Fixing #109 sent f1 and the test line; waits for the review's read and the push word after 08:00 (API-4664, 20:44). Open for the maintainer: dev/notes/disk-load-2026-10-19.md (4 choices) and open-questions memory (handed-bug clash, stale "stuck" alarm bug). Tools item queued: work folders in pr-watch-work.noindex.

- 20:40 watch round: runners fine; PR Watch checks stop at 20:00 (working hours 08-20, after_hours_interval 0: the maintainer's setting, not a fault); #109 still held by the handed trap, way through re-sent to API-4664 (delivered): f1 resend, push word after 08:00. Disk 8154 ops/s (round 1 above 6000).

- 18:40 #109 push held: pushready says 'h1, h3 wait for the review to read the fix' (closed 15:33 after last read 15:28, same patch: queued bug 'Handed changes closed with no new code never hold Auto-push'). Sent API-4664 the #108 workaround (re-send unchanged work via f1, test line to ee6f305): send timed out, may have landed (last 'failed' one did). Proposed bug to the maintainer: auto-rebase tries GitHub's head of a PR whose handed move is done, then says stuck 'yours to do' (c67cc11d on #109).

- 18:20 #109 review answer on h2 (record 54d4c562f250: range-diff ee6f305 vs 3b4d1af, only args/imports, ready; test line needs the run on ee6f305) refused by threadreply.py (queued bug: handed changes). Relay to API-4664 failed: SendMessage fails twice, tmux paste denied by auto mode. Waits for the maintainer to paste it.

- 17:55 #108 PUSHED at 6097c0b. The push word reached Fixing #108 ~20 min late, only through the hook, naming no
  commit (patch id 8d0e5c3 confused it). Proposed bug to the maintainer (no answer yet): the push word goes at once
  and names the commit to push. #109 runs its tests, then h2 and push on PR Watch's word.

- #108: PR Watch gave the push word at 17:32 (fixpush.json offered = patch id 8d0e5c3, NOT a commit), but its
  actions.log has no "told to push" line and Fixing #108 sits idle at 6097c0b; GitHub 07fa0e4. Told API-4664 so
  (17:50); it asked Fixing #108 whether the word arrived and sends me the exact answer. If lost: queue a bug
  (offered recorded, word not sent/logged; check bin/pushfixes.py offer()/told()) and the way through for the fix
  session goes via API-4664 only. #109 waits for #108's push. Monitor (bash ls-remote loop) was watching heads.
- Today's #108 blocks, each worked around: open replaced h1-h3 held Auto-push (fix session closed them); then
  closed-after-last-read h1-h3 "unread" (re-sent work via f1); then f1 Tests line (review's text, settled 14:31Z).
- WAITS FOR THE MAINTAINER: groom found a clash: bug 7 "A handed change is never put to the review to answer"
  vs bug "Handed changes closed with no new code never hold Auto-push, and the review can answer a handed change"
  (2nd half). I recommended: keep bug 7, rewrite the push-trap bug (no review answer for handed changes; new code
  still read by the review; first half stays). Asked "rewrite it that way?" - no answer yet. Rewrite = remove+add
  in dev/inbox/bugs unless the bug runner already started it (then a follow-up item).
- Groom also: "docs/using/cards ... Waiting on the author" maybe done (picture not reshot); 7 test-failure bugs
  v1.180-182 maybe fixed: recheck after the tests job on v1.193.2.
- Queued today (this session): bugs Open terminal after "did not get the findings", Dependabot never turns main
  red, session reads its open list (pr-watch-ctl.sh open), handed push trap; tools item "groom on each add"
  (Queue+Bugs together, tools alone; daily groom goes). Swapped: reference-repo recheck (was "architecture"),
  Ready point 5 names no role. Fixed: bug inbox stuck since 13:30 (company string in item 30; c342adc1).
- Hierarchy lesson (memory sessions-report-to-dev "Reading counts too"): never read a fix/review session's window or
  its messages (talk.json); ask API-4664. PR Watch's own records (fixpush, handed, actions.log) are fine for app bugs.

# Now (2026-10-19 ~15:50, pr-watch-dev)
- 16:15 swapped in dev/inbox: reference-repo recheck (was "An architecture change…") and Ready (point 5 names no role).
  After the runner's apply: each in WORK.md once, the old titles gone (queue.log "dropped").

- 15:35 answer to API-4664 landed (its screen repeats the plan); no resend.
- GitHub still old: #107 e1e208d, #108 07fa0e4, #109 3b4d1af. #108's full build on 6097c0b still running
  (Fixing #108); push on PR Watch's word. #109 stopped its Maven run, waits for #108's head from API-4664.
- API-4664 watches GitHub and tells dev only if #108 lands off 6097c0b (then dev moves #109).

# Now (2026-10-19 ~15:25, pr-watch-dev)

- #108/#109: API-4664 moved them locally (6097c0b on e1e208d, ee6f305 on it); dev moved .dev/team-repo-108/-109
  onto those (clean). Handed as change h4 (#108) and h2 (#109) to the fix sessions: tests, push with lease on PR
  Watch's word, #109 after #108. Next: watch both push. Lesson: dev-no-orders-on-session-work (memory); bug inbox 36
  (story's session hands PR steps, plus the chain both ways). Chain: dev talks ONLY to API-4664.
- #107-#109 "stuck" (a510b55e): old sends held after load timeouts; bug inbox 37 (held timeout goes again).
  API-4664 told to relay open items itself or ask for Tell again.
- 15:35 answer to API-4664 (h2 is in the store, change-done passes; dev moves #109 if #108 lands off 6097c0b;
  Fixing #107 on Claude Code 2.1.301 refuses messages, use change or --resume) timed out: may have landed; resend
  ONCE only if no reply. Bugs 38 (known lists handed), 34 grew cherry-pick.
- Hover title shipped to main (eecda3de); worktree and branch removed.

# Now (2026-10-19 ~15:00, pr-watch-dev, before /clear)

- Settled today: DECISIONS "PR Watch knows only the tools it runs on" (2ee444fa); Rust trial queued as the
  library-file item ("Trial: ... first command in Rust"); memory tech-agnostic.md, items-by-title.md (call items by
  title, never "inbox item 21").
- Story API-4664 stack (#107 → #108 → #109):
  - #107 pushed e1e208d (by API-4664). Fixing #107's worktree moved by hand to e1e208d; its old staged h3 kept in
    the stash "API-4814 h3 staged on 1d428fc, superseded by e1e208d". CI on e1e208d was running.
  - #108 STUCK: must move onto e1e208d; Fixing #108 has no git rebase (refused), holds ff08865 (07fa0e4 + f1) unpushed.
    Put to the maintainer: PR Watch's conflict pass (the "Conflicts with feature/API-4814" row) or API-4664 does it.
    Not done by dev: that would go around the session's permissions.
  - #109: API-4664 owns the move (has 6ea6d58 on old 07fa0e4; told to hold and redo onto #108's new head).
    Fixing #109 told to leave the branch. Maintainer had typed "do the rebase anyway, I approve it" (unsent) into
    #109's window: asked which session should own #109, recommended API-4664. Waiting for the answer.
- Bug inbox added today: 32 frozen review (10 min rule), 33 worktree follows any push, 34 a session's list has
  what PR Watch asks (handed rebase grant + new release commands reach running sessions), 35 superseded handed
  items close. Tools inbox: 02 Errors card follows bugs by key (3 stale "queued" rows).
- Inbox items 20/21/22 (build of any tool / Rust trial / neutral examples): item 20 already shipped (164db85b).
- Offered, no answer: fewer reviews at once when the Mac's load is high (load 25-40 today); "wait for Maven" helper
  in skills (now covered by buildwait.py, shipped).
- Queue hover branch: the Card build shipped (5bd1c23b); merge queue-hover-title now (../pr-watch-work/hover).

# Now (2026-10-19 ~14:20, pr-watch-dev, before /clear)

- Shipped today: out-of-scope fold stays open (60dd8917); boy-scout rule: DECISIONS + runner prompts (8152afe3),
  skills pr-implement/pr-fix/pr-review (a75e89f4), ticket-workflow + code-style-rules in ~/.claude/skills (no repo);
  Day view budget mode draws the builds' line and use (738f757d).
- Inbox, waiting for the runner's apply (dev/inbox): replacements of Ready (09-ready-check, now with #107 "Your move"
  and #109 owner-less conflict folded in), ticket-change (03) and architecture (04) rechecks (reworded: they mark the
  review stale, no dependency on Ready), item 10 "Questions for others" (13-, Decisions merged in with the newest-wins
  rule; Decisions item removed); 02-session-says-wait, 11-session-now-line. Check after the apply that each landed
  once and the removes went through (queue.log "dropped").
- Bugs inbox: 30 (review marked "waiting for your answer" while working, #115), 31 (tab badge 2 vs header "3 need you").
- #107/#109: API-4664 Implementing redoes #107 from ebf11b6, pushes #109 6ea6d58 on 3b4d1af; it sends me the new
  heads, then tell "API-4814 · Fixing #107" to drop its staged h3. Its first message from me failed to deliver; my OK
  to its redo plan reached it.
- Queue hover (branch queue-hover-title, ../pr-watch-work/hover): merge once the tools Card build ships (it was in
  "check" at 13:52, waiting for the bug runner's release).
- Folded 14:3x: speed-limit rate choice into tools work.md item 2, auto (item 3) reuses its rate line (pushed).
- Open with the maintainer: three process suggestions (queue-edit.py, a related-items check before queuing, a one-file
  board test run); not queued.

# Now (2026-10-19 ~13:40, pr-watch-dev)

- Shipped: out-of-scope fold stays open (60dd8917); boy-scout rule in DECISIONS + runner prompts (8152afe3) + skills
  pr-implement/pr-fix/pr-review (a75e89f4); ticket-workflow, code-style-rules edited in ~/.claude/skills (not in a repo).
- IN FLIGHT: Day view budget mode had no builds' line: worktree ../pr-watch-work/dayline (branch day-builds-line):
  dayview.ts Builds + inDay/buildsIn, daychart.ts blue lines, tests/budget.test.ts new test. check.sh was running.
  Then merge to main, push, remove worktree. No overlap with the tools Card build.
- Queue hover (branch queue-hover-title, ../pr-watch-work/hover) still waits for the tools Card build to ship.
- #107/#109: maintainer said yes; API-4664 Implementing redoes #107 from ebf11b6 (PR Watch rebased it) and pushes
  #109 6ea6d58 on 3b4d1af; it sends me the new heads, then tell "API-4814 · Fixing #107" to drop its staged h3.

# Now (2026-10-19 ~12:55, pr-watch-dev, before /clear)

- IN FLIGHT: queue hover committed on branch queue-hover-title (ALL BOARD CHECKS PASSED); merge after the tools Card build ships:
  ../pr-watch-work/hover (branch queue-hover-title): state.ts hovers, input.ts hoverAt, queuehit.tsx, QueueList.tsx,
  Board/Lane/laid/register, tests/queuehover.test.ts (3 tests, green alone). Full ./check.sh --no-update was running.
  Then: commit there, wait for the tools runner's "Every dev board card is one Card" build to ship (it touches cards),
  rebase, merge to main, push, move nothing in work.md (not a queued item). Remove the worktree after.
- WAITS FOR THE MAINTAINER'S YES: the temporary way through for #107/#109 (memory workaround-not-wait): the API-4664
  Implementing session does both in its own worktree and pushes with lease: #109 rebase onto 07fa0e4 (keep
  HotWindowDays + PartitionVerifyFailedException checks), #107 on 76cfc80 with h3 (50 ms lock_timeout back) and the
  RetentionJobTest:250 compile fix; then tell Fixing #107 to drop its staged h3.
- #162 failing-check pass: held by startpick.py:57 behind its own open review window; test already green; drops by
  itself ~12:57. Bug queued (inbox/bugs/02-bug-held-short-pass…). Open: should a later full recheck go ahead of an
  earlier short pass (it does now)?
- #115 "May be waiting for your answer": false; the review was working (a 1m39s search) when the 3-min no-claim
  rule fired. Not queued yet.
- Bug runner builds bug 22 (from 12:28); 23 next. App Queue top: criteria fold, "You" group, story status 1-3.

# Now (2026-10-19 ~11:50, pr-watch-dev, before /clear)

- Shipped today (pushed): SETTINGS card fixed columns (d5e0ad36) + empty line before each runner (40398d91); Errors
  Clear done sends the shown ids, `errorwatch.py --clear-shown` (3a43c81f); README rewritten, Spring Night main page as
  its picture, decision + test + CHANGELOG Unreleased (64bb2a0a).
- Queued: app Queue 1 header icons A (sun/moon by mode, cog for Settings; the queue runner was building it 11:09);
  tools inbox 99-live-line-current (Live line says "goes live at the runner's next look" once the clone has the build);
  app bugs inbox/bugs 21 (fix session #107 still refused change-done under v1.182.0) and 22 (fix worktree follows the
  auto-rebase). Told the team-repo session (#107) not to push its amend until 22 lands.
- Parked Card item rebased (77c802fa) and back in dev/work.md Queue at 2 (fb566aa5).
- App icon stays (memory app-icon-stays). Mockups local only: dev/mockups/header-icons/icons-round1.png.
- App Queue (12:4x, confirmed): "You" only for what is yours; story session status in 3 parts (status line,
  status on every message, wake only for its own job). Replaces asking the impl session to "check the review sessions".
- 12:28: bug runner unstuck (blind since 10-17: its queue commit refused by tests/strings.sh, items held a home path
  and a team repo's name; scrubbed by hand). It builds bug 22 now. Tools inbox 01-queue-tree-left-dirty (pinned first).
- 12:10: bug 22 (fix worktree follows the rebase) pinned first in inbox/bugs (00-); bug 23 (a handed change reaches
  the PR's fix session, which may run the rebase it names) pinned right after it (01-bug-handed-…). #109's conflict h1
  waits for 23: Fixing #109 refused it (no h1 known, no git rebase); Implementing told to leave #107/#109 alone.
  App Queue 1: criteria fold hides out-of-scope rows (inbox/01-criteria-oos-fold.item, confirmed).
- API-4664 · Implementing: the fresh session (pid 18423) sent nothing for 17 min, then moved at 11:59 (reads plan.md,
  goes on with the build). Cause unknown; a plain `claude -p` probe hung too then, so it was Claude's side, not the
  130 KB skills.md. Queue a fix only if a fresh ticket session stalls alone again.

# Now (2026-10-17 ~12:20, pr-watch-dev)

- Cloud queue-top2 LANDED (7afbc3ee), v1.176.0 released, branch deleted, Queue 1-2 dropped (e3eb2750). Credit then $7: cloud
  queue-next2 (Queue 1 Solve, 2 PR number column), session_01HoYuLwmzoeXuVuPkaBvrod; LANDED, v1.177.0 released, branch deleted,
  Queue 1-2 dropped. Credit then $4: cloud queue-next1 (Queue 1,
  Settings Reference repos to Repos & rules), session_017mQCAXoyTSA6xPqFY6tBFz; land the same way.
- Cloud number-after-title (dev/inbox/17-number-after-title.item, not in WORK.md), session_01NixkUt3zHkaduk8mjGs8Kb,
  billed past the $2 credit (the maintainer: "let it use a bit of usage"). LANDED, v1.177.2, inbox file deleted, branch deleted.
- Credit: one-time, all used. Cloud code kept (origin only now, a076076d); every runner's cloud switch off.
- Personal copy releases: dev/release-mirror.sh (release.sh runs it through git config prwatch.afterRelease, which dev/setup.sh sets); the maintainer ran the catch-up 2026-10-17. Pre-existing on main: test_mytickets click-card, test_architecture NoCache + 3 ratchet.

# Then (2026-10-17 ~11:40, pr-watch-dev, before /clear)

- Week 99 % (resets Mon 19 08:00). Paused: queue, tools, tests. Bug runner running: the maintainer unpaused it; it
  built the last bug (test_pages review_now) and was releasing it at /clear. Check the release landed (progress.py).
- Cloud credit $12 of $250 (memory cloud-credits). Cloud build bugs-last4 found 1, 2, 4 already fixed on main
  (dropped from WORK.md, f59fd27d); its branch deleted. Session session_01LrEZKnbRySCWKjG7j9a2Ch: done, archive.
- Ghost item: the bug loop (alive since 2026-10-16 15:11) kept its last shipped commit de8740ec as base and at Resume
  rebuilt an item already on main (87090652). Fixed by killing tmux session pr-watch-bugs (default socket, not -L) and
  `./run-queue.sh start`. Code fix queued: tools item 2 (7153dc03).
- Tools queue (dev/work.md): 1 Card (half built, uncommitted in pr-watch-work/tools, paused 15:33 Oct 16), 2 stale base,
  3 SETTINGS one table (mockup dev/specs/settings-card-mockup.png, A), 4 app runners' cloud switch, off by default
  (brought back; the maintainer thought it forced cloud), 5 Linux check, 6-7 Builds may use, 8 paused clock (Pinned:
  last, "not priority").
- queue-insert.py puts a bug-tagged item in a Bugs list; the tools runner reads only its Queue: move tools bugs by hand.
- v1.175.2 released (the test_pages fix). Cloud build queue-top2 (WORK.md Queue 1 Jira-key link, 2 Re-run on a
  failing check), session_01RPSoYevkHLjc3ydyFCGXwY, last of the $12: land it with scratchpad land.sh when
  cloud/queue-top2 moves past 8423dfbc on the personal copy, then release and delete the branch.
- FIRST after restart: `! ~/Workspace/rtk-remove-final.sh` (the old session, pid 49868, was the last one on the
  rtk proxy; the maintainer quit it). Then delete the script and memory rtk-removed's "last step" line.
- Tools queue now 9: 3 is new, the Errors card follows a queued bug to "fixed in vX" / "dropped" (91e765fd).
- Cloud sessions also push an automatic claude/<name> branch on st4s1k/pr-watch: delete it after landing (one
  deleted 2026-10-17, its 9 fixes were on main).
- Monday 08:00: resume the runners.

# Now (2026-10-17 evening, pr-watch-dev; the maintainer: "prioritize and use all my credits and weekly usage")

- Cloud wave landed: 31 of 36 bugs. Released v1.175.0 (5 behaviour bugs) and v1.175.1 (26 failing-test bugs).
  All cloud branches deleted. 6 cloud sessions spent (5 builds + 1 rebase): credit likely near $0; ask the maintainer.
- Bugs left (4): myprs.test_api, dashboard ratchet, test_pages review_now, storystart. New failures on main the tests
  job should queue: test_watcher.Watcher (2, network), test_server 3 (sandbox gets Library/Caches/com.apple.python),
  test_pages 5, test_architecture.NoCacheInTheApp.
- Landing tools: scratchpad/land.sh, clfix.py (moves CHANGELOG entries a rebase left under a release up to Unreleased).
- Release with RELEASE_TESTS=true (the full suite under load gave 1092 failures).

# Now (2026-10-17 ~01:30, pr-watch-dev, before /clear)

- Week at 98 % (resets Mon 19 08:00); all runners paused. Cloud credit $77 left (~5 builds, memory cloud-credits).
- Landed + released v1.174.13: cloud/reply-posts-itself-2 (fd7a3e36); both cloud branches deleted.
  cloud/ticket-session-ends still has no commit. WORK.md: inbox applied by hand (78e6701c, 007d0847): queue 50,
  bugs 38 (31 test failures), tools 5. Inbox files moved to done/.
- Board fix shipped 4a2a5abf: QUEUE/BUGS read origin/main's WORK.md (was the paused build folder, showed 63).
- Queued bugs (inbox/bugs 02, 03, now in WORK.md): fix session gets new ctl words; private review gets tickets_dir.
  Told API-4664's session I won't close h1 for the #107 fix session (guard refusal = laundering).
- QUEUED (2026-10-17): the New ticket feature, Queue item 21 (XL, 4 parts). Mockup dev/mockups/new-ticket/new-ticket.png.
  dev/mockups/new-ticket/item.md. On yes: add `Confirmed: "<their words>"` line, then
  `dev/runner/queue-add.py new-ticket dev/mockups/new-ticket/item.md`, delete item.md, commit WORK.md.
  Part 0: one reusable chat part, a spec per use (template pattern, not a setting). Settled so far: ticket's session only signals (`ticket-needed`), buttons Open a ticket / Chat about it / Not needed;
  separate New ticket session drafts with write-ticket (sanitized into skills/); fields autofilled (jira-create --like),
  no field controls; preview lives in the chat; session changes it with app tools (`ticket-draft set`); Jira writes
  only on press. General rule for DECISIONS: a chat's session gets the app's tools for its part.
- strings check fails on this file's older sections (names, paths): not committed; leave it untracked-dirty.

# Now (2026-10-16 ~20:00, pr-watch-dev, before /clear; the maintainer at the gym: "keep the juices flowing")

- Mandate while away: keep PR Watch's auto flow unblocked, coordinate via API-4664 · Implementing, build in cloud.
- Released v1.174.10: coordinator push word (`pr-watch-ctl.sh change` / `change-done`, e7723601; the cloud's
  name clash in dashboard/mine.py fixed before landing). Before it v1.174.9: tmux "command too long" fix (1df94317, bin/core/launchsettings.py), settle-by-rules (23),
  optional fixes (inbox 04), wait-narrow (03). WORK.md inbox applied by hand (09da92e0): queue 66 -> 53.
  remove-cloud-optional-fixes.txt / -wait-narrow.txt written, not yet applied.
- In the cloud: cloud/ticket-session-ends (bug 1, session_01UXiaqbvpVicxpBtKunmng5; its first push was main's head,
  no commit yet), no-grep-tool LANDED 897d795a, v1.174.11 released; stack-follows-fix LANDED ad6f6631 (CHANGELOG moved by hand: land.sh's rebase can leave "## Unreleased"
  under the new release heading), v1.174.12 released; cloud/reply-posts-itself (item 22, old base, clashed) sent to the cloud to rebase as
  cloud/reply-posts-itself-2 (session_01PoHJvfX9V9Dbv8yzJQHJJE); delete cloud/reply-posts-itself after landing (bugs 09: Claude Code 2.1.301 has no Grep/Glob tool,
  sessions must allow read-only grep/rg/find; session_011okfvjeiFyEFZdeTfyWRMa). Queued bugs 10 report-path, 11 stack-follows-fix (cloud too). Told API-4664 to rebase #108-#111 itself (conflict). Land with scratchpad
  b4c7a30b…/scratchpad/land.sh <name> <branches>; --push <name>; delete branch; remove-cloud-<slug>.txt; release.
- API-4664: Sam answered (no timer). The #107 fix session has the change staged; it marks c48800 fixed so PR Watch
  gives the push word; then unwait team-repo 107 and answer Lena. Waiting for the maintainer (Jira): edit story comment
  62140 with tickets/.pr-watch/tickets/API-4664/jira-comment-API-4664.md, create the follow-up ticket (draft
  TICKET-detach-open-transaction-check.md), the API-4660 comment (jira-comment-API-4660.md). I told the session: no hand rebase of #108-#111 (Auto-rebase).
- rtk: settings and CLAUDE.md cleaned; the proxy still runs. the maintainer: close all sessions, run
  ~/Workspace/rtk-remove-final.sh, reopen.
- Pre-existing test failures seen (not mine): test_server.Changes repo_down, test_sessions Background review_now /
  ReviewLevels pass_level, test_devstart three_running, test_conflicts, test_architecture 7. The --changed full run
  gave 1050 failures, mostly test_pages (environment?): worth a look by the tests job.

# Now (2026-10-16 ~19:00, pr-watch-dev)

- v1.174.8 released (latestReviews fix; first try refused: my notes named a teammate, fixed 4326fbd1). Item 23
  settle-by-rules landed b3d434b2, unreleased. Queued inbox 04-optional-fixes (approve + optional comments).
- Building by hand: "tmux: command too long" on Auto-fix (API-4664). The allowed list was 15 KB (9 repos, rtk twins).
  Fix: bin/core/launchsettings.py puts --allowedTools/--disallowedTools in a --settings file (state_dir/launch-settings,
  named by content, 30 days). Four launchers changed; tests read it via tests/permrules.launched(). Commit, release.
- Pre-existing failures (not mine): test_devstart three_running limit, test_conflicts git rules in the list.
- rtk removed (the maintainer's wish): settings/CLAUDE.md done by an agent; the proxy still runs until the
  maintainer closes all sessions and runs ~/Workspace/rtk-remove-final.sh.

# Now (2026-10-16 18:30, pr-watch-dev, before /clear)

- 50d6bd05 fixed: GHES leaves latestReviews empty (team-repo #113: Nicu's approval only in `reviews` /
  latestOpinionatedReviews), so Merge held and item 21's ask-again re-requested Nicu's review. v1.174.8 being cut
  (task b8n8w1nrr; then the app installs it). Check it released; if not, the output says why.
- The maintainer expects 2 auto-merges today (#113 + one more). Auto-merge IS on (my "off" was wrong: run ctl with
  PR_WATCH_CONFIG="$HOME/Library/Application Support/PR Watch/config.json", else it reads the dev defaults). The card said "waits for an approval": the latestReviews bug, fixed in v1.174.8.
- Queued: inbox 03 wait-narrow (confirmed), bugs 07 draft on card, 20 Jira comments part, chat in inbox 35.
- Cloud: one of 22 reply-posts-itself / 23 settle-by-rules pushed (git ls-remote personal 'refs/heads/cloud/*');
  land it, release, watch the other. Sessions session_01R1ACed7MT2WTFhXKUgmvLt, session_01RyFCyNg55dCsakLF2ko9KN.
- The maintainer wants the queue count to move (it showed 53 for hours): remove-cloud files only apply when the
  runner runs. Proposed, no AI: land.sh --push runs dev/runner/inbox-apply.py and pushes WORK.md. Not built yet.
- Release after EACH landing (maintainer wants features sooner); release.sh allowed, from ../pr-watch-work/release.
- `pr-watch-ctl.sh status` from this checkout says "Watcher: stopped" falsely (checks run); not queued.

# Now (2026-10-16 18:00, pr-watch-dev)

- Released v1.174.7 (all since v1.174.6). release.sh is allowed now: cut a release after EACH landing (the
  maintainer wants features sooner), from ../pr-watch-work/release, `RELEASE_TESTS=true bin/release.sh vX.Y.Z`.
- Item 25 (tests only) on main, unreleased: it goes with the next landing. land.sh --push now stops when a moved
  main put an entry under a release heading (it happened once: 9adfc2df fixed it).
- In the cloud: 22 reply-posts-itself (session_01R1ACed7MT2WTFhXKUgmvLt), 23 settle-by-rules
  (session_01RyFCyNg55dCsakLF2ko9KN). The watch exits at the first branch; land, release, watch the other.
- Asked the maintainer: wait holds the named PR and its stack, --story for all (API-4664's #113 held by #107's wait).
- Queued: bug 07 draft on card, feature 20 Jira comments part; chat added into inbox 35 (My PRs by ticket).

# Now (2026-10-16 16:45, pr-watch-dev)

- Landed on main: unask (ce238f55), fix session per PR (f40aaf73), and b6e5c761 (pr-fix lost its unask row: a fix
  session asks nothing, its fixed list refused the word). All cloud branches deleted; remove-cloud files written.
- Landed 17:05: queue 13 jira-on-story, 17 ctl-switches, and 7552f38c: pr-fix names unask again and fix sessions
  may run it (b6e5c761 had broken unask's own test). Branches deleted.
- Landed 17:25: queue 21 ready-asks-reviewer. In the cloud: 25 sandbox-once
  (session_014XDHJ3DZnLWfDNgYZdgJjd). Land with land.sh, parse check, delete branches.
- Old failures on main, not from cloud work: test_ticketctl Skill plan/base, test_api pyright, test_work skill example.
- Local runners paused by the usage gate since 15:11.

# Now (2026-10-16 ~18:00, pr-watch-dev, before /clear)

- v1.174.6 released (the maintainer, RELEASE_TESTS=true, as the runner cuts). Tests job paused: untested.
- Cloud scripts (this scratchpad, copy them if it is gone): /private/tmp/claude-<uid>/-Users-me-Workspace-pr-watch/
  85577b84-bda2-4f15-90bd-ea4cb2a7766b/scratchpad/ cloud-item.sh <item> <slug> (frame cloud-frame.md), cloud-rebase.sh
  (frame cloud-frame-rebase.md), land.sh <name> <branches> then land.sh --push <name>. After a landing: delete the branch
  `git push personal --delete cloud/<slug>` (allowed now; run from the repo, no -C), write dev/inbox/remove-cloud-<slug>.txt
  (the item's title) for WORK.md.
- In the cloud now: cloud/unask (queue 04, watch bm9oh7scg) and cloud/fix-session-per-pr-2 (a rebase of
  cloud/fix-session-per-pr onto main: six files clashed with wave 2). Land both, then delete cloud/fix-session-per-pr,
  -2 and unask. Both launched 16:15 and 16:19; watch bxqbepl9p (pr-watch-dev after /clear). Check `git ls-remote personal 'refs/heads/cloud/*'`.
- Queued today: bugs/01 answer send timed out and delivered 3 times (prompt hook stalled API-4664's session; my own
  SendMessage timed out too once); bugs/06 guard rights reach a running session (jira_keys through the `more` file);
  inbox 01 fix session per PR (pinned, in cloud), 04 unask (in cloud), 32 My PRs grouped by ticket;
  tools inbox 01 SETTINGS card one table (mockup A, dev/specs/settings-card-mockup.png).
- API-4819 comment posted on API-4664 (62126) at the maintainer's word; plain @NicuDadu, no real mention.
- Cloud credit $126 of $250 on 2026-10-16 17:00 (about $4.50 a build; stop before $10: then it eats weekly usage), expires Nov 5: keep sending top queue items to the
  cloud (skip items needing pictures; 1, 2, 3, 5-12, 14 landed).
- Release full suite: 1072 failures, 989 are test_releasefiles (dev/, plugins/ not in JOB_PATHS/APP_PATHS), ~70 real
  (test_pages 36, components 16, architecture 8, server 7 …). Not queued yet: the tests job queues them when resumed.

# Now (2026-10-16 ~17:00, pr-watch-dev)

- Runner cloud start fixed (a76a64f9: claude --cloud in its own tmux window; it refused without a terminal, six tools
  items built on the Mac instead). Untested live until a runner resumes with cloud on.
- Cloud wave 2 landed on main b3ab68ea: queue items 6-12, 14 (two clashes resolved by hand: test_pages settings
  list, pr-implement steps). WORK.md entries drop through dev/inbox/remove-cloud-<slug>.txt.
- In the cloud now: "each PR gets a fix session of its own" (cloud/fix-session-per-pr, background watch). Scripts:
  scratchpad 85577b84…/cloud-item.sh (cloud-frame.md) and land.sh.
- Release v1.174.6: a full release runs the whole suite (1072 fail: 989 are test_releasefiles not knowing dev/ and
  plugins/; ~70 real). The runner cuts with RELEASE_TESTS set (test-later); the maintainer runs it that way.
- Queued: bugs/01 answer send timed out and delivered three times (prompt hook stalled the session); 01 pinned
  "fix session per PR"; 32 "My PRs grouped by ticket".
- Cloud credit $153 of $250 left on 2026-10-16, expires Nov 5.

# Now (2026-10-16 12:30, pr-watch-dev, before /clear)

Done this morning:
- Cloud build of "runners build in the cloud": 4108b978 + fix 7ad75a2c (the cloud starts from the github.com copy,
  `personal`, not GHES origin; clone at ~/Workspace/pr-watch-work/cloud, trusted), on main 5c78b9a9, board 1.50.0.
  Tools runner only, setting off by default (SETTINGS card). App runners' part queued: dev/inbox/tools/99-…item.
- API-4664: API-4820 closed (covered by API-4659), comment 62100 on the story. 4814-4818 moved to Pending by hand.
  Lock timeout question goes to Sam on Slack (he posts it: tickets/.pr-watch/tickets/API-4664/SLACK-ARCHITECT.md);
  #107-#111 hold their merge (pr-watch-ctl wait) until Sam answers.
- New session rule (Your instructions, third Text): a-subtask-with-gitops-work (API-4819 way of working).
- Maintainer: ticket work belongs to its "<KEY> · Implementing" session; it messages dev only about PR Watch flow
  problems (memory ticket-work-to-its-session). Its questions go to him via `ask` on the story key (bug 04 below).
- writing-std: learned rule "a draft from the maintainer's account says I, never we".

In flight:
- Bugs 02-05 landed on main by hand (87bb0c8f, 406dcca1, bb129ac5, d9048f17; 04 merged with 05 in ticketstart.py:
  one Jira read gives both the guard's keys and the story's subtasks). Not released: auto mode refuses
  bin/release.sh (the maintainer runs v1.174.6 or allows it). Their cloud branches stay on github.com: auto mode
  refused the delete. Their inbox items moved to dev/inbox/bugs/done/cloud-landed-*.
- After the release: tell API-4664 · Implementing it may post its own Jira (bug 05), and that `step API-4819 pr`
  passes once bug 06 ships. It holds feature/API-4819 (pushed after a Stop) untouched until the user answers.
- Landed too: bug 06 step pr lets a subtask never yours through (a09779f2 + 155cd48f, the tickets API contract test)
  and the conflict pass's git merge-tree (33a83024). Queued dev/inbox/bugs/07: test_conflicts still says a conflict
  pass has no git tools (fails on main before these).
- Landed: bug 08 "a ticket's session ends once its PR merged" (1b3e54fc); its WORK.md bug drops through
  dev/inbox/bugs/remove-cloud-session-after-merge.txt. Pyright also flags work.py and mysession.py now (the queued
  tickets pyright bug covers it).
- Landed: queue 1 "My tickets lists every subtask … whoever has it" (32dda9b0, reconciled with bug 08 in the cloud);
  its WORK.md entry drops through dev/inbox/remove-cloud-subtasks-whoever.txt.
- Landed: inbox items 12-14 (a800b59c memory folder, d3ebf496 report reaches the ticket session, 14391706 review
  reads the ticket's rules, d30f8af5 the errors plugin test). Landing script: scratchpad land.sh <name> <branches>,
  then land.sh --push <name>.
- Landed: bug 15 a clean private review asks the session for nothing (10511234). Queued dev/inbox/bugs/16: two
  tests failing on main not yet queued (test_sessions one-pass, test_thread diff command).
- Landed: queue 3 Build by itself has no Build it (910144b1), queue 5 My tickets reads Jira at every check (on main
  after it); their WORK.md entries drop through dev/inbox/remove-cloud-*.txt. Queued bugs 16 (3 tests failing on
  main: test_sessions one-pass, test_thread diff, test_docs tickets.testing_statuses) and 17 (test_mytickets rows
  test flaky under load).
- Landed: queue 2 next subtask starts once the PR before it is open (9cf32a0c or after); drops from WORK.md through
  dev/inbox/remove-cloud-next-subtask.txt. No cloud build in flight now. Landing script for the next ones: scratchpad
  land.sh (in that session's scratchpad, gone now: the credit is spent),
  cloud starts with cloud-item.sh there.
- Known failing on main (queued, not a landing's fault): tickets pyright (autoready.py, work.py), test_architecture
  ratchet and dashboard load, test_sessionprotocol, test_ticketsession, test_devstart, myprs test_api, plus bug 16's.
- Tools runner: cloud on (state/sessions.json tools.cloud), resumed 12:32; gate skipped when cloud is on (89010a94).
  Its first item builds here (old code loaded at 00:11); from the next one it builds in the cloud.
- Maintainer, 2026-10-16: "offload as many important pr-watch-dev (main queue and tools) things to cloud as possible
  to save usage for PR watch app reviews and implementation".

Waiting for the maintainer:
- All four runners paused by him (queue 22:35, tools 00:11 then resumed 12:32, bugs 23:58, tests 21:41). Keep the
  queue and bug runners paused until the cloud items land (else they build them again).
- Release v1.174.6 (15 items on main since v1.174.5): auto mode refuses bin/release.sh; he runs
  `cd ../pr-watch-work/release && bin/release.sh v1.174.6` or allows it. Then tell API-4664 · Implementing: it may
  post its own Jira, `step API-4819 pr` passes, a clean review asks no ack.
- Delete the landed cloud/* branches on github.com: auto mode refuses the remote delete.
- /rc unavailable: ANTHROPIC_BASE_URL (rtk proxy) in ~/.claude/settings.json hides Remote Control; answered, no change.

# Now (2026-10-16 01:20, pr-watch-dev, before /clear)

Done tonight:
- Cloud trial: tools Sessions card built in the cloud (49 min, $6 of the $250 credit, plan week unmoved), brought to
  main by hand (two clashes), all five board checks passed, on main a847bd83, pushed; branch deleted. Linux: type
  check can't run, 24 reader + 4 runner tests fail on main too, full check 8.5 min.
- Queued in inbox/tools (applies when he resumes the tools runner, paused 00:12): cloud builds (Pinned first, the
  credit expires Nov 5), board check passes on Linux (Pinned after it), removal of the built Sessions card item.
- Queued for the app: bugs 3 (guard learns a bare `LOG=...;`), queue 12 (sessions may write their memory folder),
  13 (a review's `report` reaches the ticket session and pr-watch-dev by PR Watch's messenger, no AI relay),
  14 (a review of a ticket's PR reads the ticket's instructions.md first).

In flight:
- API-4664 session (PR Watch's, "API-4664 · Implementing") leads the ticket tonight (his word). API-4815 is PR #108 on
  feature/API-4814 (#107); next 4816, 4817, 4818, 4820; skip 4819 (NicuDadu, gitops). Problems flow review > it >
  here (memory sessions-report-to-dev); reviews file `pr-watch-ctl.sh report`, it forwards record id + one line.
  A review's problem: settle at once with both sessions; the rest goes in the list below. Tell it when 3/12/13/14 ship.
- API-4664 Jira: comment jira-comment-API-4814.md still waits for him to post, on the story.

Waiting for the maintainer:
- Assign API-4815..4818 and 4820 to him? (PR Watch's step pr checks the ticket is his).
- Feature runner: paused by him 22:36; tools runner paused 00:12. Week at 90 % (3 %/day left): ask before resuming.

Auto-flow problems, to go through with him (his ask, 2026-10-16):
1. Guard refuses a bare `LOG=...;` path. Queued (bugs 3).
2. Guard refuses the session's own memory folder. Queued (queue 12), allowed on his word.
3. The #107 review flagged a title that follows his rule; one round lost. Queued 14 (review reads his rules first).
4. pr-implement opens drafts; his rule is ready for review; the session follows his (his skill wins, as designed).
   To discuss: PR Watch's default to ready? Draft exists so PR Watch marks it ready once into main with checks passed.
5. Stacked subtasks in one session: each overwrites plan.md (copies kept as plan-API-48xx.md). Already queued: app 02
   "next subtask starts once the PR before is open, stacked"; check it gives each subtask its own plan.
6. #107 review's git/gh refusals at 23:19: its first pass ran v1.174.4; fixed in v1.174.5 (00:02); it confirmed. Closed.
7. rtk's short `gh run view` shows "[FAIL]" for a skipped job: rtk's, not PR Watch's; reviews now use `gh pr checks`.
   To discuss: report to rtk, or drop?

Due after the split shipped (647a17d):
- Haiku trial (memory haiku-trial): starts once tools inbox 99-low-effort-build-paragraphs (pinned first; Haiku at any
  effort, Sonnet at medium/low get Anthropic's two paragraphs) ships; then set the bug runner's build line to Haiku high
  in dev/state/sessions.json (new per-stage shape) and note the start date.
- One-week check (memory plan-build-split-check): 2026-10-22, cost/time/parks vs the week before, in %.
- PR Watch's own config: planning Opus high, building Sonnet high, once "ticket plan/build" ships (memory optimizations-first).

Queued today: app 01 subtasks listed, only yours built (replaces "subtasks made yours", removal in inbox); 02 next
subtask starts once the PR before is open, stacked; Opus sessions that run alone keep going (place 12); story
comments (12); bugs 05 merged ticket's session ends. Done today: model-effort tree from Anthropic's pages; commit-msg
hook (no Co-Authored-By); board "next to ship" fix 27d0aa60; all pushed.

1. Work from a Claude session opened in this folder (`cd the pr-watch clone && claude`), never from a session in a
   service repo.
2. `git fetch && git log --oneline -5 origin/main` and `git worktree list`: a build in progress lives in the worktree
   `../pr-watch-work/dev` on a branch named after the item; `../pr-watch-work/test` is only for test runs.
3. Read `DECISIONS.md`, then **In progress** below, then take the first item of **Queue**.
4. The running app is `/Applications/PR Watch.app`, installed from the DMG and updated by its **Update** from
   releases. This checkout is for development only: never run `install.sh` here and never start its dashboard (its
   `config.json` is unused); the tests run in sandboxes. To deliver: push to `main`, cut a release
   (`bin/release.sh vX.Y.Z`), and the app offers it.
5. **Tools**, outside the repo (they name this Mac's paths): `dev/`, each one in its README:
   the build workflow for one queue item (build, one Sonnet reviewer, fix), `ship.py` (an item's docs at push time),
   `shoot.py` (screenshots), `usage.py` (Claude usage in % of the 5-hour window and of the week), and `specs/` (the
   written-up specs of queued items).
6. **Usage:** a hook runs `usage.py --gate 15` before every build here: a build waits while the week's use is more
   than 15 points ahead of the calendar. Each shipped build says what it cost. Start a new session every 2 or 3 queue
   items (a long session rereads a big context at every reply); before ending one, **In progress** says exactly
   where things are.

## Evening of 2026-10-15, 21:00 (pr-watch-dev): where things are

In flight:
- Move-out part 4 (reviews part 2: the queue and the starts) was shipping at 20:15 (a18b80f9). From part 5 on, a
  move-out runs its tests once, after the move, and reruns each failure alone on its base (713b268d, DECISIONS.md).
- Inbox, waiting for the runners: bugs/03-skills-read (skills load at a session's start; your own skills win over
  pr-implement; an app switch that is on wins over a skill's "ask first"), bugs/05-privatereview-race,
  tools/01-tests-job-gone (no pr-watch-tests session since 03:08: v1.172.9 on untested), 47-refs-move (Settings:
  Reference repos into Repos & rules), 54-no-draft (PRs open ready; Ready switch goes), 58-jira-moves (Settings ›
  Tickets › Jira moves, mockup dev/mockups/jira-moves, the app's own dropdown).
- dev/specs/ticket-states.md: the maintainer's answers in (a6e7b424, 12fba13e). Team Jira rules live in their
  ticket-workflow, not PR Watch; item 55 keeps the words, its moves become the Jira moves rows. ticket-workflow got
  the [INFRA] rule in step 5 (that folder has no git).
- API-4664's session (uds 58827): told to take A (drop the lock timeout: not in API-4814, scope rule), fold it into
  its one commit, then say "ready for restart". Its limits predate the guard fix (v1.172.11), so it cannot push yet.
- Hourly usage cron of this session: pause every runner at 87 % of the week (85 % at 20:44); ends Mon 19 08:00.

Later the same evening (21:15):
- Queue order changed (cffacfa5, DECISIONS.md, WORK.md, groom.py): behaviour, feature and polish first by size, then
  bugs and docs, then the move-outs at the bottom (the maintainer: "they eat too much usage"). The tools' work.md keeps
  bugs first.
- Queued: 26-model-list-app (Settings' model lists as /model shows them), tools/02-board-model-list (the board's),
  tools/03-moveout-test-note (buildloop.ts's TEST FIRST note still says "before and after"; held back from a hand
  commit because the tools build in progress edits the line beside it). tools/01-tests-job-gone now also asks for a
  Start button on the board's tests card.
- The tests job was gone since 03:08 (no stop logged): started again 21:11 with run-queue.sh start.
- API-4664 said "ready for restart" (commit 10d0cb6 on feature/API-4814, A folded in, mvn verify green). Told it to
  write in plan.md: open the PR ready, not draft.

Waiting for the maintainer:
- API-4664: press Stop, then Resume, on My tickets (the new session gets the subtask keys and may push). Its A/B
  question is still on My tickets; A is built, B from them overrides it.

## Night of 2026-10-15, 03:15 (pr-watch-dev): the maintainer sleeps, Claude is in charge

An hourly job of this session (CronCreate, at :23) runs the overnight watch: it reads this section first.

1. Worktree ../pr-watch-work/hand-board, branch hand/bug-lane-paused, three commits, each tested first: 6aa4bbeb the bug
   lane's title says paused while paused (board 1.45.1); 310941ae the build lane's "Last release" is PR Watch's own,
   not "Tools" (1.45.2); b6b5685c runner/ts/session.ts counts "Failed to authenticate" (an expired login) as the login
   down, so a cut-off session goes on when green. Merge once no tools item is in build, check or merge
   (dev/state/tools-flight.json): rebase on origin/main (a plugin.json version clash: main's version, patch bump),
   `devboard/check.sh --no-update`, push HEAD:main, a dev/work.md Done line per commit, `git merge --ff-only` in the
   clone, remove the worktree and branch.
2. Shipped by hand 03:05: the move-out's part 1 (c91d5a0 → eb5aa7c, v1.172.8), its session picked up after the login
   dropped (the maintainer: "Pick it up"). The build lane resumed 03:09.
3. The bug runner stays paused (the maintainer, 03:12: "Keep it paused").
4. Queued in dev/inbox/tools/ at 03:14 (the maintainer: "Yes, build it"): the Sessions card opens, lists, ends and names
   every session (M); and the Build row's own times, never an older build's (S: a hand ship has no READY line of its
   own, so flight.ts took last night's 03:19 – 06:55).
5. Usage (the maintainer, 03:20: "I want at least 20% left for my work"): the week was 74 % at 03:20. Stopgap gate.json
   {"points":37,"resume":false,"on":true}: builds wait past about 77 % now, 80 % at 08:00 (the line rises with the
   calendar, so it must go before Friday). Before tonight: {"points":30,"resume":false,"on":false,"budget":80}.
   Queued: the gate's "keep" floor (inbox/tools/01-…), then gate.json gets {"keep": 20} on what was there before.
   The hourly watch pauses every runner (`dev/run-queue.sh pause`) if the week passes 78 %.
6. The tests job is off for tonight (`run-queue.sh stop-tests`, 03:18; start turns it on); its Pause button is queued
   (inbox/tools/02-…).
7. The hand branch's last full check said "FAILED: types readers" (its details cut off); a rerun of those two parts
   was going at 03:22 (../pr-watch-work/hand-board/dev/devboard: `./check.sh --no-update types readers`). Fix, then
   merge as in 1.
8. 03:58 (watch): step 7 fixed. The type error was the new test reading .t of a Seg; the fix is folded into its
   commit (now 6aa4bbeb, b7da38f2, 65af3c0d). Types and tests pass; the three readers failures pass alone (load).
   The merge still waits: the tools item builds since 02:48. GitHub unreachable since 03:22: the runner
   waits by itself. Week 75 %.
9. 05:34 (watch): the tools item's check failed on readers at 04:53, then the runner paused for GitHub (still
   unreachable). The hand branch's readers failures were load flakes; this may be the same. Week 75 %. Notes unpushed.
10. 11:02: GitHub back 10:50. My notes push moved main under the build lane's waiting push: it stopped 10:57;
   started again 10:59 (tests job kept off), building Move-out part 2. Its fix is tools item 1 (a waiting push
   replays). Killed an 8-day-old orphan tests-job loop (pid 9132). Release copy to st4s1k: ends about 11:15, then
   its script folder and log go (one-off).
11. 11:36: tools shipped the version-clash item (11:07) and the waiting-push replay (11:28). Four approved items
   were refused at 11:07 (first line "- **"); fixed and back in inbox/tools, with an item so it fixes itself.
   Release copy: 94 lost to the outage, copying again. Hand branch still waits for a gap. Week 76 %.
12. 12:35 (usage watch): the week reached 78.2 %, past the maintainer's 78 % line: every runner paused (`run-queue.sh pause`); Resume when they choose.
13. 14:35, state for the next session: every runner paused since 12:35 (week 78.5 %); the tools item "The usage gate
   keeps a share of the week" sits in build, paused. A background agent of this session waits for a tools gap to merge
   the hand branch (worktree hand-board, now 16fe6ad9 on top); while paused no gap comes: if this session ends, do
   step 1 by hand after Resume. Hourly cron (this session only): usage check, pause past 78 %. Waits for the
   maintainer: Resume (their 20 % line). Queued today: inbox/31 a story of yours makes its subtasks yours (API-4664's
   session plans API-4814 only, no build); inbox/tools/99-inbox-takes-a-dash. Amphetamine: Power Protect installed,
   closed-lid works (SleepDisabled 1 in a session). Release copy to st4s1k done to v1.172.8, its script deleted.

Done tonight: board 1.44.0 and 1.45.0 (/devboard names pr-watch-dev again; /devboard full gone; Sessions from Claude
Code's session records, since disableAgentView turns `claude agents` off; the clone from where the session started).
The tools item cut off by the login is back in its queue (16da3cf6). Personal repo: releases still copying
(copy-releases.sh); its description is the maintainer's to set; the history rewrite idea is in memory.

## Afternoon of 2026-10-14 (pr-watch-dev-2; the maintainer: "use agents with clear context and check results")

Live since noon: board 1.39.0 C (the Bar view's waiting row), 1.39.1 (a blank row under the bar), 1.39.2 (no zig-zag along
the pause line), 1.39.3 (the wait line amber), 1.39.4 (the gate box quick: charts keep their picture while pressed);
usage.py: each wait worked out from the week's course (b0e21c44). Agents running, each in a worktree, merged only after
this session checks them: (1) the catch-up not shown when it falls after the run-out; (2) the builds' own budget
(mockup dev/mockups/usage-builds-budget, variant A, 40 %; the maintainer: "A"): a gate mode counting the runners' own
sessions, an even budget line, the card's rows and chart as in A, a dropdown on the gate row picking the mode. After its
merge: switch state/gate.json to {"budget": 40, …} unless the maintainer does. Measured this week: runner builds 16 % a
day, development by hand 7.4, PR Watch 3.7, own work 2.1, other 0.8. The Auto gate mockup (dev/mockups/usage-auto) was
set aside for the budget.

## Hand-over, 2026-10-15 ~01:45 (pr-watch-dev, before /clear)

Nothing in flight. The tools item "The dev board's and the runner's own tests leave no process and no temp folder behind" landed by hand (ca6fb7e6, board 1.43.1; runners restart after their items). "Waiting for the maintainer" in dev/work.md is empty.

Done tonight: board 1.42.0 (eff410ab: /devboard names the session, a second board asks to take over, /devboard full
says the kept pane height); the docs sweep landed by hand (969efaaf, board 1.43.0; runners restart after their items);
the pause-line item back in the tools inbox (dev/inbox/tools/02-…: its old build clashes with today's board code); the
tools item "a version-only clash settles itself" queued (dev/inbox/tools/01-…); rtk leaves `find` and `grep -h` alone
(exclude_commands in ~/Library/Application Support/rtk/config.toml; the old file in the session scratchpad).

The maintainer's own GitHub: github.com/st4s1k/pr-watch, private, full history; origin has two push addresses (the
company's and this one), so every push from this clone and its worktrees (all runners) goes to both. Actions are off
there (the release-dmg workflow would run on each tag). gh is logged in on both hosts (st4s1k with repo, workflow).
The releases are being copied by ~/.local/share/pr-watch-mirror/copy-releases.sh (started by the maintainer with
nohup, log ~/Library/Logs/pr-watch-releases.log; 532 releases, ~1.5 h; rerun it to pick up what failed). New releases
are not copied by themselves yet: offer a launchd job running that script every 10 min. Claude's auto mode blocks
Claude from pushing company code to the personal account itself (it did once): the maintainer runs those steps.
The public copy stays a filtered export (WORK.md, Later: "Public copy"), now with Buy Me a Coffee for donations.

Answered tonight: a plugin cannot place its pane over the conversation (fullscreen 110+ columns docks it as a sidebar;
the main screen, CLAUDE_CODE_NO_FLICKER=0, puts it above the prompt); the kept sizes in ~/.claude.json pluginPanes
(inlineRows 21, dockColumns 103) beat any size asked: offered to remove them, no answer yet. Ghostty: unfocused splits
no longer fade (unfocused-split-opacity = 1 in config.ghostty).

## Hand-over, 2026-10-15 ~01:10 (pr-watch-dev, before a Claude Code restart for its update)

Nothing in flight. Merged and pushed: 648e141f (board 1.41.0: the gate's fixed control column with wrapped words, the
box's number an edit field, the charts redraw 0.3 s after the last press, `/devboard full`), 0e563edb (the board names
its session pr-watch-devboard; this dev session keeps pr-watch-dev by hand). Limit found: Escape never reaches the box
(Claude Code takes it), so an edit ends with Enter, Tab, ▲▼ or the pointer leaving the box.

Then built (board 1.42.0): /devboard names the session, never the start; another live pr-watch-devboard makes the pane ask "Stop that session and run the board here?" [Yes] [No]; /devboard full says when Claude Code's kept pane height (~/.claude.json pluginPanes.inlineRows) keeps it short.

Also today: rtk set up (memory rtk-proxy-required): the proxy runs as a login service with compression "light" in
~/Library/Application Support/rtk-proxy/rtk-proxy.toml; the bug and tools runners resumed; the parked patch deleted.
The gate is in the builds' budget mode (the maintainer set it on the board). Board-only Ghostty split: `claude` in the
pr-watch folder, then `/devboard` (or `/devboard full` once merged); keep that session for the board only.

Decided 2026-10-15 ~00:30: the board stays a Claude Code mod for now (the maintainer: "let's try without standalone
yet, wanna see what best we can achieve with claude mods"); a standalone terminal app (reading and logic carry over,
the ~2,900 lines of drawing do not) is the fallback, after the week's reset at the earliest. The board runs in its own
Ghostty split, a session that only holds it; `/devboard full` (in the agent's build now) fills the split.

## Night of 2026-10-14 (pr-watch-dev-2, the maintainer asleep: "don't stop, don't ask, do what you think is best",
## "use agents with clear context and check results, cause I won't be able to clear anymore")

Live on main by ~05:00: dev board 1.35.2 (the bar's green resume tick), 1.36.0 (Bar back in the Week dropdown, no words
row). Delegated to a fresh agent in its own worktree (results checked by this session before any merge to main):
1. When builds wait now: a thin green dashed line from the dot to the resume line, a green ring, its time on top; Day
   view words "Builds wait now, till about Thu 07:50 (in about 18 h)."; the gate's "on pace again about" becomes
   "builds go on about …, in about 18 h". Board 1.37.0.
2. The Bar view's words row (dev/parked/bar-view.patch): find and fix the three faults, bring it back; the Bar view's
   week bar reads like the 5-hour window's ("the segment bars are weird thin, but with big space"). Board 1.38.0.
Result (~05:45): both built and merged into main (6829d5ed board 1.37.0, cbe9e883 board 1.38.0), checked by this
session (types, plugin, Python tests; board tests pass, four slow ones time out at 30 s under load ~250 and pass with
180 s). The agent's own choices, for the maintainer to look at: with no gap or the resume line off, a wait stays flat
until the pause line reaches the week, then rides it (before: a jump along the pause line); /progress says "builds go
on about …" too; the catch-up line starts at the green ring; the Usage card's week bar marks are whole coloured cells
standing over the bar, no gaps (picture: scratchpad barmock.png, not kept); the hours read in every terminal while the
pane is open; the green wait line is 1 px (2 px if hard to read). Open: dev/parked/bar-view.patch is superseded (delete
on the maintainer's word); "never name a thing `h` in a .tsx file" could go into the create-mod skill's lessons.
Idea, the maintainer's "maybe" (2026-10-14 noon): while builds wait, the Bar view's words row also says "builds go on
about 20:10" (today only the line under the gate says it). Build on a yes.
Then: merge after ./check.sh passes, push, Done entries in dev/work.md, this note updated. If this session was cleared before
that: the agent works in .claude/worktrees/agent-a5ae6c6b323cc2de8 on branch worktree-agent-a5ae6c6b323cc2de8; check its
commits (`git log main..<branch>`), run `cd <worktree>/dev/devboard && ./check.sh --no-update` there, then merge into
main and push. Not started tonight (needs
the maintainer): the zig-zag's waits climbing at PR Watch's own pace while builds wait.

## Hand-over, 2026-10-14 ~03:00 (pr-watch-dev-2, before /clear: the usage gate's chart and resume line)

Shipped tonight on main (dev board): 1.31.0 the week chart's marks (red run-out, white catch-up, times on their lines,
days from midnight); 1.32.0 the resume line (gate.json `gap`, 5 default; state/gate-held.json; its own ▲▼); 1.33.0 the
zig-zag (hooks/zigzag.ts: median of the 15-minute steps with use; usage.py --series every 15 min; the Day view draws it
in place of the last 3 h's pace). Also: 36 specs committed with neutral names (neutral.py swap, blurred pictures);
WORK.md item 49 (Usage tab) takes the resume line (gap = about 8 h of its budget line) and the chart marks; tools inbox
item `inbox/tools/01-name-check-camelcase.item` (a real word inside a CamelCase name).

In the main checkout, NOT committed (all 527 board tests and test_usagegate pass as of the toggle):
- The resume line's switch (the maintainer: "I'd rather make it a toggle instead of setting it to 0"): gate.json
  `"resume": false`; usage.py resume_points; gate.ts resumeOn/resumeSet/resumeOf; the resume box is the gate's box
  with its own switch (gatebox.tsx: `bare` removed); input.ts; Usage.tsx row off: "┇ resume [off] 35 % ▲▼ · builds go
  on at the pause line"; tests in usage.test.ts, zigzag.test.ts, weekmarks.test.ts, test_usagegate.py.
- Written by a step the maintainer stopped (not yet checked): Usage.tsx's zig-zag row "…, waiting about 8 h at each
  pause" (weekmarks.test.ts expects it) and plugin.json 1.34.0. Docs not yet: specs/board-ghostty.md (the switch, the
  wait length), README.

Later the same night (built, the maintainer's "yes build it like you've shown above"): the resume box shows the gap
(5 %, not 35 %), the pause box moves both; the zig-zag row "…: builds run about 6 h, then wait about 8 h" (zigzag.ts
turnOf). Committed with the switch once ./check.sh passed (see git log).

Next, all four confirmed by the maintainer ("yes build", "yes"), not built yet:
1. The resume switch picks the mode: resume on = the two lines alone, no cost counted (usage.py --gate ignores
   --cost/--running; dayroom.ts roomOf null: no room line, no bar); resume off = the fit check under the pause line.
   Python tests that test the fit check (three runners, fits under the line, figures it cannot read) get resume=False.
2. The Day view's room line (DayChart.tsx roomSays, only with resume off): "next build fits · about 1.2 % · 35 min ·
   under the pause line" / "next build waits till 03:40 · about 1.2 % · 35 min · over the pause line", "pause" in
   amber; the cost is Room.cost (% of the week), the minutes the next item's QueueItem.minutes; its words give by width.
3. The catch-up mark thin and dashed as the vertical lines (upright's style: 1 px, dash 3, alpha 0.6; a horizontal one
   needs an `across` beside pixels.ts's upright), in the calendar's grey (the maintainer: "or keep it gray"), its ring,
   its time on top and its ┋ mark grey too.
4. The Day view's details from the zig-zag: the hours row shows the pause time in amber and the go-on time in green at
   their places when within the day; the chart an amber ring where builds pause and a green ring where they go on; the
   line: "At this week's usual pace, 1.5 % an hour: builds pause about 04:30, wait about 8 h, go on about 12:50." (the
   times past the day's end too), or that the week runs out within the day, with its time.
5. Asked, not yet proposed: "I want to be able to switch between ghostty and regular view, if it is possible to display
   some of the new info we added to the usage on the linear view would be nice". Idea: "Week ▾" gets a third pick, Bar
   (in Ghostty), and the one-row bar view gains a words row: runs out Fri 13:00 · catches up Fri 19:00 · builds run
   about 6 h, wait about 8 h · resume 60 %. Show the 3-line wording first.
Done of these: 1 to 4 (dev board 1.35.0, 1320667e); the Usage tab item (WORK.md 49) takes them all (fbd99818).
Then the catch-up marks white, thin (the maintainer: "try making it white first"; 1.35.1). The maintainer also said the
thin horizontal is hard to read ("vertical lines being so thin works, horizontal ... my brain doesn't comprehend it"):
if white is not enough, draw the across line 2 px.

5. The Bar view: the maintainer said "yes", it was built, then taken out again because the live board showed it broken
   (the board reloads on every file change, so uncommitted code runs live: build such things in a worktree, or keep
   ./check.sh green before each save). The work is in dev/parked/bar-view.patch (git apply it). Three faults to fix:
   a) the ▲▼ boxes sat one row too high: ui/layers.tsx block() places them with layout.ts placeAll, which did not count
      the new words row; b) the row showed "about NaN h" on the live board, though weekmarks/zigzag give sane numbers
      on the live series (checked with node); c) in the plugin tests the words row was not in the card's tree at all
      (inFlow showed none after 'week'), so its test failed. Likely one cause: look at how Painted's Raster and a Line
      after it lay out in the card, and what `u` the card gets. Also the maintainer, on the bar in that view: "the
      segment bars are weird thin, but with big space" (the thin block bar with gaps at its ticks).

Waiting for the maintainer:
- PR Watch's own reviews keep spending while builds wait: draw each wait as a slow climb at the pace of the hours when
  no build ran (queue.log)? Asked, not answered.
- Answered (no change): the fit check stays on with no switch; after a wait a build needs its whole cost under the
  green line.

## Hand-over, 2026-10-10 ~02:10 (session closed by the maintainer)

- Usage: week 95 %, resets Mon 12 08:00. All three runners paused by the maintainer (bugs 01:43, tools 01:47, queue
  01:53); STOP file there since 01:05.
- Queued (main, place 6): "The card calls the ticket's criteria what the ticket calls them, and says when it has
  none." Spec specs/acs-kinds.md, picture specs/acs-kinds-accepted.png (mockups/acs-kinds). Rule: "AC" and numbers only
  when the ticket has them, else the ticket's own heading, bullets, rows in the ticket's words, "<KEY> has no acceptance
  criteria" when none. The review reads tests, never runs them (the maintainer's reason for the rule).
- Tools, by hand: the slim week line (b2a0511): the build Queue fades items past the week under "the week runs out
  here · resets …" (devboard/hooks/forecast.ts; plugin version not bumped). The rest of "The queues fade …" is pinned
  2nd in work.md (d8d0be5): "finish it when the limit resets", i.e. at the tools runner's Resume after Monday.
- The paused tools build (item 1, header folds; ../pr-watch-work/tools, uncommitted) also edits QueueList.tsx and
  its base is behind main: expect it to park at Resume; rebase it then.
- Inbox: runner/queuefile.py read Waiting items only as "- **"; two numbered ones ("1. **") held 15 files at 01:54.
  Fixed (45cba12, 81 runner tests pass); the 14 held files are back in inbox/ and apply at the next runner look (after
  Resume): check queue.log then.
- Tests job: suite cdc239b (v1.146.4) failed 02:02, 42 FAIL lines (writingstd, health api, pages, layers, …); they
  become bug items. Not looked at.
- "/devboard: Unknown command" in the maintainer's session: the board loads in a new session (checked in tmux). Likely
  that session's folder drifted to pr-watch/bin across a reload (register.tsx registers only in the exact folder).
  Offered: accept subfolders too (one line). Not answered.
- bin/tickets/api.py "ticketwork": not a bug, an import alias of work.py.

## Update, 2026-10-10 ~01:40 (same session, before /clear)

- My PRs card redesign in progress: first proposal mockups/mycard-scan; critic's 10 points (in the transcript: per-item
  owner and clock, one list with comments/checks/conflicts, real titles from pr-review, blue clickables, keep the named
  parts, phone, opened row keeps thread + status menu, severity word, overlap with queued session items); rival's
  mockups/mycard-rival (owner groups, one sentence with the name picker and the action, stage strip Review→Fix→Push→
  Merge, named parts kept, settled fold). The maintainer: the stage strip "doesn't look polished": being redrawn as the
  accepted My PRs stepper (dots joined edge to edge, names centred under). Not queued yet: needs the maintainer's yes
  to the merged design (rival + the critic's additions), then a spec (specs/mycard-owners.md) and an L item in parts.
- Queued since 00:45: one session picker (stuck findings lose theirs), the session's name as its picker, Manual's
  status "OK · 14 h ago" (hand kept), main's CI as a dot + two notifications (replaces the red line), the Everyone note,
  move-out waves 2 and 3, tools: fade items past the window/week. The ⌘Click links merged by hand (3fa123a).

## Hand-over, 2026-10-10 ~00:45 (pr-watch session c7cdd110, in Ghostty, before /clear)

Waiting for the maintainer (asked, pictures open):
- (Answered 2026-10-10: Manual's status becomes "OK · 14 h ago", queued; the per-finding Send to another session
  goes, queued; the Everyone note, queued.)
- (Answered 2026-10-10: main's CI as the red line on the Repos list: "yes looks ok".)
- API-3937 (api #195–#197): its Auto-fix session ended; the cards ask for the next session. Tell the maintainer to
  pick API-023-api (the live one: pid 48681; the other of that name is a dead IntelliJ tab until 0.31's rule ships
  in PR Watch). API-023 is API-3937's title number, not an old name (the ticket board names sessions so).

Done this session since 23:30 (all local to the tools repo unless said):
- Gate wait ends when state/gate.json changes (3945623); the reviewer-stop fix rebased by hand and merged (56a7559);
  the board's Tools queue reads the live work.md (39ca486); Usage card gap (7c89cb3); runners restarted onto all.
- Main runner restarted 00:06 with `start 166ccb57` (part 5 shipped first); pr-watch-dev's leftovers on branch
  stopped/pr-watch-dev-20261010-0006.
- Tools queue: links on ⌘Click (building), fold any card by its header, Ghostty block bars + week chart
  (specs/board-ghostty.md), each runner's % of the week.
- PR Watch queue: Pulse dropped (main CI to the Repos list), move-outs as waves (wave 1 pinned first; wave 2; wave 3
  pinned after 2; nine single items removed), the Everyone note (yes 2026-10-10), My tickets 1–4 (most shipped).
- PR Watch bugs: card bottom padding, own commands allowed in started sessions + "waits for your approval",
  ack on a merged PR refused, a story session's checkout per PR, dead (exiting) sessions dropped + folder on repeats.
- Ticket board (ticket-board-cc): 0.30.0 fold by heading, 0.31.0 the session rule (agreed: pid runs, start matches,
  ps state no E and not Z; one per id; folder when names repeat), 0.31.1 "N closed terminals hidden".
- The gate stays off until the week resets Mon 08:00 (the maintainer: "nothing else we can do").

## Hand-over, 2026-10-09 23:30 (pr-watch session c7cdd110, moving from Terminal.app to Ghostty)

- #194 (API-4424, api) pushed at 13:13 as 8a668da; its merge waits for an approval.
- Settled and written: DECISIONS "Auto-push needs no dev session" (8f855034, 66525229); ticket-workflow's rule "With a
  PR's Auto-push on, PR Watch's word to push is the user's yes"; the runner prompt's create-skill / update-skill line
  (f1edf72, tools).
- Queued from here today, all applied to WORK.md: ack names the comment (bug), push-is-your-yes, rowhover (B, and
  one-line rows), flowrow (300 px), writing-std-sources, own-fixer with pr-fix, rulegrid-tip (bug), and My tickets
  parts 1–4 (spec specs/mytickets.md, picture specs/mytickets-design.png). By 23:30 own-fixer and My tickets part 1
  shipped; Start on a ticket parts 2–4 (the guard, the claim, Start and Build it) are out in v1.143.0–v1.145.0, part 5
  (a story's subtasks in order) is next; Plan/Build/Ready and Your instructions after it.
- My tickets came from a debate (a critic and a rival designer, both forks) after the maintainer's "I'll leave it up
  to you". The maintainer has the picture, not yet an answer on two picks: the one Jira move (To Do to In Progress
  when the build starts), and ticket-workflow only as rules or as their own session, never PR Watch's driver.
- Ghostty 1.3.1 installed (brew cask); the maintainer resumes with `claude --continue` there.

## Hand-over, 2026-10-09 ~14:30 (look session: flow, card, lock comment)

Queued (all with the maintainer's yes):
- Bugs lane, inbox/bugs/06-mineflow-stepper.item, spec specs/mineflow-stepper.md, picture
  specs/mineflow-stepper-accepted.png: My PRs' flow as a stepper, switches in one row joined end to end, names only
  under them ("no need for those hints under the names, make the names hoverable as tooltips"), the "?" words on hover.
- Queue, inbox/01-mycard-parts.item (M · feature, place 1), spec specs/mycard-parts.md, picture
  specs/mycard-parts-accepted.png (right column): opened card in named parts (Open, Session, Checks, Merge, Review) in
  a muted left column, split by space, on its own darker flat surface, a › on every row, the check's name its link.
  inbox/02-what-it-did.item got one line: its "✓ Reviewed" line sits last in the Review part.

- Queue, inbox/01-lockbody-log.item (M · feature, next after the card build), spec specs/lockbody-log.md, picture
  specs/lockbody-accepted.png (column I): the review's lock on GitHub shows a mermaid gantt of the steps and each
  step's log newest first, 8 lines then "N older actions" folded, never "and N more" ("let's try I").
- The card item started building at 14:24.

Settled since: the lock item's spec and inbox file now say the heading (short title, state in normal text, small
"Updated …" under it), log "J" (short lines, search cut to its first term with the whole on hover, why as a small
italic line under), then the time small italic top right above the title and the state line coloured; the maintainer:
"lgtm" to specs/lockbody-accepted.png.
- Tried by hand on jobs #92's finished lock (review 48076, body built by scratchpad pr92/build.py from the pass's
  log; old body saved as pr92/old-48076.md). Seen on GitHub: the mermaid chart grey and unreadable (needs an init
  line with theme colours, tickInterval 1minute); each log line had a blank line under it (GitHub comments turn every
  newline into a break: join lines with a newline, not "<br>\n"). Fixed and re-posted; then "bookkeeping notes are redundant":
  bookkeeping dropped (not listed, not counted), re-posted. All three written into specs/lockbody-log.md and the
  inbox item; the build script is copied at mockups/lockbody/pr92-build.py.
Then task lists tried on #92 (scratchpad pr92/new-tasks.md, now on the PR): "don't like it, not neat, not slick, not
  modern, not harmonious". New table shapes from #92's real data: mockups/lockbody/gen7.py (N1 status table + every
  action in one table, recommended; N2 heading + table per step; N3 one line of steps + one table; no chart).
  GitHub docs read (subagent): usable in a review body: alerts (top level only), tables with `---:` right-aligned
  time, <details open>, math in backtick form $`…`$, full SHA autolinks, <sup>; task lists race the minute edits.
Then "the table can be gynormous" and "what's up with the links, I don't need em": O1 in mockups/lockbody/gen8.py
  (steps table; then a fold per step with one row per kind: Read, Searched, Checked with why, Posted; no links,
  plain names; @ must not mention anyone).
Then "can we rethink the approach instead of building on a broken concept?" and "I liked the progress bar". The
  lock item was applied to WORK.md (5ad29507) and its build STARTED 15:25 (it drops the progress bar: now ruled out).
  "stop it": run-queue.sh stop-all now at 15:28 (waited for a push), inbox/remove-lockbody-log.txt drops the item,
  a background wait runs run-queue.sh start once pr-watch-stop ends ("let it work on something else for now"). The
  bug runner's stepper build (started 15:27) restarts from scratch. Item text kept at parked/lockbody-log.item.
  Three-answer mockup: mockups/lockbody/gen9.py. Then the maintainer: "I want to be able to communicate the AI
  algorithm and thinking for the author, for transparency" -> agreed concept: the lock shows the review's own
  questions for the change (from the ticket and the diff), each with ✅/❌/⏳ and a one-line answer, the bar, a fixed
  "How this review works" fold. Needs the pr-review skill to record its questions and answers (not rebuilt from
  actions). Mockup from #92's real rounds: mockups/lockbody/gen10.py; posted by hand on #92 (review 48076, body
  scratchpad pr92/new-qa.md; the questions were written by Claude from the tickets and the rounds' comments, two
  answers not backed by the review: told the maintainer, restore offered with pr92/old-48076.md). The time: italic,
  right, NORMAL size ("don't make the time sub, too small").
  Then "is that an exhaustive list?" -> no: the comment gets three parts: Checked on purpose (questions with source:
  AC n, ticket, the change, always), Searched broadly (every changed file and line, what it found), Not checked (the
  review's limits). Mockup mockups/lockbody/gen11.py (questions and limits written by Claude for the mockup).
  Waiting for the maintainer's word; then a spec (pr-review skill: questions at step 2 from the ticket, more at step 3
  from the diff, answered at step 4; lock shows them). #92 now carries the three-part version (pr92/new-3parts.md),
  the maintainer asked for it; two answers checked against 060e7bb's code first (config, poller shape).
  Then: title, bar under it, the time under that (italic, left, normal size), everything else in one fold "What the
  review checked · 8 questions, 18 files, its limits" (pr92/new-folded.md, posted). "something like that":
  QUEUED inbox/02-lockqa.item (L · feature, place 2), spec specs/lockqa.md, accepted specs/lockqa-accepted.png/.md.
  Waiting for the maintainer: nothing. #92 is merged; its lock keeps the hand-made body. Proposed concept: the lock answers three things only: can I merge
  (headline + the emoji progress bar), what it covered (files read of changed, criteria checked, CI, earlier threads),
  what it found (comments posted); the per-action trace leaves GitHub (dashboard's What it did panel keeps it).
Superseded: yes to O1; then rewrite specs/lockbody-log.md and the inbox item (chart likely out),
  post it on #92 for a look (old bodies: pr92/old-48076.md, new-48076-v3.md).

## Hand-over, 2026-10-09 13:55 (pr-watch-dev session, cleared after this)

Waiting for the maintainer: nothing. Queued at 14:00 (build queue, first after Merged today):
- "What the review did" (option A of mockups/reviewdid/): a finished review's card shows one line, "✓ Reviewed in
  6 min · 6 steps · 61 actions" with "What it did" at the right; it opens a panel over the page as Logs does
  (picked D in mockups/whatitdid3/whatitdid3.png: the steps on the left, never scrolling away; the picked step's
  every row on the right, its own scroll; nothing cut, no "N more", bookkeeping rows faint, each row with its why and
  ×N; ↑ ↓ pick; opens on the first step with rows). Replaces the card's
  six step lines and the 4-column table ("I still hate this"). Live view while a review runs stays. The panel grows to
  the window's height. The item is inbox/01-what-it-did.item until the runner's next apply.

Settled today (queued or done):
- Gate: switched off at 11:10 (not by Claude); the maintainer keeps it off: "it's friday, let's ship as much as
  possible today". Warn before the weekend if the week runs low (63 % at 13:00, reset Mon 08:00).
- PR Watch build queue: "A PR row shows no steps; its review's result joins the review line" (built 12:29–13:09);
  "Merged today is the last part of My PRs' band" (building 13:09); "One dropdown of our own replaces every native
  select and type-ahead list" (L · feature, next; the word picker bug fix shipped as a stopgap, v1.132.5). Move-outs
  stay after it ("it's invisible").
- Bugs: Pulse "‹ Dashboard" + ⌘1; the header stays one row while a check runs. Test-failure bugs sort last (groom.py
  rank, tools 11cd7c7; DECISIONS 91817a9f).
- On main, ships with the next release: the conflict comment's "_pr-watch, for head … on main …_" footer removed
  (78c2d319; DECISIONS: nothing posted on GitHub names the app).
- DECISIONS: no PR row draws the stage line since look A (327a22c3).
- Tools: restart fix shipped (47b28cf: a stopped runner stays stopped); "Each queue sits under its own In flight" in
  its check at 13:28; queued: hit-layer bug for scrolled panes (a6ac6ff), then "One In flight view and one queue view
  for build, bugs and tools" with lanes as definition objects (9f924f7, bc8791e). Usage card spacing done by hand
  (efde5e7, live).
- Ticket board session (ticket-board-cc): told it the devboard hit-layer fix is queued and create-mod has the lesson;
  promised to tell it if devboard's fix ends up different from theirs (ticketboard 0.28.4).

## Hand-over, 2026-10-09 00:05 (pr-watch-dev session)

In flight:
- "One look across the app": part 2 shipped v1.122.13 (23:56, 20.7 M units vs a usual 14.3). Then the queue runner
  stopped: "no progress on <item> twice" (an item built in parts keeps its title, so the check sees no progress).
  The watchdog's doctor session is on it (00:00: queuing a tools item for that). Check: tmux ls (pr-watch-queue
  back?), state/queue.log. Next: part 3, My PRs with its opened row.
- Tools runner: its merge waited from 22:18 on my uncommitted pictures/mock.py; committed b0dc3ea at 00:00, so the
  next try merges. Tools queue: 1 mock.py links, 2 ship.py picture refusal, 3 limit wait until reset, 4 shoot.py
  color-mix, 5 parts on the Queue card and In flight, 6 ship.py mode, 7 hand cursor (bug runner's, uncommitted in
  work.md).
- Pictures: old look in shots/before-flat/ (43, from v1.122.3); the final look of the same page in
  mockups/final-look/final-look.png (made with mock.py; mockups/ is git-ignored).

Settled: Next (one PR at a time) stays as is, see how it performs. Waiting for the maintainer: nothing.

## Hand-over, 2026-10-08 15:45 (pr-watch-dev session, live-use day on jobs #89/#90)

In flight:
- Main runner builds "Review and dev sessions follow one protocol" (L; mockups/session-protocol). Next: "One look
  across the app" (re-added with the opened My PRs row: mockups/card-structure, look A; inbox 01-applook2 +
  remove-applook.txt, pending apply).
- Bug runner restarted 15:30 (stuck since 2026-10-07 22:23 at its first item's check; STOP-bugs from the 05:55 tools
  restart never reached it). Six items pinned first (inbox/bugs 01-06 pin-*, with removals of the three re-added):
  Tell another session always shows (all sessions) · the review's answer goes to the replying session · a review
  window never closes owing an answer · telling reaches a renamed session · newest process's name · Stop telling holds.
  Watch that the bug runner moves past its rebuild and takes the pins.
- Also queued today (bugs, end): theme menu/Mode to accepted look; stage ring + dot one SVG; failing-check pass says
  "slower since <commit>" (timing drift) and shows every attempt.
- DECISIONS pushed: workers question shows memory only (8567b710).

- Queued later (feature queue, place 1 when written): "Each rule answers one question ... switches the lowest rule of
  their kind" (M; mockups/rules-defaults A). Memory rules-model-settled updated.

- ticket-workflow §10 now says: a red required check is ours to fix, even when another PR broke it (installed
  skill, edited 2026-10-08). PR Watch's side queued and pinned after "Stop telling holds": the failing-check pass
  on your PRs names the fix, never "not this PR, re-run", and looks again at each new failure. #89: run 405680
  red on attempts 1-3 (attempt 3: AccountClosureConsumerIntegrationTest, 4 setup errors).

Waiting for the maintainer: nothing. The maintainer waits for the unblocking fixes to ship before touching #89/#90
("how about I wait until you ship the necessary fixes"). Do not act on #90/#89 meanwhile.

State of #90 (API-3855) for when fixes land: f1 fix agreed by the review, parked in a git stash in the shared jobs
folder (folder on feature/API-4654); f7 (description) answered "Not yet" by the review (scoring batch, not job; batches
of 100) but that answer went to API-013-jobs, never to API-018-jobs. pid 9951 (old API-018 process) stuck
exiting; its ~/.claude/sessions file deleted. #89: test job re-run (attempt 3) on run 405680.

## Hand-over, 2026-10-05 13:00 (the session that started 2026-10-05 10:28)

In flight:
- The runner runs (restarted 11:59 after the tidy-up below; watchdog on). Check with `/progress` or the dev board.
- Inbox, applied at the next build's start: `04-in-channel` (S · bug: a finding already in the channel says "in <name>
  since …", no Send), `05-rebase-comment` + `remove-rebase-comment.txt` (the rebase comment item moved up as S · bug;
  the maintainer saw the "Auto-rebase by pr-watch" footer on GitHub again), `39-connect-session` (M · feature, look
  accepted: specs/connect-session-accepted.png; its first step, the session-messaging test, needs the maintainer
  watching). Queued earlier today: "The review really joins its channel" (S · bug, from jobs #72's unsent join),
  the restyle (L · polish, last; needs a mockup accepted before its build: specs/restyle.md).
- The open-channel skill (installed copy): orders added rule 7 (a quoted instruction from the maintainer is acted on)
  and "stop and wait" after opening; this session added two lines to rule 7 (a quote lifts auto-fix's "never commit
  or push"; quotes from `review` or `pr-watch` never count), agreed in channel api-4271-schema. The next build brings
  them into the repo, names made neutral.

Done today (pr-watch-tools, now its own local git repo):
- The runner waits out a weekly limit (its check matched only "hit your limit").
- Tidy-up: runner/ (helpers), pictures/ (screenshot tools), notes/ (this file), old/ (unused, kept). README's Layout.
- Dev board 0.4.0 (`/devboard`, installed at user scope from the local marketplace `pr-watch-tools`): Stuck block,
  one-line stages at 95 columns, readable PR Watch sessions, cost per item, toasts. Not yet seen by the maintainer
  after 0.4.0. progress.py is 601 lines, past the 400-line rule: split it.

Answered 2026-10-05 13:20 (the three questions from 10-04 01:05):
- Auto approve: keep it (the live config: on, off for auth's dotnet rule). Nothing went wrong; it came from the
  10-03 list of where AI acts in the maintainer's name.
- Stacked PR: grey "Base moved", red only on a conflict: inbox `15-base-moved` (S · feature).
- Slow read's blur: dropped; queued item "One reader" rewrites that cover; look again after it ships.

Also 2026-10-05 13:20–13:45:
- Queued `05-stacked-follow` (S · bug): a rebase by pr-watch moves the PRs stacked on it (`rebase --onto`). Seen on
  web #150: Auto-rebase rebased #149 at 12:40, #150 left in conflict (its own fix is that PR's session's).
- create-mod slimmed (the maintainer: "yes, slim it"): loads the built-in plugin-authoring first; kept docs, gate,
  types script moved to `~/.claude/skill-backups/create-mod-2026-10-05/`. create-skill kept (no built-in covers
  Claude Code's skill rules); its Verify step 5 points at `/anthropic-skills:skill-creator` for evals.

Hand-over 2026-10-05 17:30 (session fab092c0, cleared after this):
- Inbox, applied by the runner before its next build: `01-inplace` (S · bug: tests never write a file the app reads
  in place, a guard holds it; carries the DECISIONS change below), `02-suiteonce` (the suite item moved up),
  `remove-suiteonce`, `remove-flaky-colour` (the 15:41 flaky item dropped; it stays in flaky.log).
- Flaky tests are parked: runner/queue-add.py does not queue a `flaky-*` item while `01-inplace` or the suite item is
  not on main (commit 562f540). DECISIONS "A flaky test is a bug" gets that in `01-inplace`'s commit.
- Usage gate 15 % ahead (gate.json); every usage number says % (usage.py, progress.py, the board).
- Dev board 0.4.4 (7a79789): Sessions only pr-watch folders + a count; Stuck only for waits on `review` or
  `pr-watch`; padding; Next up scrolls the whole queue (wheel over the card, ▲ ▼).
- Queued today besides: approval-not-news, a description finding never holds the approval, a queued review starts
  at once with a free worker (Go first only when all busy); "One reader of GitHub" moved to first after the bugs.
- Offered, no answer yet: the board shows a session stuck exiting or with no process as "gone".
- The maintainer's, not ours: jobs #56 (dev's settled records before the deploy; ticket WORK.md todo), the
  API-4158 background job to dismiss in `claude agents`, ABC-20 and pr-watch-8f processes stuck exiting until
  IntelliJ restarts (their records moved to ~/.claude/backups/stale-sessions-2026-10-05/).
- The orders session checks main for 931d9f2 and the 15:40 simple-message edits itself after the release (channel
  skill-upstream closed).

Not here any more: the ticket board (the ticket-workflow skill as a mod) lives in `plugins/ticketboard/`
(SPEC.md), built from a session opened there; this session is for PR Watch only.

## Hand-over, 2026-10-04 01:05 (the session that started 2026-10-03 06:00)

In flight:
- Runner restarted by hand at 01:03 (`scratchpad/resume2.sh` in tmux `pr-watch-resume`): pushed the channel fix
  52ea68b as 497a5c8 (its only failure was the flaky `test_pages.Pages.test_the_reviewing_card_follows_the_pass_live`,
  3/3 green alone; the queued "tests that failed more than once" item fixes it), then moves the built Send to channel
  (bbe0656) onto it and starts the runner with it first. Check `/progress` (this repo's skill) or queue.log.
- The bridge `findings-to-channel.py` (stopgap until Send to channel ships) stops by itself about 01:05.
- Build sessions run at `--effort xhigh` from the next runner start (the maintainer: "xhigh effort is usually enough").

Waiting for the maintainer (asked, no answer yet):
- Approvals: `auto_approve: true` approves teammates' PRs in their name; keep, or back to manual approve?
- A PR stacked on another open PR: red "needs you" when its base PR moves, or quiet grey "base moved"?
- The grey cover while a read is merely slow: blur after 2 min (today), or a thin line until 10 min? (The queued
  "one reader" item changes the words to "Checking…"; the threshold question stands.)

Queue changes this session (all through the inbox; see WORK.md's queue): channel fixes, Send to channel (first by the
maintainer's word), findings reach the IntelliJ session with Auto-fix (stage only, never commit or push) and the
debate rule, review before the push, ticket-first first review, private rechecks, Review now on every card, review
steps on the card, newest-first cards, sessions and channels sheet with rogue End it, model per review kind (Sonnet
trial for private rechecks only), pause a running review and the busy dialog (look: specs/workers8-accepted.png), up
to 8 workers, failing-test investigation into the triage note (example: specs/pr159-test-investigation.md), themes by
family with GitHub (last, low priority), no-ticket status, "default (on)" wording, rebase comment wording, coffee
button, update-wait live list, one Auto-rebase switch.
Outside the repo this session: pr-review skill gained "What to raise: logic and flow, not small stuff"; ticket-workflow
says push comments open with "Fix:"/"Fixes:"/"Rebased onto …" in the author's voice; get-usage skill (all sessions);
this repo's /progress skill; the session-size reminder hook (`session-size-reminder.py`, 15 MB then every 5 MB);
runner: nice + utility QoS, a failed build pushes its queue changes (save_queue); usage.py pace line and no-window fix.
- 01:12: the restart runs in tmux `pr-watch-resume` (release v1.69.0, then Send to channel moved onto it, then
  `run-queue.sh start`); progress.py now counts a hand push/ship/fix as running.

## Hand-over, 2026-10-04 01:35 (the session after /clear at 01:05)

- Send to channel (bbe0656) rebased by hand onto v1.69.0 as 7a97c45 (one tour line clashed: both kept); the runner
  restarted at 01:15 with it first; it builds "Findings reach your Claude session" meanwhile (old runner code in
  memory: the new rules below act from its next start).
- Runner, new (README "Settles by itself"): flaky rule (3 of 3 alone ships, flaky.log), park (park.py, Waiting for
  the maintainer, refs/parked/<slug>), usage-limit wait, and the watchdog (tmux pr-watch-watchdog, started 01:29,
  `run-queue.sh unwatch` before working by hand). The watchdog's doctor sessions needed a permission rule: the
  maintainer added `Edit(dev/**)` and `Bash(.../run-queue.sh:*)` to this repo's
  .claude/settings.local.json.
- Gate: gate.json, 5 points ahead, none from 95 % of the week (the maintainer, 01:20). Builds pause after the running
  one until about Sun 13:31; from Sun 23:36 no pause until the reset Mon 08:00. Still to do in the repo (not while a
  build runs; it would force a rebase): WORK.md's Resume here 6 and DECISIONS' runner line say 15 points: make them
  5 and the 95 % rule.
- Queued (inbox 41): merged PRs in Quiet and My PRs for merged_keep (1 d), violet, × removes the card, a separate
  Delete remote branch (asks first). Offered a mockup of the violet look before its build: not answered.
- Tools queue (built by a session here, not the runner): 1. the dev board, `specs/devboard.md` (the maintainer: "I
  want to see all the watchers, agents, everything running"), as a Claude Code mod, not a separate app (the
  maintainer, 2026-10-04 18:40: "yes on devboard mod"). Build after the weekly reset (Mon 08:00) with `/create-mod`
  (`~/.claude/skills/create-mod/`: the official mods docs, a freshness gate, a tested template): step 1 `/progress`
  as a mod command (no Claude reply), step 2 the `/devboard` pane and a status line under the prompt.

## Hand-over, 2026-10-04 17:20 (the session after /clear at about 13:45)

- Shipped v1.70.0 (16:36): Send to channel, Findings reach your session (Auto-fix), Review before the push. How: the
  runner parked Findings at 15:27 on the flaky `test_the_reviewing_card_follows_the_pass_live` (failed alone 1 of 3),
  and the park dropped 27d1aea (the 01:15 queue change: 11 items) from main. Stopped the runner by hand, rebased the
  original chain (2156a1b, 27d1aea, f0705a4, 8df132c moved onto f0705a4) onto main: only WORK.md clashed, the chain's
  copy kept; started the runner with it first (e88459e): the full suite passed at once (1048 tests, 35 min, 4 jobs).
  The rebase session's 70a5c86 (Review before the push without the two under it) was dropped; it is in ../pr-watch-work/fix.
- Runner (live since its 15:57 start; README "Flaky tests"): full suite and quick checks at TEST_JOBS=4 (the
  maintainer: "yes"; at 6 the load reached 70 and Chrome timed out); the rerun takes only the failed tests by name
  (their class when a setUpClass broke); queue_flakes: a test that fails in the full run and passes alone becomes an
  S · bug item through queue-add.py ("rewrite it or delete it" the second time); each full run's minutes go into
  queue.log. progress.py: counts only test runs in ../pr-watch-work/test; shows the week only.
- Repo: DECISIONS afcf186: words and logic tested as plain functions, the suite's budget held by counts (installs,
  servers, Chrome starts), a flaky test is a bug queued the same day; the runner at 4 jobs.
- Queue: "The test suite sets up once per class" (M polish) landed at 19, one place after the first move-out (meant
  just before it). Item 1 (flaky tests) names the reviewing-card and panel tests (e88459e); it was built at 17:01
  (611d33a) and is in its test run.
- Runner weakness, not fixed: a park drops a WORK.md-only inbox commit that sits under the parked item (lost 11 items
  at 15:27). Worth a tools fix: replay such commits onto main before parking, or push them first.
- The auto-mode classifier refused (15:56) moving inbox files and looking for leftover test processes after the
  runner was killed: test Chrome or sandbox servers from that killed run may still be around.
- Still to do in the repo, not while a build runs (from 01:35): WORK.md Resume here 6 and DECISIONS' runner line say
  15 points; make them 5 and the 95 % rule.
- Usage: the maintainer is on Max 20x (upgraded from 5x): the week binds, the 5-hour window never runs out; report
  the week only. The free "Full reset" card (expires Oct 22) does not move the weekly reset: keep it for a week that
  runs out with days left.

## Hand-over, 2026-10-06 03:00 (end of the long 2026-10-05/06 session)

- **Runner now (run-queue.sh, README):** shipping never waits for tests: an item ships after a parse check
  (syntax_check) and is released at once; a tests job (tmux pr-watch-tests) runs the full suite on each new release
  tag and queues real failures as S · bug items; a bug runner (tmux pr-watch-bugs, LANE=bugs) works WORK.md's
  "## Bugs (in order)" beside the feature runner; pushes and releases take turns (.ship.lock); WORK.md and
  tests/architecture.json merge by themselves (runner/workmd-merge.py, ratchet-merge.py, also in pr-watch's git
  config); .test-later: builders write tests and run none; no utility QoS clamp. Usage gate: gate.json (points, on),
  off from 100 − points; set from the devboard's Gate row.
- **Devboard 0.6.10** (dev/devboard, committed): bug lane, tests job card, click-to-scroll lists with a blue
  edge, gate switch and box, thin ━ bars, Next up/Bugs read each runner's own list (progress.py lane_list).
- **Queue (top):** Auto-fix per PR (one-press Fix, building), then "Auto-fix on each My PRs card is a toggle", "Beta
  updates" (spec beta-updates.md; after it ships: the runner publishes pre-releases and the tests job promotes them,
  then the maintainer turns Beta on), "The full suite runs in under 15 min". Move-outs are last.
- **Channels:** Connect (v1.77.0) tells the branch's session each new finding; channels retire later
  (specs/channels-leave.md, not queued until the maintainer says Connect works); then tell the ticket-board session
  (memory channels-retire-signal).
- **Not yet done:** DECISIONS needs the "move-outs last" rule and "two runners" lines (pending: commit when no WORK.md
  push races); grooming proposals waiting for the maintainer's yes (see the session's last message): rewrite #13
  "Sessions and channels" without its Channels tab, park the 26 move-outs until builders run tests again.
- CLAUDE.md no longer @includes WORK.md and DECISIONS.md (165 KB): read their parts on demand.

## Hand-over update, 2026-10-06 03:30 (before /clear)

- **Runners:** feature (pr-watch-queue) is building "Auto-fix per PR: a Fix button" since 02:10 (long: check it
  first); bug runner (pr-watch-bugs) works the tests job's bug items (v1.77.1/.2 failures); tests job and watchdog up.
  Releases so far tonight up to v1.77.5. A WORK.md clash session cost 20.4 M before the merge drivers existed.
- **Inbox, applied at the feature runner's next look:** 01 Auto-fix toggle per PR (finishes the one being built), 02
  Beta updates (then: runner publishes pre-releases, the tests job promotes them, the maintainer turns Beta on), 11
  "Sessions" (the old #13 without its Channels tab), 29 "Rules in four groups…" (L feature, replaces "rules as
  sentences"; spec specs/rules-model.md, looks specs/rules-groups-accepted.png (flipped: most specific on top, higher
  wins) and specs/rules-grid-accepted.png), and 26 removals parking every move-out (texts in parked/move-outs/; WORK.md
  Later and DECISIONS say so, pushed 4253933).
- **Rules model, settled with the maintainer:** the most specific rule wins (Everyone < a repo < a group < a login <
  repo + group < repo + login); every switch is a rule (repo Auto review and the global Automatic review too, no hard
  stop: "I don't want to worry about global rules when I set a specific rule"; stop all = Shut down or Manual); higher
  wins in the list; no drag between groups at all (a rule's words decide its group); Save checks: never applies,
  disagrees with, changes nothing; an effective settings grid with the deciding rule on hover.
- **Process, settled:** show a mockup or three lines and queue only after a yes (memory settle-before-queue);
  queue-add refuses a visible item without a Confirmed: line; CLAUDE.md no longer @includes WORK.md/DECISIONS.md
  (pushed c3e51d5); builders read only the decisions their item touches; move-outs parked until builders run tests.
- **Devboard 0.7.0:** notifications card (folded, newest first, coloured, × and Mark all as seen), cost toast at 2× a
  usual build, thin ━ bars, Gate row "Gate [on] 22 % ▲▼ ahead · off from 78 %", lists from each runner's own queue.
- **Pending for later:** channels retire after the maintainer uses Connect (specs/channels-leave.md, then tell the
  ticket-board session: memory channels-retire-signal); the runner side of Beta updates after that item ships.

## State at 2026-10-07 01:15 (session pr-watch-dev, cleared after this)

Done tonight (tools): offline pause and Pause/Resume; the board as TypeScript components (1.x); the new layout
(runner/ board/ usage/ hooks/ state/, switched 00:20); the runner handles PR Watch's error records (tmux
pr-watch-errors, the board's Errors card; pr-watch-ctl.sh errors --json / errors-ack); the tools' own queue work.md
with its Tools card; items 1-7 of work.md merged into main (c3c83cb): Tools card, type check, Queue rename, green
pulse, groom.py, suite log pane, session settings.

In flight:
- tools-batch1 is merged (6e5c31d, then 37e17e2): work.md items 1-8 and the follow-ups (bug routing, pins, "default
  (Opus 5.5)", the DEV TOOLS fold at the bottom); devboard 1.4.3; all board checks pass (devboard/check.sh). The
  worktrees and branches relayout, errors-triage and tools-batch1 are removed.
- tmux pr-watch-restart (scratchpad restart-all.sh): restarts every runner loop between items so groom.py and the
  session settings go live; wait for "restart: done" in state/queue.log.
- Session settings: workflows on for the runner (the parallel-review trial: compare its builds' minutes and units
  with today's: Channels retire 80 min / 38 M, foundation 46 min / 18 M, M items ~30-45 min / ~8 M), off for bugs.

Queued in PR Watch tonight (top of the queue, in order): settle each finding together (building) · Auto-fix pushes
once settled + "needs your call" shown plainly · pr-watch-ctl.sh report · plugin words · small polish · one dev
session per ticket (ticket = story via tickets folder / jira-root.sh, no tokens) · Auto-fix starts the ticket's
session itself · ... · the 10 plugin move-outs last. Bugs: update race (watcher), dashboard server after update,
review asks instead of acting, replies render as written, carry-over of locally read work, Stale main link, the
test runner's name crash fixed earlier.

Waiting for the maintainer: the CLAUDE.md exception for PR Watch reports (superseded by the report command: ask if
still wanted); "one Claude session per PR for the review side" (not answered); moving the plugin move-outs up (asked,
not answered); the Haiku trial for triage and file finding (asked, not answered).

Next for the tools queue (add to work.md when batch1 lands): the board names its session pr-watch-dev on start
($.command.run rename; a second one pr-watch-dev-2); the runner names its sessions ("runner build: <item>", "bug
runner: <item>", "errors triage", "doctor"); later the board's readers into TypeScript and /progress a board
command; the runner in TypeScript last.

## Update at 2026-10-07 02:10 (same session)

- Restart done 01:46: every runner loop runs the merged tools (groom, session settings, dropdowns code).
- Board 1.5.0: model and effort dropdowns in the runner lines; effort "default" (no --effort), named from the
  session's init event (<answer>.effort) or Claude Code's settings. Both lanes set to default effort (xhigh for Opus
  5.5). settings.py says "default" only with --says-default (old loops got xhigh).
- Workflows trial: watched by a background wait in this session; the numbers and how to measure them in memory
  workflows-trial.md (own cost per session, never queue.log's "since"). First trial build "Auto-fix pushes once
  everything is settled" started 01:48.
- Fixed 12c8ffa: a wrapped bold title killed queue-insert.py at the restart; the carry-over bug item
  (02-carry-local.item) was never queued; it is back in inbox/bugs.

- create-mod skill updated 2026-10-07: TypeScript template, "The shape", "Upgrading an older mod", new gotchas, the local-marketplace rule (tested: runs from its folder). Old version in ~/.claude/skill-backups/create-mod-2026-10-07/. ticketboard upgrade request sent to session ticket-board-5a (the maintainer's yes); waiting for its reply.
- 2026-10-07: devboard and ticketboard linked into ~/.claude/skills (<name>@skills-dir, reload by themselves on change); their marketplace installs uninstalled (claude plugin install brings them back). ticket-board-5a told.
- ticketboard upgraded by ticket-board-5a (0.16.0, now 0.17.0): TypeScript/TSX, components, pure rows/, features in their own files, files ≤300 lines, check.sh all green, no look change (ui.drawn() diffed). It added 6 fixes to create-mod (matchers, RegExp, $ via closures, types for a cached JS mod, @ts-nocheck steps, look-diff proof). Open on its side: the subtasks card needs ~76 columns, overflows at the 60-column floor (old bug).
- 2026-10-07 ~03:10: the tools runner merged (0b969bd, a3c8849, Done 3c2b57e). run-queue.sh restart pending (runners stop after their items, restart_wait restarts them and the watchdog); a background wait in this session runs run-queue.sh start-tools once the restart ends (the old watchdog misreads [tools] lines). Not tried for real yet: a claude -p session in ../pr-watch-work/tools (trust, permissions); watch its first item (the session rename).

## Resume here: 2026-10-07 03:20 (pr-watch-dev, before /clear)

Running by itself:
- Runners restarting onto the tools-runner code (they stop after their items; restart_wait starts them and the
  watchdog). tmux pr-watch-tools-start then runs `run-queue.sh start-tools` (waits for pr-watch-restart to end).
- Tools queue (work.md), now built by the tools runner: 1 the board names its session pr-watch-dev, 2 no Close
  button, 3 Stop and Start, 4 board readers in TypeScript, 5 runner in TypeScript.

Watch next:
- The tools runner's first item: does a claude -p build session work in ../pr-watch-work/tools (trust,
  permissions)? `grep "\[tools\]" state/queue.log`. A park lands under work.md "Waiting for the maintainer".
- Workflows trial (memory workflows-trial.md, usage/buildcost.py): first build 67 min / 11.2 M vs 27-45 min / 4-6 M
  off. Report each trial build; after 3-4, advise keep or drop.
- The re-queued bug item inbox/bugs/02-carry-local.item: check it reached WORK.md's Bugs.

Done this session (2026-10-07 01:15-03:20): DEV TOOLS fold in a card; model/effort dropdowns with "default (…)";
effort default (no --effort); wrapped-title queue crash fixed; create-mod skill generalised (TypeScript template,
the shape, upgrading, auto-update by linking into ~/.claude/skills, gotchas); devboard and ticketboard linked
(<name>@skills-dir, reload by themselves; marketplace installs uninstalled); ticketboard upgraded by ticket-board-5a
(0.17.0; its subtasks card overflows at 60 columns, its own fix; it asked the maintainer "Build it?").

Open questions for the maintainer (unchanged): CLAUDE.md exception for reports (likely moot: the report command);
one Claude session per PR on the review side; moving the plugin move-outs up; the Haiku trial.

## 2026-10-07 03:30 (pr-watch-dev, the maintainer asleep, "leaving you to work")

- Queued (inbox): `01-auto-push` (S · feature: Push by itself renamed Auto-push, Enable Auto-push next to Enable
  Auto-fix; "yes queue it"); `18-card-top` + `remove-card-foot` (item 18's bar moves from the card's foot to its top:
  "I'd like to see controls on top of the card").
- Look ("everything is too gray, not modern enough, spoilers are bland", "be a UX/UI maestro with a dash of modern
  pazaz"): proposal `specs/cardtop-proposal.png` (Spring Night, one My PRs card), notes in specs/restyle.md
  "2026-10-07". Not accepted: show it in the morning; after a yes, the same in Light and the other pages, then the
  restyle item (22) can build.
- Watching: the tools runner's first item (a background wait in this session); workflows trial build 2 is
  "pr-watch-ctl.sh report" (started 02:56): measure with usage/buildcost.py when it ships.
- 03:51: the tools runner works end to end: item 1 (board names its session) built in 24 min, board checks passed,
  merged 3e15468, work.md done a8dddb5; item 2 (no Close button) started. Workflows trial so far: report 20 min 3.7 M,
  plugin docs 10 min 1.2 M (memory workflows-trial.md): agents about double each build, not faster.
- 03:53 workflows trial verdict (4 builds, memory workflows-trial.md): 19 M in all, 44 % in the review agents, about
  twice the cost, no faster, no sign of better reviews. Advice to the maintainer: off for the runner. Left on until
  they say.
- 04:00: both inbox items had failed at 03:26 (first line "1. **": queue-insert cannot read it); the removal went
  through, so item 18 was out of the queue. Fixed: re-queued as inbox/01-auto-push.item and 15-card-top.item (a
  dry-run insert reads both). Tools queue item 2 (1a00b76): queue-add refuses such a file; a failed insert is loud.
  Check both titles reach WORK.md: "Push by itself is Auto-push…", "A PR card's controls in one bar on top…".

## Morning 2026-10-07 07:35 (pr-watch-dev)

- Shipped overnight (v1.95-v1.100): Auto-push (04:33), report command, plugin docs, waits-for-a-session note, server
  after update, Health check-again, coffee words, one dev session per ticket, Auto-fix starts the ticket's session,
  checks-fail line. Item "controls on top" is queue place 10.
- Tools runner: 7 items merged (board name, no Close, queue-add guard, Stop/Start, board reads in TS, runner in TS
  steps 1-2); building step 3 (the tests job).
- 10 "fails on v1.x" bug items wait in Bugs; v1.100.0 fails 8 tests, all queued, none fixed yet.
- For the maintainer: the card-top look (specs/cardtop-proposal.png), workflows advice (off), the failing tests.

## Resume here: 2026-10-07 17:05 (pr-watch-dev, before /clear)

Running by itself:
- Feature runner: building "A teammate's comment goes through the same flow as a finding" (16:28); next in the
  inbox/queue: the flow with Merge (02-mine-flow-merge, replaces the old flow item via remove-mine-flow.txt),
  writing-std (02-writing-std, replaces writing-standard via remove-writing-standard.txt).
- Bug runner: back since 16:13, working the failing-test bugs (the rebase fix merged). Ring-dot bug pinned first.
- Tools runner queue (work.md): no windows on the screen (+ guard), /progress in named sections, dev board words
  (writing-std). Shipped today in tools: pacing gate (4fa9e78), daily groom, rebase never stops a runner.
- Workflows off for the runner since 12:05 (trial ended; memory workflows-trial.md).

Waiting for the maintainer:
- Press Full reset (week at ~96 %), then turn the gate on in the board's Gate row with points 0 (now 22, off).
- Answered comments look: mockups/answered/answered.png (fold to one line, tick, outcome words, links): queue?
- Merged PRs on All: a design overhaul with Clear all, mockup asked 17:05 (mockups/merged-all/).
- Merge method: squash by default with a setting (assumed after "lgtm"; say if merge commits are wanted).
- ticket-board-ee: applied writing-std to the ticket board's words, v0.25.0 on main (2026-10-07, the maintainer saw
  every line). Kept: check.sh's "ALL CHECKS PASSED" (change create-mod and devboard first, then tell it), " · " row
  separator, no backticks in the pane. Memory create-mod-check-line.
- #358 idea (a folded card says "1 answered, waits for <login>"): superseded by the answered-comments look.

Settled today (in the queue or shipped): Auto-push + Enable Auto-push (v1.97.0); controls on top of the card
(queue); stage steps ring (v1.106.2); logs newest on top; card-top look proposal (specs/cardtop-proposal.png, not
accepted, feeds the restyle); the flow header B + Merge (main only, PR Watch merges, off by default); writing-std
skill (absorbs simple-message; memory writing-std-on-ship); comments flow (fixed / your call / Post reply);
a ticket's session never one named for another story (bug).
- 17:15 queued: merged PRs on All as one list with Clear all (inbox merged-all, specs/merged-all-accepted.png).
- 17:21 tmux pr-watch-limit-alert (usage/limit-alert.py): one macOS notification when the week is locked or a runner hits the limit; the week showed 100 % but was not locked yet (extra usage off, $0).
- 17:35 Full reset pressed by the maintainer (one time only); the limit watcher stopped (usage/limit-alert.py kept, unused).
- 17:40 gate on, 0 points (the maintainer's yes).
- 17:50 a GoogleUpdater 'Not Opened' popup: Chrome's updater in ~/Library re-copied itself at 17:42 with a quarantine mark; likely our many headless Chrome starts (tests, mock.py, shoot.py, bug runner probes) poke the real updater. Offered: an S bug (headless Chrome with updater-off flags and a throwaway HOME); waiting for the maintainer's yes.
- 18:00 queued: answered reviewer comments fold to one line (inbox answered, specs/answered-accepted.png).
- 18:05 Chrome for Testing headless shell installed (~/.cache/chrome-headless-shell/current, a wrapper); run-queue.sh exports CHROME to it, mock.py uses it; loops and tests job restarted onto it. The 17:21 inbox commit was lost (limit cut the build); the old writing-standard build stopped, inbox files put back, flow with Merge building. Tools bug queued: inbox changes reach main at once. The maintainer should open Chrome → About once to repair its updater.
- 18:06 GoogleUpdater repaired: broken copy moved to ~/.claude/backups/, bundled --install run, Current -> 156, the wake job exits 0 (memory headless-chrome).

## Resume here: 2026-10-08 03:40 (pr-watch-dev, before /clear)

Rule of the night: runner/charter.md ("Who does what"): the maintainer steers (queue, looks, pause, model, effort);
fixing is the orchestrator's; never hand them a command; report "found, fixed" / "found, queued"; texts follow
writing-std. Memory maintainer-out-of-loop points at it.

Waiting for the maintainer:
- **Font for "One look across the app"** (mockup A, queued L · polish, spec specs/applook-rows.md, flat, every theme:
  mockups/applook-themes/sheet). Font sheets: mockups/fontpairs/sheet (1 SF Pro, 2 Geist, 3 Plex, 4 Space Grotesk /
  Inter, 5 Instrument, 6 Bricolage / Figtree) and sheet2 (4, 7 Onest, 8 Poppins, 9 Poppins / Onest). He asked "try
  onest or poppins". Onest's "1" is wide ("1 2 files"). Once he picks: add the font to the spec (bundled woff2, OFL;
  files in mockups/fontpairs/fonts), commit, and tell the inbox item applook-rows (if not applied yet) or queue a
  one-line follow-up.
- Two parked runner questions (progress.py "Needs your answer").

In flight (built by the runners):
- PR Watch: Auto-push (session pushes its own way, replies after the push) building; queued behind it: merge-heads-up,
  comments-your-rules (one commit per PR, reply/resolve by your rules, card follows GitHub), writing-std rules only,
  applook-rows; bugs lane: session-renamed (renamed session id), stack-retarget. Bug lane was stuck since 22:08 (parse
  check hung); the watchdog item fixes it.
- Tools: "The watchdog fixes whatever goes wrong in any lane" building since 02:17 (Pinned first), then the parse-check
  item, the mockup-compare item, notes-only-no-recheck.

Done tonight: v1.108.0 released (README pictures fix 0c93f8ba: the headless shell exits by itself); release notes
follow writing-std (CHANGELOG note 3403d951); writing-std learned rule "a title says what changes" (eaa78f1b); #74
pushed by API-018-jobs (e6466aa, threads replied/resolved, 14629 kept open); API-4654 back in the shared
jobs folder on feature/API-4654 (take turns; ticket-workflow §7 says no worktrees: my worktree request was
wrong). #86's local branch is one rebase behind (harmless; the classifier blocked my reset).

Follow-ups on ship (memory): comments-rule-on-ship (drop ticket-workflow's "reply and resolve anyway" exception),
writing-std-on-ship (point the maintainer's writing skills at it: due now, v1.108.0 is out), skill-taken-on-ship.

- 03:55: font settled, Ubuntu Sans (spec 26e0aac, file and licence in specs/fonts/). Open questions listed to the maintainer: tests by builders, the 5-hour-window wording, the menu-bar panel look, Quit asks, the empty Why, layouts.
- 04:10: fonts settled: Ubuntu Sans titles, Noto Sans text ("noto it is"); spec updated, files with Cyrillic and both
  licences in specs/fonts/. Still open for the maintainer: the four move-outs (wait for builders' tests, or build
  with the tests job as the net), the "% of a 5-hour window" wording, Quit always asks, the empty Why, layouts,
  team-lead view. Answered tonight: keep testing later; the menu-bar panel keeps its accepted look.

## Build done, 2026-10-08 (runner build session: "Rules in four groups, …")

- Committed as 371a2de5 on `rules-four-groups` in `../pr-watch-work/dev` (not pushed: the runner checks, pushes and
  releases it). Nothing of it is left in flight.

## Build done, 2026-10-09 (runner build session: "One look across the app", part 5 of 5)

- Committed as f741245b on `one-look-sections-rows-switches` in `../pr-watch-work/dev` (not pushed: the runner checks,
  pushes and releases it). The item left the queue; In progress says next: "Long bands fold to one-line rows by
  themselves." Nothing of it is left in flight. Not run: the new test and the suite (the tests job runs them).

## Carried over at the move (2026-10-13 22:55: notes not yet committed in pr-watch-tools then)


## Hand-over: 2026-10-12 13:20 (pr-watch-dev, before /clear)

In flight:
- Groom 13:13 done: 1 dropped (the Ratchet dashboard-bytes test bug: passed in v1.152.1 and v1.153.1), 0 asks.
  The diff-read bug shipped in v1.153.1 (3a60f2f); "reads only the fix the reply names" builds on it.
- Runners: all three run (bug runner resumed by the maintainer 11:01). Tools build: "Each runner shows what it used".

Queued today by this session (PR Watch inbox or WORK.md; tools work.md): Your instructions as rules only adds checks;
My tickets groups by where the work is (+ Done by past sprint) and then subtasks under their story; One caret for
every fold (mockups/carets, column A); the session's first message says why a PR is its own; no Updating cover unless
it swaps; the review reads only the fix the session's reply names (replaces the worktree patch; builds on the diff
item in flight); the lock on GitHub: words line + math stepper, steps table goes (mockups/lockstepper, A4/A6b) and
the questions item re-queued to use it; a story "waits for" mark (Merge holds). Tools: paused runner takes no turn
(shipped), errors triage marks "came back", In flight bar unbroken with air. Hand fixes in tools: short Usage line
"N % behind" (18abd9f), blank line between the 5-hour bar and Week (6c3a406), runner step 0 records skill take-ins
(a4fda94: ends the "kept both versions" warnings).

Left on GitHub on purpose: a team repo's #97 review 48146 holds the mockup of the whole new lock (the maintainer: "leave
the mockup there"); its original body: mockups/lockstepper/review-48146-original.md.

Waits for the maintainer: nothing open from this session.

## Hand-over, 2026-10-13 ~01:45 (the maintainer clears the session)

- Done tonight: session start 28 s → 8 s (v1.161.2); a teammate's conversation comment shows (v1.161.1); runners run.
- Queued, main: ticket colours (C), PR number first (C), Settings GitHub tab + save keeps it open, new installs on
  Claude Code's own model, the Usage tab (L, 2 parts, specs/usage-tab.md, mockups/usage-tab; "not priority": place 7).
- Queued, bugs: #196's comment read once after the update, word labels in the criteria fold, tests/looks redraw, a pass
  at the plan's limit ends and lifts its lock, the "?" help after a relaunch.
- Queued, tools (work.md): Errors card follows a dropped bug, pause time in tenths, long notes wrap, the board reads
  wrapped titles, the gate's room rule, the yellow pause line, the Runners card (NOW + SETTINGS, Pause/Stop on its
  title line), both times on the pause line. Titles in work.md must keep title and tag on one line (the board's parser).
- Open questions: memory open-questions.md (claim per story, the five parked picks, the flaky count).

## Hand-over, 2026-10-13 ~14:50

- Runners: all three wait for room (usage 30 points ahead, pause past 29); main build expected about 14:49 then later.
  Background watcher b51kgbdwo still watches queue.log and errors.log.
- Queued today (main queue): no description asks on others' PRs (place 2); rebase/retarget line to the PR's
  session (3); My tickets key column is the Jira link, the rest of a story's row folds (4); `pr-watch-ctl.sh switches`
  (6). On ship of `switches`, tell the trading ticket-workflow session (API-023-trading) to use it instead of reading
  config.json.
- Agreed with API-023-trading (memory github-side-split): PR Watch rebases, retargets, merges; the session fixes,
  pushes only after "push the fixes", runs post-replies, owns Jira. ticket-workflow §7 and §11 changed to match.
- Waits for the maintainer: trading #197 c14886 "not changed" reply (Opened API-4900) waits for their Post on the
  card, or their own word to the trading session. Parked tools item "A click on any dev board card's header folds
  the card" still needs a hand rebase.
- Open question to the maintainer: My tickets shows a new Jira ticket up to ~6 min late (Jira read every 300 s,
  tab re-reads the kept read every 60 s); queued "My tickets reads Jira at every check" (the maintainer: "just make it a part of check job").

## Hand-over, 2026-10-13 ~21:00 (pr-watch-dev, before /clear)

In flight:
- Move into pr-watch (memory tools-local-only): a background agent (a88a305496a165d19) does a trial in
  scratchpad/into-repo/ (clones only): pr-watch-tools -> pr-watch/dev with full history; ticket-board (head e9b50ec,
  cleaned by ticket-board-76) -> plugins/ticketboard with history; this Mac's paths derived from the clone; the 12
  work folders grouped under ~/Workspace/pr-watch-work/<short> ("yes group them"); memory -> dev/memory, cleaned, symlinked
  ("In the repo"); dev/setup.sh + README "Continue on another Mac"; tools lane builds in a pr-watch worktree, a
  dev/-only change never releases the app. It writes scratchpad/into-repo/cutover.sh, NOT run. When it reports: review,
  then run the cutover with the tools runner paused (the maintainer paused it 19:34 and agreed it stays paused until the
  move is done; then tell them to press Resume). Re-point ~/.claude/skills/ticketboard to plugins/ticketboard/ticketboard.
  Push only after showing the maintainer the result. Then tell ticket-board-76 where it works now.
- History is NOT rewritten: the git host is the company's own; the public copy is a later filtered export.

Done this session (2026-10-13 evening):
- Grooming applied (inbox + inbox/bugs, by the groom agent): 2 bugs dropped, 16 test bugs merged into groups, TDD +
  plan.md lines merged, 17 items rewritten to today's decisions (Auto-fix on by default, ⌘Return, one status comment
  from the first PR, ticket wins, Automation tab switches on by default).
- Tools: fold-by-header rebased by hand and merged (c2212ba, board 1.26.7, arrow on every card, folds.test.ts); old
  parked branch deleted (maintainer's yes). work.md queued: 1 flicker after a press (stale read; ticket-board-76 told),
  6 Card owns title + fold, folded = one line with a colored status, 7 one runner per Mac via a lock ref on origin.

Queued after that (21:15): PR Watch inbox/26-optional-plugins.item (L · feature: ticket-workflow one source + TEAM.md,
ticket board via the repo's marketplace, two Extras switches, "How it works ›" panel per skill
(mockups/skill-howto), the board's preview picture, docs page). Tools work.md 7: the daily docs sweep (memory
docs-follow-features). Waits for the maintainer: nothing; the move agent's report is next.

## Hand-over, 2026-10-13 ~22:00 (pr-watch-dev, after /clear at ~20:10)

Done by hand (the maintainer: "yes I want fast development"; memory build-small-tools-here): tools f96211d move-outs
first (groom rule flipped) + move-out builders run the tests of the code they move; ea51ee8 TDD in the build note;
b73ec0c S items skip the review; 10d8328 the tests job queues one item per failing test file (22 test bugs merged to
12 via inbox/bugs); 20d8e2e board read-across-a-press dropped (gate ▲▼ and Pause flicker; board 1.26.8; ticket-board-76
told); 002e713 Session button + a click on a runner's name in Sessions open runner/follow.py in Ghostty (board 1.27.0).
pr-watch: "Move-out: the map" queued first (built as 366a31ed); DECISIONS "Move-outs come first"; WORK.md Later: Rust
item with its stack (Tauri, Preact TSX, Vite, tsgo), Windows, public copy (tests on GitHub; drop old pictures).
The move agent's trial is done (scratchpad e6cf8865.../into-repo/cutover.sh, --check passed on 20d8e2e). Waiting for
the maintainer: run the cutover now? (it stops every runner after its item, the tests job too); add "trading"/"API-"
to tests/run.sh's word check? (my answer: no); the push after they see the result. The tools runner stays paused.
After the cutover: re-point create-mod, get-usage, ticket-workflow, the progress skill, ~/.claude/settings.json
extraKnownMarketplaces, known_marketplaces.json, two ~/.claude.json project entries, 25 live memory notes; then tell
ticket-board-76 where it works now; then the maintainer presses Resume.

## Hand-over, 2026-10-14 ~00:40 (pr-watch-dev, before /clear)

The move shipped (2026-10-13 22:55, pushed d5cbb490): tools in dev/, the ticket board in plugins/ticketboard (built
from pr-watch-dev sessions now: its CLAUDE.md), work folders in ~/Workspace/pr-watch-work/, memory a link to
dev/memory. The old ~/Workspace/pr-watch-tools, ~/Workspace/ticket-board, pr-watch-tools.wt and memory.before-move are
deleted on the maintainer's word. Skills, the progress skill and both marketplace entries re-pointed.
Built by hand since (each with its "work.md: … done" line): Released card lists board and tools changes with a
notification each (board 1.28.0); a release's notification names main's own commits only (1.27.3); Session opens one
Ghostty window by AppleScript (1.27.1); "pause here" on hover over a queue's number, a click places it, run-queue.sh
pause-at, runner/ts/pauseat.ts (1.29.1; the maintainer: "good job").
Live now: `run-queue.sh restart` pressed ~00:30 so the runners load the pause code after their items; the maintainer's
pause line in Bugs sits before the first test bug, so the bug runner builds "When you name another repo" and pauses.
Queued: dev/work.md 6 the tests job runs only what changed (nightly full, reruns 4 at a time), 7 tests leave no
process or temp folder; WORK.md "One server per test class for read-only page tests". Waiting for the maintainer:
nothing. Lesson: commit first, then `git fetch && git rebase origin/main`, never `pull --autostash` over edits (it
committed conflict markers once, fixed in 8a3e40ca).

## Hand-over, 2026-10-14 ~01:20 (pr-watch-dev, before the maintainer restarts the terminal)

Built by hand and pushed, each with its "work.md: … done" line (dev board 1.29.2 to 1.30.7): a build's "~N min" and
each queued item's time come from past builds of its size and kind (buildcosts.ts keeps each build's minutes); pause
here under the pointer is a row of its own before the item, none where a pause stands, the placed line shows
"✕ Remove pause" on its ‖ (no ×), its words a faded amber (palette warningLo) and the item's number ("stops before
25"); SETTINGS words whole or none; a pause here takes its items out of the forecast (turnLists); block bars by
GHOSTTY_RESOURCES_DIR, pictures only by TERM_PROGRAM.
Found: at 00:29:59 this session became a Claude Code background session (claude daemon, bg-spare): no TERM_PROGRAM
and, per the docs, no pictures there ever. `"disableAgentView": true` set in ~/.claude/settings.json on the
maintainer's yes; ← tested in a throwaway tmux session: it stays in the terminal. memory/terminals.md has it.
Answered: "ahead" falls about 14 points a day with no use; the queues' lines add all runners' builds in turn; with
the three pause-heres now, only the runner builds and stays under the gate, so no estimate lines (correct).
Lesson: two check.sh runs at once break the one-suite rule (load hit 160); edits under dev/devboard reload the live
board on each save, and a $ passed across an import breaks it for every session until fixed.
Waiting for the maintainer: nothing.
14. 16:17, usage line moved on the maintainer's "20 % for work days ... decide and apply": week 79 %, their use about
   10 % a work day, only the evening and Friday left before Mon 07:59, so 12 % kept and the runners resumed up to 88 %.
   Hourly cron b00f310e (this session only) pauses every runner at 87 % and ends Mon. The bug runner stays paused
   on the maintainer's own pause line (PAUSED-bugs, 01:06); the queue runner pauses by itself at item 22 (PAUSE-AT-queue).
15. 16:40, queued this session (all confirmed): inbox/bugs/01 one PR waiting shows no Next, "All seen" unless both
   lists are empty; inbox/49 Review now on Not reviewed cards (Comments only; changes DECISIONS); inbox/31 a GitHub
   drop under a minute shows nothing. The 16:30 drop was 37 s at lid open (GlobalProtect on unlock), not the backpack.
   Waiting for the maintainer: nothing.
16. 20:30, this session since the /clear (week 82 %, hourly 87 % cron b00f310e still on):
   - Usage analysis (6 weeks of logs): job work 37-46 % a full week, 7.6 % a work day, 15 % at most; PR Watch dev
     65-165 % (memory usage-conservative). The maintainer pays the plan themselves.
   - Queued, tools: "Builds may use" one dropdown (mockups/usage-onemode, C) and its "auto" choice pinned after it.
     App: plugins offer hook points + NEEDS (place 8), reviews split into reviews/reviewlock/reviewcard + sessions
     (pinned after it); spec section "Add-ons" in dev/specs/plugin-architecture.md (6b2350fc, pushed).
     App inbox, pinned first: 03 "In Progress when the session starts" (replaces item 26) and 04 "a story of yours
     makes its open subtasks yours: PR Watch assigns them in Jira, left open" (replaces 33; someone else's story is
     theirs unless its subtask is already in progress; in testing it stays yours; their subtasks shown marked; all by
     code, never a prompt).
   - In flight: a background agent hand-builds two fixes (inbox 01/02, moved to done): a ticket session posts what
     the maintainer's answer asks (skill + guard's Jira check), and a story's session may push its subtask's branch
     (subtask keys + a `more` grants file at launch). On its report: tell API-4664's session (SendMessage to
     uds:/tmp/cc-socks/58827.sock, pid 58827) that it shipped and how it gets the new guard (it was launched with
     keys ["API-4664"] and no `more`, so it needs a relaunch). Its work waits: local API-4814, one commit 8f86dcb on
     origin/main, pr-body.md for a draft into main, Jira comment draft rewritten for #95's merge (Jira part of the
     fix). #95 merged 15:54Z; the wrong remote branch API-4664-API-4814 was deleted by the maintainer.
   - Lesson (memory no-app-job-from-dev): a blocked PR Watch session means fix the app; never push or post for it,
     never re-ask the maintainer what they already told it.
   Settled at 20:45 ("yes write everything"): inbox/05 queued (no Build it with Build by itself on; amber and an
   Errors record past 10 min). A second background agent writes dev/specs/ticket-states.md (one ticket state machine:
   states, what moves each, Jira writes by code, a time limit per state, AI only for judgement on text, at most five
   "what you may have missed" points, open questions); it commits and pushes the spec only, queues nothing. On its
   report: show the maintainer the five points and the open questions, then queue what they confirm.
   Waiting for the maintainer: their review of dev/specs/ticket-states.md once it lands.
- 2026-10-15 21:44: week at 87 %; every runner paused (dev/run-queue.sh pause) at the maintainer's 88 % line (set 2026-10-15: 12 % kept for their Friday work).
- 2026-10-15 21:5x: only the tools runner runs (PAUSED-queue, -bugs, -tests set) until the plan/build split ships, then resume them. Local commit 07c651fb (board: emoji in a built title) waits to be pushed until the tools build in flight ships (a push now would park it).
- 2026-10-15 22:2x: agreed Haiku trial: once the plan/build split ships, bug runner build = Haiku high for one week (memory haiku-trial).

## 2026-10-15 22:3x, dev session state (before /clear)
- In flight: tools runner builds the plan/build split (Sonnet high, started 22:03; a shell watcher in the old session
  only). Feature runner builds "Settings › Model per review: Planning a ticket / Building a ticket" (Sonnet high,
  restarted 22:06); next in its queue is the subtasks item, set aside (its half-done work: branch
  stopped/dev-20261015-220625). The maintainer took away the pause-here and turned the pause line off: the feature
  runner goes on through the queue. Asked them (no answer yet): pause the feature runner after the subtasks item?
- Paused by lane: bug runner (its build of the pinned footer bug resumes at Resume), tests job.
- Unpushed local commits on main: 07c651fb (board: emoji in a built title drew a blank board), a182b360, f68934b7,
  0b5179e6, 715ce5d1 (dev/specs/model-effort-tree.md). Push once the split ships (a push now could park it; the clone
  takes no tools release while it has commits of its own): commit, fetch, rebase origin/main, push.
- When the split ships: bug runner build = Haiku high for a week (memory haiku-trial; add Anthropic's two paragraphs
  to its build prompt), resume the bug runner, check the 1-week comparison (memory plan-build-split-check).
- When the ticket rows ship: the maintainer's config planning Opus high, building Sonnet high (config.json
  auto_review.models; set today per the tree for every other kind).
- 22:4x: the maintainer placed a pause-here of their own in the feature queue; the question of pausing after the subtasks item is answered.
