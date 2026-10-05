1. Work from a Claude session opened in this folder (`cd ~/Workspace/pr-watch && claude`), never from a session in a
   service repo.
2. `git fetch && git log --oneline -5 origin/main` and `git worktree list`: a build in progress lives in the worktree
   `../pr-watch-dev` on a branch named after the item; `../pr-watch-test` is only for test runs.
3. Read `DECISIONS.md`, then **In progress** below, then take the first item of **Queue**.
4. The running app is `/Applications/PR Watch.app`, installed from the DMG and updated by its **Update** from
   releases. This checkout is for development only: never run `install.sh` here and never start its dashboard (its
   `config.json` is unused); the tests run in sandboxes. To deliver: push to `main`, cut a release
   (`bin/release.sh vX.Y.Z`), and the app offers it.
5. **Tools**, outside the repo (they name this Mac's paths): `~/Workspace/pr-watch-tools/`, each one in its README:
   the build workflow for one queue item (build, one Sonnet reviewer, fix), `ship.py` (an item's docs at push time),
   `shoot.py` (screenshots), `usage.py` (Claude usage in % of the 5-hour window and of the week), and `specs/` (the
   written-up specs of queued items).
6. **Usage:** a hook runs `usage.py --gate 15` before every build here: a build waits while the week's use is more
   than 15 points ahead of the calendar. Each shipped build says what it cost. Start a new session every 2 or 3 queue
   items (a long session rereads a big context at every reply); before ending one, **In progress** says exactly
   where things are.

## Hand-over, 2026-10-05 13:00 (the session that started 2026-10-05 10:28)

In flight:
- The runner runs (restarted 11:59 after the tidy-up below; watchdog on). Check with `/progress` or the dev board.
- Inbox, applied at the next build's start: `04-in-channel` (S · bug: a finding already in the channel says "in <name>
  since …", no Send), `05-rebase-comment` + `remove-rebase-comment.txt` (the rebase comment item moved up as S · bug;
  the maintainer saw the "Auto-rebase by pr-watch" footer on GitHub again), `39-connect-session` (M · feature, look
  accepted: specs/connect-session-accepted.png; its first step, the session-messaging test, needs the maintainer
  watching). Queued earlier today: "The review really joins its channel" (S · bug, from billing #72's unsent join),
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

Not here any more: the ticket board (the ticket-workflow skill as a mod) lives in `~/Workspace/ticket-board`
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
  maintainer added `Edit(~/Workspace/pr-watch-tools/**)` and `Bash(.../run-queue.sh:*)` to this repo's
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
  The rebase session's 70a5c86 (Review before the push without the two under it) was dropped; it is in ../pr-watch-fix.
- Runner (live since its 15:57 start; README "Flaky tests"): full suite and quick checks at TEST_JOBS=4 (the
  maintainer: "yes"; at 6 the load reached 70 and Chrome timed out); the rerun takes only the failed tests by name
  (their class when a setUpClass broke); queue_flakes: a test that fails in the full run and passes alone becomes an
  S · bug item through queue-add.py ("rewrite it or delete it" the second time); each full run's minutes go into
  queue.log. progress.py: counts only test runs in ../pr-watch-test; shows the week only.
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
