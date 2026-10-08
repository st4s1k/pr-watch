# Work tracking

The one place to pick up pr-watch development in a new session. It holds only the work in progress and the queue.
Why things are the way they are: `DECISIONS.md`. What shipped: `CHANGELOG.md` and `git log`.

## Resume here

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
   the build workflow for one queue item (build, one reviewer (Opus), fix), `ship.py` (an item's docs at push time),
   `shoot.py` (screenshots), `usage.py` (Claude usage in % of the 5-hour window and of the week), and `specs/` (the
   written-up specs of queued items).
6. **Usage:** a hook runs `usage.py --gate 15` before every build here: a build waits while the week's use is more
   than 15 % ahead of the calendar. Each shipped build says what it cost. Start a new session every 2 or 3 queue
   items (a long session rereads a big context at every reply); before ending one, **In progress** says exactly
   where things are.

## In progress

Next bug: The review's answer goes to the session that sent the reply.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **The review's answer goes to the session that sent the reply.** *(S · bug)* … #90 (2026-10-08): API-018-…
   replied on f7 with pr-watch-ctl.sh reply; the review's answer ("Not yet. 'A grading job claims all its bets
   before any wallet call' is wrong past 100 bets ...", talk.json …#90, 12:25:20Z, "to": "you") went to
   API-013-…, the told session, which ignores #90, so API-018 never got it. API-013-… reported six
   PR Watch senders brought it #90 messages that day. Fix: bin/threadreply.py records the replying session on the
   message (its process: the ~/.claude/sessions/<pid>.json of an ancestor, its session id); the review's answer to
   that message (bin/threadcarry.py) goes to that session; the card names it under the reply instead of the told
   session's name. No sender known: as today. Tests: a reply from session B while A is told: the answer goes to B,
   and the card shows B under the reply.
   Pinned: first (the maintainer, 2026-10-08: "prioritize them in the queue": it unblocks the automatic flow).
   Confirmed: "yes" (2026-10-08, to: the review's answer goes back to the session that sent the reply).
2. **A review's window never closes while it owes your session an answer; one that closed anyway is reopened.**
   *(S · bug)* The maintainer (2026-10-08), on … #90's card: "I see yellow and red, and I don't see anybody
   fixing it", then "yes". What happened (actions.log, talk.json, …#90): at 09:33Z your session answered f1
   ("Agreed, fixed locally and staged ..."), typed into the review's window; at 09:34Z the description was edited and a
   title-and-description pass started in that same window and ended at 09:39Z without answering f1; at 10:09Z the
   window closed ("its 30 min open for questions are over", bin/sessionend.py) with f1's answer still owed. The card
   then said "waiting for the review's answer since 12:33 · the review's session ended: your session's next message
   opens it again", while your session waited for the review: nobody moved for over 2 h, Auto-push never pushed the
   staged fix, and f5 (the description) stayed false until that push. Fix: a review window with an answer owed (a
   message of your session it has not answered, talk.json) does not close at its stay_open_minutes; a pass that
   starts in a window with an answer owed answers it first (or the answer is carried to the next pass's start
   lines); a window that ended with an answer owed (Claude Code quit, the Mac slept) is reopened by PR Watch at the
   next check with the owed messages, never left for your session's next message. Tests: a window with an answer
   owed stays past stay_open_minutes and closes once answered; a description pass started with one owed lists it in
   its start lines; an ended window with one owed is reopened at the next check with that message.
   Pinned: first (the maintainer, 2026-10-08: "prioritize them in the queue": it unblocks the automatic flow).
   Confirmed: "yes" (2026-10-08, to: a review window never closes while it owes an answer; one that closed anyway is
   reopened by PR Watch).
3. **PR Watch still reaches your session after you rename it.** *(S · bug)* Found by the pr-watch-dev session
   (2026-10-08): … PR 74's three fixes were staged and checked by the review, but your session was never
   told to push them. PR Watch sent its message to "API-018", the name kept in ticketsessions.json, and Claude Code
   refused it: "no session is named exactly "API-018". The only near match is "API-018-…"". Fix: find the
   session by what a rename does not change (its session id and pid in ticketsessions.json, matched against the live
   session list), send to its current name, and store that name. A message that still fails shows on the card ("your
   session was not reached") and is sent again at the next look, never dropped. Tests: a renamed session gets the
   message and its new name is stored; a session that is gone shows on the card.
   The card (the maintainer's screenshot, 2026-10-08) shows three more faults of the same cause. API-018 was renamed
   API-018-…, with the same session id 48900aab. (1) The telling line prints Claude Code's refusal word for
   word (the session id, the folder path); it should say "API-018 was renamed or closed, so it was not told. Pick
   its session below." (2) "Tell API-018 again" sends to the old name and fails the same way; it should send by the
   session id, under the current name. (3) "Tell another session…" lists every … session except
   API-018-…, because it has the told session's id; the renamed session should be listed first, marked as
   the same session. Tests: each of the three. Cause, seen on this Mac (Errors record 85c0f18e4378, 2026-10-07 23:27): two running processes carry that session id in ~/.claude/sessions: 9951.json (the old process, still named "API-018", the pid ticketsessions.json keeps) and 37733.json (the session resumed 2026-10-07 00:02Z, renamed at 15:33Z). ticketsession.chosen() builds `running = {one["session"]: one ...}` from presence.sessions(), so the row read last wins, and "9951.json" sorts after "37733.json": the stale one. Matching by the kept pid picks the stale process too: keep one row per session id, the one updated last (updatedAt, else the later procStart), in presence.sessions(). Test: two files with one id, the older named A, the newer named B: one row, named B, with the newer pid.
   Pinned: first (the maintainer, 2026-10-08: "prioritize them in the queue": it unblocks the automatic flow).
4. **Telling takes the session's name from its newest process.** *(S · bug)* The maintainer (2026-10-08), on #73's
   telling line: "Telling API-018 · API-3339 · told 11:47 · not sent: no session is named exactly "API-018". The
   closest is "API-018-… [2bd312]" …". Cause: two running processes carried session 48900aab:
   ~/.claude/sessions/9951.json (a leftover Claude Code 2.1.291 from 2026-10-06, written 2026-10-07 03:01, name
   "API-018") and 37733.json (the live one, name "API-018-…"); pr-watch took the old one's name and the
   messenger found no row of that name. Where: bin/presence.py sessions() keeps every running file, so one id gives
   two rows; bin/ticketsession.py and bin/devtell.py take one of them. Fix: one row per session id, from the newest
   process (procStart, else updatedAt); the told record's name follows a rename. Not item "Telling fails when two
   sessions share the ticket session's name" (two ids, one name): this is one id, two names. Test: two files with one
   session id, names API-018 (older start) and API-018-… (newer): sessions() gives one row, the newer, and
   the messenger is asked for "API-018-…".
   Pinned: first (the maintainer, 2026-10-08: "prioritize them in the queue": it unblocks the automatic flow).
   Confirmed: "yes, queue all three" (2026-10-08, to: take the newest process's name).
5. **Stop telling holds: after Stop telling, nothing more goes to that session.** *(S · bug)* … #90, actions.log
   2026-10-08: 12:23:21Z "told API-013-… (stopped telling)", then 12:23:54Z "told API-013-… (f1, f7)"
   and 12:25:33Z the review's f7 answer; tell.json …#90 no longer has "stopped". API-013-… reported
   the two messages after the stop. Find what cleared the stop (a Send all to my session press, threadcarry, Auto-fix's
   tell) and make every send path honour it: after Stop telling nothing about the PR goes to that session until you
   pick a session again (Tell another session… or Tell X again); a Send press while stopped asks which session.
   Tests: after a stop, a new review result, a review answer and Auto-fix's tell send nothing; a Send press while
   stopped never reaches the stopped session.
   Pinned: first (the maintainer, 2026-10-08: "prioritize them in the queue": it unblocks the automatic flow).
   Confirmed: "yes" (2026-10-08, to: Stop telling holds).
6. **A red required check on your PR is yours to fix: the failing-check pass says what to fix, never "not this PR, re-run", and looks again at each new failure.**
   *(S · bug)* The maintainer (2026-10-08), on … #89 ("Flaky, not this PR: re-run the job, no code change
   needed in this PR", while run 405680 went red on attempts 1, 2 and 3; attempt 3 on another test,
   TenantClosureConsumerIntegrationTest, 4 errors at setup): "you say not this PR, check the ticket workflow about how
   we treat failing tests that are not ours", then the rule, now in the ticket-workflow skill §10: "A red required
   check is ours to fix, even when another PR broke it ... Never only re-run and wait. A test is flaky only when the
   same commit went red, then green." Fix, for your own PRs (others' PRs keep today's verdicts): bin/checkpass.py's
   PROMPT says the check is yours to fix whoever broke it, and its verdict names the fix (in this PR, or its own small
   PR to rebase on), never "not this PR" or "re-run" alone; "flaky" only with red then green on one commit (as the
   queued "slower since <commit>" item, kept). A new failing attempt or another failing test on the same head queues a
   new pass (bin/checkpass.py keys passes by head and check today). The card's line under the check drops "the choice
   is yours" for your PRs. Tests: your PR's prompt carries the rule; a third red attempt with a new failing test on the
   same head queues a new pass; no verdict of your PR says "re-run" without a fix.
   Pinned: right after "Stop telling holds: after Stop telling, nothing more goes to that session."
   Confirmed: "the last one with the red required check" (2026-10-08, to: a red required check is ours to fix, even
   when another PR broke it).
7. **test_pages.Pages.test_review_now_on_several_cards_at_once fails on v1.98.0.** *(S · bug)* Found by the tests job, the full suite on release v1.98.0 (2026-10-07 06:11), and it fails alone too. First error: AssertionError: {'209': 'api #209 is 2nd in the queue: it starts at the fi[75 chars]und'} != {'…. Alone: `tests/run.sh test_pages.Pages.test_review_now_on_several_cards_at_once`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

8. **self-start cuts each earlier finding at 160 characters with no mark of the cut.** The earlier findings list self-start prints ends a finding's problem mid-sentence, so the session reads half a finding and thinks it whole. *(S · bug)* Reported by the review session of trading PR 190 (2026-10-07 12:32, https://github.….com/…-…/…-trading/pull/190): `self-start --text` printed f1 ending at "so a reviewer", and the rest had to be read from 190.json. Where: `finding_line` in bin/selfstart.py calls `prwatch.one_line(problem, 160)`, and `one_line` (bin/core/log.py) slices with no "…"; the same list prints for every self-start, not only `--text`. Print the whole problem, or mark the cut and say where the full text is.

9. **A pass that leaves out an earlier finding marked not relevant counts it as fixed, so it comes back as new.** self-end moves every earlier finding the pass does not name into "fixed", whatever its mark, so a finding you marked Not relevant drops off the record and the next pass raises it again. *(S · bug)* Reported twice by the review session of trading PR 190 (2026-10-07, https://github.….com/…-…/…-trading/pull/190): at 12:43 self-end printed "1 fixed since f36a526" though 190.new.json had "fixed": [] and kept only f2; the other earlier finding, f3 (the title, marked not relevant), landed in 190.json's "fixed" (record 1c1bb68338ef). At 12:34: self-start --text did not list the title finding an earlier pass had marked not relevant, so the pass raised it a third time as f3 (record a90e329237d3). Same cause: the 2026-10-06 text passes at 13:55 and 17:52 left out f1 (the title, not relevant), as self-start's "one marked not relevant or left as is was left on purpose: never raise it as a new finding" invites, and self-end said "2 fixed". Where: merge() in bin/selfreview.py, `fixed = [... for key, item in earlier.items() if key not in kept]`, ignores the mark and the draft's own "fixed" list (the docstring "An earlier finding the pass does not name again ... counts as fixed"). It breaks the settled rule that a finding marked Done or Not relevant is never raised again (DECISIONS.md). Fix: an earlier finding marked not relevant or left as is that the pass does not name stays in "findings" with its mark and is not counted as fixed. Tests: merge() with such a finding left out keeps it with its mark and an empty "fixed"; the next self-start (and --text) lists it.

10. **A background review's gh call with a quoted --jq ".comments[-1].body" is refused though gh is on its list.** Claude Code refused one gh read in a background review, so the session went without it. *(S · bug)* Errors record 36c6c395b094 (2026-10-07 12:42, background reviews): "Background review of … #84: a step was refused: gh pr view 84 --repo …-…/…-svc-… --json comments --jq ".comments[-1].body"" (https://github.….com/…-…/…-svc-…/pull/84). The call had its " — to <why>" description; Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode" (transcript: ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-84/fd72412c-….jsonl). It is the only refused one of 56 gh calls with --jq in review sessions since 2026-10-06; others with brackets ran (--jq '.[] | [.id, ...]', --jq "[.run_attempt, ...]"), so the new thing is likely "[-1]" inside double quotes. Where: allowed_tools() in bin/background.py (Bash(gh *)) and the launch flags; the earlier fix "Background reviews' git and gh steps are refused though git and gh are on their list." covered other spellings. Find the rule Claude Code applies to this spelling (a short headless test in dontAsk mode with the same --allowedTools) and fix the list or flags so it runs. Test: allowed_tools() covers it; no Errors record for it.

11. **A background review's ls of the review record folder is refused, though it may read and write there.** Claude Code refused a plain `ls` of the self-review folder, so the session went without the list of earlier review files. *(S · bug)* Errors record e09e71c646f3 (2026-10-07 13:13, background reviews): "Background review of … #73: a step was refused: ls /Users/…/Workspace/tickets/.pr-watch/self-review/…" (https://github.….com/…-…/…-svc-…/pull/73). The call had its " — to <why>" description ("List earlier review files — to find the earlier findings in full"); Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode" (transcript: ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-73/bfa7bfca-….jsonl, cwd the pass checkout). The session looked for the full text because of "self-start cuts each earlier finding at 160 characters with no mark of the cut."; that fix removes this reason, not the gap. Where: allowed_tools() in bin/background.py has Edit on tickets_dir and Read, but no Bash read (ls) there, and the record folder is outside the session's folder, so Claude Code's own read-only allowance does not cover it. Fix: let a review list the record folder (an --add-dir for tickets_dir's self-review folder, or Bash(ls <record folder>/*) in its spellings), writes stay as they are. Test: allowed_tools() or the launch flags cover `ls <tickets_dir>/.pr-watch/self-review/<repo>`; no Errors record for it.

12. **A ticket's session is never one named for another story.** *(S · bug)* Seen 2026-10-07: … #73 (API-3895,
    story API-3339, labelled API-018 in its WORK.md title) was tied at 02:59Z to the session named API-013 (story
    API-3334), "the first on it, seen for … #73", because that session sat in the … folder while
    #73's branch was checked out; Auto-fix then told API-013 Roman's four comments, and the maintainer looked for them
    in API-018: "isn't this API-018?", "seems like they were sent to API-013", then "ok" to this fix. Choosing a
    ticket's session (ticketsessions.json): a session whose name is another story's label or key (a label from a
    ticket folder's WORK.md title, "API-013"; a key, "API-3334") is never chosen; one named with this story's label,
    its key or the PR's own key (API-018, API-3339, API-3895) wins over "the first on it"; with none, Auto-fix starts
    one named with the label (API-018). A tie already made to a session named for another story is dropped at the
    next send and chosen again. Tests: two sessions on the branch, API-013 and API-018: API-018 is told; only API-013
    there: nothing is sent to it, Auto-fix starts API-018; a saved tie to API-013 for API-3339 is replaced.

13. **Telling fails when two sessions share the ticket session's name.** The messenger is told to pick between rows of one name by their folder, which ListAgents does not show, so it gives up though pr-watch gave it the session id. *(S · bug)* Errors record 4bb229f4defd (2026-10-07 13:38, my PRs): "… #73: pr-watch could not tell API-013: ListAgents shows two sessions named API-013 ([a5942f], started 15h ago, and [b8056f], renamed from API-3334 4m ago), but it doesn't show their folders, so I couldn't tell which one is in /Users/…/Workspace/…-svc-…." (no link). Two sessions of one name happen as a matter of course: the maintainer renamed a session to its story's label while another had it. Where: PROMPT in bin/devtell.py ("if ListAgents shows several rows with that name, take the one in that folder, with its [ref]"); the prompt already carries the session id. Fix: match the row by the session id (find what ListAgents' [ref] is, e.g. the id's start, and say so in the prompt), the folder only as a last resort; still none: FAILED as now. Test: the prompt names the way to pick by session id; two rows named API-013 with refs from two ids: the one whose ref matches the id is told. That #73 (story API-018) went to API-013 at all is "A ticket's session is never one named for another story." (inbox), not this item.

14. **A pass's own folder is made at the commit its clone was cloned at, not at the PR's head, so Read and Grep show old files.** Every pass worktree starts at the commit pr-watch's clone had when it was cloned, which the fetch never moves, so a review that reads files in its folder reads code weeks older than the PR. *(S · bug)* Errors record 5ab320190780 (2026-10-07 14:32, reported by the session pr-watch-…-74): "… PR 74: Text pass on … 74: the pass checkout .passes/…-74 is at b137ffa (old main), not the PR head 3e9589c, so Grep and Read in it show old files" (https://github.….com/…-…/…-svc-…/pull/74). Seen on this Mac: the clone checkouts/… sits at b137ffa (main of 2026-09-25) while origin/main is c79a1ae (2026-10-07), and all three pass folders (.passes/…-74, -85, -86) are at b137ffa. Where: own_copy() in bin/background.py runs `git worktree add --detach <path> HEAD` in the clone; checkout() only fetches (it "never touches the files"), so the clone's HEAD stays at its clone-time main. Only checks-start (bin/checkpass.py) fetches refs/pull/<n>/head and checks the head out; start-pass and self-start (also --text and --recheck) do not, and nothing tells the session its folder's files are not the PR's. Fix: make the pass's worktree at the PR's head (fetch +refs/pull/<n>/head first, as checkpass does), falling back to origin/main and saying so in the start lines when the head cannot be fetched; a repos[].folder stays untouched. Test: own_copy() for a PR whose clone sits at an old commit gives a folder at the PR's head; with the head unfetchable, at origin/main and the start lines say the files are not the PR's.
15. **A failing-checks pass may not read its own PR with gh pr view, and the refusal is filed as a background review's.** The checks pass's list has no gh read of the PR, so it went without the PR's base, head and check states, and Errors calls it a background review's gap. *(S · bug)* Errors record ba2a983b4384 (2026-10-07 14:21, background reviews): "Background review of … #74: a step was refused: gh pr view 74 --repo …-…/…-svc-… --json baseRefName,headRefName,headRefOid,mergeStateStatus,statusCheckRollup" (https://github.….com/…-…/…-svc-…/pull/74). The session was not a review: it was the "Investigate the failing checks" pass (session 60251dda-5317-444a-8fb0-01dc06f39e3d, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-74/60251dda-5317-444a-8fb0-01dc06f39e3d.jsonl). The only red check was stale-main; the session wanted the PR's base and head "to see which branch the stale check looked up and whether it was deleted". The call had its " — to <why>" description; Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode". It got there by git log instead and wrote a right verdict (old base branch feature/API-3895 deleted; close and reopen). A review session on the same PR ran a gh pr view --json a minute earlier without trouble (its list has Bash(gh *)). Where: allowed_tools() in bin/checkpass.py (only its commands, Bash(gh run view * --log-failed), Read, Grep, Glob, writes in its own folder): add the exact read it needs, per DECISIONS "A background session's allowed list stays tight" (e.g. Bash(gh pr view * --json *), or a checks-pr command that prints base, head, merge state and checks); and refused() in bin/background.py, which writes every pass kind's refusal as "Background review of …" with REFUSED_HINT about the review's list: name the pass kind (failing checks, conflicts, short pass) and its list. Test: checkpass.allowed_tools() covers `gh pr view <n> --repo <owner/repo> --json <fields>`; a refusal in a checks pass is filed as the checks pass's.

16. **A failing-checks pass may not list a workflow's runs, see a run's summary or read git log in its folder.** The checks pass's list has only its commands and gh run view --log-failed, so four plain reads were refused and it went without them. *(S · bug)* Errors records e23934bb3e7f, e0b7fddc7546, a7c7555fc14a, 05952d71e156 (2026-10-07 15:10, filed as "Background review of … #86", https://github.….com/…-…/…-svc-…/pull/86). The session was the "Investigate the failing checks" pass (session 5e77bb30-1d71-4ad7-b79c-067cdac9ff60, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-86/5e77bb30-1d71-4ad7-b79c-067cdac9ff60.jsonl). Refused, each with its " — to <why>": `gh run view 405077 --repo <owner/repo>` (main's last Code Quality run, to see if it resolved the same checkstyle action); `gh run list --repo <owner/repo> --workflow code-quality.yml --limit 15` and the same for pr-size-labeler.yml (to see if the action fails on other PRs too, and if it ever passes); `git -C <its own pass folder> log --oneline -8 origin/main -- .github/workflows/code-quality.yml .github/workflows/pr-size-labeler.yml` (did main change the workflows since the PR branched). Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode". Where: allowed_tools() in bin/checkpass.py; its prompt (no "no git -C" line, unlike the review's). Per DECISIONS "A background session's allowed list stays tight": a plain pr-watch command (e.g. checks-runs <workflow> printing its last runs on all branches, and main's workflow-file history in checks-start) or the exact read spellings (Bash(gh run view <n> --repo *), Bash(gh run list --repo * --workflow *)), and git in its own folder without -C said in the prompt. The label "Background review of" is "A failing-checks pass may not read its own PR with gh pr view, and the refusal is filed as a background review's.", not this item. Test: checkpass.allowed_tools() or its commands cover each of the four reads; no Errors record for them.

17. **merged.test_merged.Merged.test_a_branch_another_open_pr_is_on_or_a_fork_s_is_never_deleted fails on v1.107.1.** *(S · bug)* Found by the tests job, the full suite on release v1.107.1 (2026-10-07 18:33), and it fails alone too. First error: TypeError: keywords must be strings. Alone: `tests/run.sh merged.test_merged.Merged.test_a_branch_another_open_pr_is_on_or_a_fork_s_is_never_deleted`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

18. **merged.test_merged.Merged.test_a_branch_deleted_elsewhere_meanwhile_reads_as_deleted fails on v1.107.1.** *(S · bug)* Found by the tests job, the full suite on release v1.107.1 (2026-10-07 18:33), and it fails alone too. First error: TypeError: keywords must be strings. Alone: `tests/run.sh merged.test_merged.Merged.test_a_branch_deleted_elsewhere_meanwhile_reads_as_deleted`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

19. **merged.test_merged.Merged.test_a_refusal_is_one_line_on_the_card_and_one_errors_record fails on v1.107.1.** *(S · bug)* Found by the tests job, the full suite on release v1.107.1 (2026-10-07 18:33), and it fails alone too. First error: TypeError: keywords must be strings. Alone: `tests/run.sh merged.test_merged.Merged.test_a_refusal_is_one_line_on_the_card_and_one_errors_record`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

20. **merged.test_merged.Merged.test_delete_makes_one_delete_call_to_that_ref_and_the_card_says_branch_deleted fails on v1.107.1.** *(S · bug)* Found by the tests job, the full suite on release v1.107.1 (2026-10-07 18:33), and it fails alone too. First error: TypeError: keywords must be strings. Alone: `tests/run.sh merged.test_merged.Merged.test_delete_makes_one_delete_call_to_that_ref_and_the_card_says_branch_deleted`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

21. **test_architecture.Ratchet.test_the_dashboard_loads_no_more_code_than_before fails on v1.107.1.** *(S · bug)* Found by the tests job, the full suite on release v1.107.1 (2026-10-07 18:33), and it fails alone too. First error: AssertionError: 686197 not less than or equal to 685886 : the page's always-l…. Alone: `tests/run.sh test_architecture.Ratchet.test_the_dashboard_loads_no_more_code_than_before`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

22. **test_components.Components.test_a_teammates_comment_shows_your_sessions_word_its_reply_with_post_and_counts_in_the_result fails on v1.107.1.** *(S · bug)* Found by the tests job, the full suite on release v1.107.1 (2026-10-07 18:33), and it fails alone too. First error: AssertionError: Lists differ: […. Alone: `tests/run.sh test_components.Components.test_a_teammates_comment_shows_your_sessions_word_its_reply_with_post_and_counts_in_the_result`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

23. **test_docs.Docs.test_each_page_says_what_it_covers_and_links_back_to_the_readme fails on v1.107.1.** *(S · bug)* Found by the tests job, the full suite on release v1.107.1 (2026-10-07 18:33), and it fails alone too. First error: AssertionError: '](../../../README.md)' not found in '# Logs\n\nThe full r…. Alone: `tests/run.sh test_docs.Docs.test_each_page_says_what_it_covers_and_links_back_to_the_readme`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

24. **test_app.Unbuilt.test_nothing_it_runs_writes_into_the_app fails on v1.108.0.** *(S · bug)* Found by the tests job, the full suite on release v1.108.0 (2026-10-08 02:53), and it fails alone too. First error: AssertionError: Lists differ: ['/private/var/folders/8n/6580jfnn489d6hxh[178 chars]ket'] != []. Alone: `tests/run.sh test_app.Unbuilt.test_nothing_it_runs_writes_into_the_app`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
25. **test_components.Components.test_a_working_hours_time_steps_its_hour_or_its_minutes_with_the_arrows fails on v1.108.0.** *(S · bug)* Found by the tests job, the full suite on release v1.108.0 (2026-10-08 02:53), and it fails alone too. First error: browser.BrowserError: TypeError: Cannot read properti…. Alone: `tests/run.sh test_components.Components.test_a_working_hours_time_steps_its_hour_or_its_minutes_with_the_arrows`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
26. **test_docs.Docs.test_every_link_lands_on_a_page_a_picture_or_a_heading_that_exists fails on v1.108.0.** *(S · bug)* Found by the tests job, the full suite on release v1.108.0 (2026-10-08 02:53), and it fails alone too. First error: AssertionError: 'the-controls-row' not found in {'notifications', 'on-t…. Alone: `tests/run.sh test_docs.Docs.test_every_link_lands_on_a_page_a_picture_or_a_heading_that_exists`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
27. **test_kit.TheAppsHost.test_the_errors_feature_is_plugged_in fails on v1.108.0.** *(S · bug)* Found by the tests job, the full suite on release v1.108.0 (2026-10-08 02:53), and it fails alone too. First error: AssertionError: {'err[22 chars]minutes': 30}, 'auto_merge': {'on': False, 'method': 'squash'}}…. Alone: `tests/run.sh test_kit.TheAppsHost.test_the_errors_feature_is_plugged_in`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
28. **test_native.Served.test_the_hand_is_for_links_only fails on v1.108.0.** *(S · bug)* Found by the tests job, the full suite on release v1.108.0 (2026-10-08 02:53), and it fails alone too. First error: AssertionError: Lists differ: ['.mergedlist details.molder > summary { l[100 chars]; }'] != []. Alone: `tests/run.sh test_native.Served.test_the_hand_is_for_links_only`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
29. **test_pages.Pages.test_the_pills_menu_by_keyboard_closes_and_stays_on_a_phone fails on v1.108.0.** *(S · bug)* Found by the tests job, the full suite on release v1.108.0 (2026-10-08 02:53), and it fails alone too. First error: AssertionError: 345 != 320 : nothing scrolls sideways. Alone: `tests/run.sh test_pages.Pages.test_the_pills_menu_by_keyboard_closes_and_stays_on_a_phone`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
30. **When a lower PR of yours merges, PR Watch moves the PR above it onto main and its note says "merged".**
    *(S · bug)* The maintainer (2026-10-08): "maybe PR watch should learn a thing or two from ticket workflow", then
    "queue 123". API-4273 / #153, 2026-10-06: PR Watch rebased #153 onto the new main but left its base on the deleted
    `feature/API-4272`; GitHub Enterprise deletes a merged branch but does not move the PR stacked on it, so #153 kept
    the deleted base, showed its old head and DIRTY after the push, and got no CI. Its note said "#152 was rebased on
    main". Fix: when the base branch of a PR of yours merged, PR Watch runs `gh pr edit <n> --base <default branch>`
    before the rebase, and the note says "#152 merged; rebased on main `20b8045`. This PR's diff is unchanged." A
    rebase onto a parent that only moved says "Rebased on #73 `6a8e0a4`, which is now on main `20b8045`. This PR's diff
    is unchanged." "Rebased" only when the base really moved. Tests: a merged parent retargets, then rebases; each
    note's words.
    Confirmed: "queue 123" (2026-10-08).
31. **A failing-checks pass may not save a whole failed log to a file or put --repo after --log-failed.** The pass's one log read, Bash(gh run view * --log-failed), matches only when --log-failed ends the command, so a session that adds --repo after it or saves the log with > is refused and goes without the whole log. *(S · bug)* Errors record 02ca1e071d3e (2026-10-08 08:34, filed as "Background review of … #74", https://github.….com/…-…/…-svc-…/pull/74): "a step was refused: gh run view 405552 --log-failed --repo …-…/…-svc-… > /private/tmp/claude-…/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-74/c0a5553a-…/scratchpad/pr-405552.log". The session was the "Investigate the failing checks" pass (session c0a5553a-85da-4b4a-9295-19ad920b624c, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-74/c0a5553a-85da-4b4a-9295-19ad920b624c.jsonl). The call had its " — to <why>" description ("Save the PR run's failed log to scratchpad — to see the test order and the NFR timings"); Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode". It had used checks-log for main's run 404991 fine. Where: allowed_tools() in bin/checkpass.py ("Bash(gh run view * --log-failed)") and PROMPT there ("a whole failed log: gh run view <run> --log-failed as written"; it says no ;, &&, |, $(...) but not no > and no --repo). A whole log is long, so wanting it in a file to Grep is natural. Fix, per DECISIONS "A background session's allowed list stays tight": a checks-log option that writes the whole failed log to a file in the pass's own folder and prints its path (Read and Grep then work on it), or the prompt saying exactly "gh run view <run> --log-failed, nothing after it, no > (the folder's repo is used)". The same session's gh run list --workflow refusal (record b40c1c533ed2) is "A failing-checks pass may not list a workflow's runs, see a run's summary or read git log in its folder."; the "Background review of" label is "A failing-checks pass may not read its own PR with gh pr view, and the refusal is filed as a background review's."; neither is this item. Test: the checks pass's list or commands give a whole failed log in a file it can Grep; the prompt names the one spelling; no Errors record for it.
32. **The theme menu and Settings' Mode match their accepted look.** *(S · bug)* The maintainer (2026-10-08), on v1.112.0's
    menu next to `specs/themepick-accepted.png`: "there's clearly a difference". Built to the mockups' own CSS
    (`~/Workspace/pr-watch-tools/mockups/themepick/extra.css` .row2 .sw2 .seg, `mockups/themesettings/extra.css` .seg):
    - The swatch is wide, 30×22 px, radius 6, its Light half beside its Dark half (one mode: one colour, same size);
    today .tsw is a 26 px square.
    - The modes are one joined group: dividers full height (border-left), the mode in force fills its whole segment
    edge to edge, no inner padding; today .tseg has 2 px inside, a lit rounded pill and short dividers (no pills).
    - Sizes as the mockups: menu buttons 12 px, padding 3px 9px, radius 7; title 13 px, hint 11.5 px; Settings' Mode
    12.5 px, padding 4px 12px.
    Where: dashboard/ui/thememenu/thememenu.css (.tsw, .tseg, .tm-tx), dashboard/ui/themetiles/. Test: in the gallery,
    the menu's swatch box is 30×22, the lit mode's box spans its segment, the dividers run the group's height.
    Screenshot next to the accepted png in every theme.
    Confirmed: "yes, queue all three" (2026-10-08, to: built to themepick-accepted.png and themesettings-accepted.png).
33. **The stage ring and its dot are one SVG; the glow is an SVG filter.** *(S · bug)* The maintainer (2026-10-08), on
    v1.113.0's Review ring: "offcenter again", then "how about instead of using two elements in ui, a dot and a circle,
    you make it one composed element?". Measured on their screenshot: the arcs sit about 0.5 CSS px right of the dot,
    though v1.106.5 (43452be) put the dot in its own SVG over the ring's and its test passed: the test compares
    getBoundingClientRect boxes, not drawn pixels; the dot's CSS drop-shadow likely puts it on its own layer, snapped
    apart from the ring. Fix: the dot is a circle in the ring's own SVG (dashboard/ui/stageline/stageline.js ring(),
    DOT goes), its glow an SVG filter in that SVG (feDropShadow or feGaussianBlur + feMerge, as today's 0 0 6px blue),
    no CSS filter. Test: one SVG in the ring, the dot's circle in it with the filter; in the app's WebKit (WKWebView,
    2x) at a whole, half and quarter pixel, the dot's drawn centre is the ring's (pixels, not boxes). Replaces
    test_components' test_the_rings_blue_dot_sits_in_its_exact_centre box check.
    Confirmed: "yes, queue all three" (2026-10-08, to: one composed SVG, the glow inside it).
34. **A failing check's pass says "slower since <commit>" when a timing test climbs, and main's runs show every attempt.**
    *(S · bug)* Reported by the ticket session of … #74 (2026-10-08), the maintainer: "yes". The pass on #74
    wrote "Verdict: Flaky ... re-run the job" for AmendmentNfrE2eTest (p99 5.09 s against 2 s), blamed a shared CI
    runner, said "Main's run on this PR's base (405537) is still queued" and suggested tagging the timing tests out of
    the required job. True: the logged p99 (`nfr_amendment p99_ms=`) climbed run after run since an earlier merged PR
    (about 850 ms before; 1465 to 3609 after; 3766 and 3098 on main 405537; 5090 on #74), so a re-run stays red; and
    405537 had failed twice (attempts 1 and 2) before the pass ran, its newest attempt queued. Where: bin/checkread.py's
    main's-runs line prints one run's `conclusion or status` (the newest attempt's), so two failures read "queued";
    PROMPT step 2 in bin/checkpass.py has no step for a timing test. Fix:
    - Main's runs: each attempt's result on its line ("failed, failed, attempt 3 queued"), never only the newest.
    - The prompt: "flaky" only when the same commit went red, then green; a timing test (a measured number against a
    limit): read the same number in main's earlier runs' logs (checks-log), and when it climbs across runs the
    verdict is "slower since <commit>" with the numbers (e.g. "850 → 5090 ms") and that commit, never "flaky,
    re-run"; never suggest moving a failing test out of the required job.
    Tests: a main run with attempts failure, failure, queued prints all three; the prompt carries the timing step and
    the red-then-green rule for flaky.
    Confirmed: "yes" (2026-10-08, to: "slower since <commit> (850 → 5090 ms)", flaky only red then green on one commit,
    every attempt of main's runs).
35. **The review cannot answer your session about a finding it has already recorded as fixed.** threadreply.py knows only the open findings, so when a pass moves a finding to "fixed" before the review answers your session's message about it, the answer is refused and never reaches your session. *(S · bug)* Errors record 5b60f76037cf (2026-10-08 10:02, reported by the review session pr-watch-…-89, https://github.….com/…-…/…-svc-…/pull/89): "threadreply.py … 89 f2 fails: 'no finding f2; its findings: none'. self-end recorded f1 and f2 as fixed, so the branch session's message about f2 cannot be answered and it gets no reply." What happened (talk.json, …#89): at 09:59:14 the private review at db9a13f gave f1 and f2 (both on the description); at 10:00:04 your session answered each ("Took it. Description edit, no push" on f1; "Already fixed before your read landed" on f2); at 10:01:36 a new pass at the same head recorded "0 new, 2 fixed" and moved both into 89.json's "fixed"; the review, reopened to answer the f2 message, ran `threadreply.py … 89 f2` and was refused. The fixed count was right (both were fixed in the description), so this is not "A pass that leaves out an earlier finding marked not relevant counts it as fixed, so it comes back as new.". Where: ids_of() in bin/threadreply.py builds `known` from the review's "findings" only, and reply()'s refusal lists only those; RULES in bin/threadreview.py tells the review to answer every finding with "{reply} {repo} {pr} <id>". Fix: ids_of() also knows the ids in the review's "fixed" (an answer about a fixed finding is still an answer), and the refusal names open and fixed ids. Comment ids (c<n>) and a message that names no id are "The review cannot answer your session about a teammate's comment fixed locally: threadreply.py takes only its own finding ids.", not this item. Test: reply() with an id that sits only in "fixed" (findings empty) keeps the message and returns 0; an id in neither still exits 1.
36. **test_app.Source.test_the_menu_bar_icon_says_shut_down_in_its_corner_and_greys_in_manual fails on v1.115.0.** *(S · bug)* Found by the tests job, the full suite on release v1.115.0 (2026-10-08 14:14), and it fails alone too. First error: AssertionError: 'let state = off ? "shut down" : nil' not found i…. Alone: `tests/run.sh test_app.Source.test_the_menu_bar_icon_says_shut_down_in_its_corner_and_greys_in_manual`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
37. **test_changed.Changed.test_a_features_file_runs_its_own_tests_its_older_module_those_that_import_it_and_the_guards fails on v1.115.0.** *(S · bug)* Found by the tests job, the full suite on release v1.115.0 (2026-10-08 14:14), and it fails alone too. First error: AssertionError: Lists differ: ['err[20 …. Alone: `tests/run.sh test_changed.Changed.test_a_features_file_runs_its_own_tests_its_older_module_those_that_import_it_and_the_guards`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
38. **test_decisions.FailureLog.test_once_then_every_30_min_then_recovered_once fails on v1.115.0.** *(S · bug)* Found by the tests job, the full suite on release v1.115.0 (2026-10-08 14:14), and it fails alone too. First error: AssertionError: Lists differ: ['202[76 chars]om', "2026-10-08T11:03:29Z paused:…. Alone: `tests/run.sh test_decisions.FailureLog.test_once_then_every_30_min_then_recovered_once`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
39. **The check for personal or company words fails on the writing-std skill.** *(S · bug)* Every full suite since v1.112.0 fails "no personal or company strings in tracked files" at skills/writing-std/SKILL.md:248: the rule on writing in a colleague's language lists "…" among its domain words, and that word is on the check's list. The tests job never queued it: each run had more than 8 failures and this one came after the first 8. Replace the company's domain words in that rule with neutral ones (an example that keeps the point: domain words stay as the team says them, never translated), and look for others the check would catch in skills/. The skill is also installed and edited by other sessions: change the installed copy the same way, or the next take-in brings the word back.
40. **A private pass may not list a repo's CI runs with gh run list, so it cannot check a description's claim about past runs.** The private review's list has gh run view but not gh run list, so a text pass was refused the read it needed to check "failed 3 of the 8 CI runs since #79". *(S · bug)* Errors record c21e1bcb0985 (2026-10-07 15:29, filed as "Background review of … #74", https://github.….com/…-…/…-svc-…/pull/74): "a step was refused: gh run list --repo <owner/repo> --limit 30 --json databaseId,headSha,headBranch,event,status,conclusion,createdAt,attempt". The session was the private text pass on your own PR ("Check the title and description of your own PR 74 … in private mode", session 399ac983-baa0-4d18-9c85-44613a3fd0a1, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-74/399ac983-baa0-4d18-9c85-44613a3fd0a1.jsonl). The call had its " — to <why>" description ("List recent CI runs — to check \"the test has failed 3 of the 8 CI runs since #79\""); Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode". The pass went on and recorded 0 findings, so that claim went unchecked. Where: allowed_tools() in bin/selfreview.py (gh pr view/diff/checks/list and Bash(gh run view *), no gh run list) and its prompt line "Only read-only GitHub commands are allowed (gh pr view, diff, checks and list, gh run view)". Per DECISIONS "A background session's allowed list stays tight": add the exact read, Bash(gh run list *), to the list and the prompt line. The "Background review of" label is item "A failing-checks pass may not read its own PR with gh pr view, and the refusal is filed as a background review's." (refused() in bin/background.py), not this one. Test: selfreview.allowed_tools() covers `gh run list --repo <owner/repo> --limit 30 --json <fields>`; no Errors record for it.

41. **The review cannot answer your session about a teammate's comment fixed locally: threadreply.py takes only its own finding ids.** When your session fixes a GitHub comment locally, pr-watch asks the review to read that work, but the review's one answer command refuses every id it has, so its "ready to push" never reaches your session. *(S · bug)* Errors record 4c59192c842e (2026-10-07 18:19, reported by the reopened review of trading PR 190, https://github.….com/…-…/…-trading/pull/190): "threadreply.py refuses every id when the PR's private review has no findings (all: 'no finding all; its findings: none'; f2, fixed: 'no finding f2'), so the review cannot send 'ready to push' to the branch session after localreview.py read of a staged fix for a GitHub comment". What happened (talk.json, trading#190): at 18:18:39 ask_review() in bin/teamcarry.py sent the review READ_IT, "fixed locally c14628, jordan-park's comment on GitHub at …KafkaTestHelper.java:299 (not one of your findings) … read the local work again before the push", with ids []; the review reopened, ran localreview.py read (record "local" at 18:18:46), and could not reply; at 18:19:07 Auto-push's offer (bin/fixpush/words.py OFFER) still went out, so the push was not blocked, only the review's own words were lost and an Errors record was raised. Where: ids_of() in bin/threadreply.py knows only the private review's "findings" ("all": open ones only, None when none), while RULES in bin/threadreview.py tells the review to answer with "{reply} {repo} {pr} <id>" and say "ready to push" with the reply. Fix: let threadreply.py take the comment's id (c<n>, the ids teamcarry tells) or reply with no id on a message that names none, and say in RULES how to answer a comment fixed locally. Test: reply() with a told comment id, and with the private review's findings empty, keeps the message and returns 0; an unknown id still exits 1.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **"What the review did" drops the rows that say only "ran a command".** *(S · behaviour)* The maintainer
   (2026-10-08), asked whether such a row's Why should be empty or "no reason given": "no command given, no reason
   given, then what's the informational value?", then "yes" to dropping them. A Bash call with no description and no
   known pattern (bin/reviewactions.py act(): `return "check", "ran a command"`) is left out of the reviewing card's
   table and of the lock's step table, the same as a refused call; every row with words stays, and a step left with
   no rows shows as it does today for an empty step. Since the why hook (background.py why_refusal) these come only
   from older passes and the hook's exempt commands. Tests: a pass with one undescribed command and one described:
   only the described row; a step of only undescribed commands: no table rows, no Why column.
   Confirmed: "yes" (2026-10-08, to: drop the "ran a command" rows; every row with words stays).
2. **A notification opens its PR's card in the app, not GitHub.** *(S · behaviour)* The maintainer (2026-10-08) picked
   it from the layouts investigation (~/Workspace/pr-watch-tools/specs/layouts.md, "Unanimous" 1), then "yes" to panel
   1 of the mockup `~/Workspace/pr-watch-tools/mockups/layouts-picked/layouts-picked.png`. Today a PR notification's click opens GitHub (background.py ~1540,
   prwatch.notify url=pr_url), which skips the app's verdict. Build: the click opens the dashboard at its PR
   (the hash route the page already reads, index.html ~788-801: tab + flashWanted), the card scrolled to, lit and open
   (what happened, verdict, open findings, Approve); "Open on GitHub" stays on the card, one click away. A notification
   with no PR (errors, update) keeps its own target. The app's click handler (app/PRWatch.swift
   userNotificationCenter didReceive) and the plain-notifier path both follow. Docs and the tour say it. Tests: a PR
   notification's target is the dashboard's PR route; the page on that route opens, lights and scrolls to that card;
   a notification for a PR no longer listed opens the dashboard on its tab with a "no longer open" line and the
   GitHub link.
   Confirmed: "yes" (2026-10-08, to: ~/Workspace/pr-watch-tools/mockups/layouts-picked/layouts-picked.png panel 1).
3. **Each rule answers one question, how these PRs are reviewed, and the switches are the lowest rule of their kind.**
   *(M · behaviour)* The maintainer (2026-10-08), on Settings' rules ("In ops, Auto review on" locked above "In ops,
   PRs by anyone are Not reviewed"): "which takes priority", "the rule groups are inverted, shouldn't it be
   consistent?", "how do I know the difference between autoreview off and ... are not reviewed", "you can see how it
   may be confusing", "and the locked rules will be at the bottom at lower priority?", then "ok" to the mockup
   `~/Workspace/pr-watch-tools/mockups/rules-defaults/rules-defaults.png` (variant A: the word is a plain select, as
   every rule word today; nothing expands). Today a switch that is on sets nothing (bin/prsettings.py matching() adds
   the switch layer only when off, "above that repo's rules"), so the list's top line loses, and Auto review and the
   review level read alike. Build:
   - One question per rule, four answers: Full review (PR Watch starts it by itself) · Comments only · Only when you
   ask (no automatic review; Review now runs a full review) · Not reviewed (never, not even Review now). "Only when
   you ask" replaces Auto review off; AUTO follows from the answer.
   - A repo's switch is that repo's default: its locked line at the bottom of Each repo ("In …, PRs get Full
   review" on, "In trading, PRs are reviewed only when you ask" off, "Repos switch on/off" on the right), below every
   rule you wrote; your rules on that repo win, on or off. The Automatic review switch and Settings › Reviews are one
   locked Everyone line, the very last ("PRs get Full review · approval manual · conflicts suggested").
   - A locked line that never decides says so in amber ("the rule above wins for every ops PR"); the Save check's other
   findings as today. Higher wins everywhere, as the list shows.
   - config: "only when you ask" is a review_level value; old configs read as before (a repo's auto_review false =
   its default "ask"; the global switch off = Everyone "ask"); rules keep their words.
   Changes settled rules (DECISIONS.md, rewrite with these words): "Settings resolve per repo and author" (the switch
   off no longer above that repo's rules) and "The rules are four groups" (the built-in rules at the bottom of their
   group). Docs, tour and the Rules help say the four answers. Tests: a repo off with a repo rule giving Full review:
   reviewed by itself; a repo on with Not reviewed: not reviewed and Review now refuses; Only when you ask: no
   automatic pass, Review now runs a full one; the locked lines sit last in their group; the amber note on a switch
   every PR of its repo overrides; an old config resolves as before except that pair.
   Confirmed: "ok" (2026-10-08, to: mockups/rules-defaults variant A, the switches as the lowest rule of their kind).
4. **Next: one PR at a time, from a Next button on the lit card.** *(M · feature)* The maintainer (2026-10-08) picked it
   from the layouts investigation (~/Workspace/pr-watch-tools/specs/layouts.md, "Unanimous" 2), then "yes" to panel 2
   of the mockup `~/Workspace/pr-watch-tools/mockups/layouts-picked/layouts-picked.png`. No new view: the same card, one at a time. Build: the lit card shows "<n> of <total> · then
   Your turn" and a Next › button beside its actions (Approve / Review now / Skip / Open on GitHub, as fits the
   card). The order: Ready for your approval, then Your turn, oldest first, counted when the round starts. Next or
   Skip moves the light to the next card (scrolled to, opened; the previous one closes); Skip leaves the PR as it is.
   After the last: a "Nothing left" frame, "<n> of <n>: <a> approved, <r> reviewed, <s> skipped. The skipped ones stay
   in Your turn.", and "Back to the list". A PR that leaves the list mid-round is passed over; one that arrives joins
   the end. Starts from the first card of Ready (or Your turn) by a Next on it, and from a notification's lit card.
   Docs and the tour say it. Tests: the order across both bands; Skip changes nothing on GitHub; the count line; the
   end frame's numbers; a PR merged mid-round is passed over.
   Confirmed: "yes" (2026-10-08, to: ~/Workspace/pr-watch-tools/mockups/layouts-picked/layouts-picked.png panel 2).
5. **One look across the app: each section one surface, PRs as rows, slim switches.** *(L · polish)* The maintainer
   (2026-10-08): "my PRs header should be a whole app style consistency redesign", then of two mockups "I'd go with A".
   Every page and panel takes the look of `~/Workspace/pr-watch-tools/mockups/redesign-rows/redesign-rows.png`: a
   section is one surface with its sentence-case heading inside; PRs are rows (title, a state mark with its words,
   the time), no coloured left bars; Reviewing now shows the current step large over one segmented bar; every switch
   is the slim one; tabs are words with an underline; My PRs gets its header with the four steps. Only the nine theme
   tokens differ per theme, every other shade a color-mix() of them. Same words and features; the menu-bar panel
   stays as accepted. Flat, no 3D (the maintainer: "3d is too oldschool"): no shadows, lifted cards or top lights. Replaces "PR Watch takes the dev board's look" (its flat parts kept, see the spec) and the held "My PRs' header looks like its mockup". Spec:
   `~/Workspace/pr-watch-tools/specs/applook-rows.md`.
   An opened My PRs row is part of it (the maintainer, 2026-10-08, on #90's card: "invisible spoilers, a lot of
   information, no structure", then "consolidate card structure with other UI work in the queue, make sure you're on
   the same page"): build it to `~/Workspace/pr-watch-tools/mockups/card-structure/card-structure.png` (look A's
   CSS plus its own, same folder): the closed row's state words say what it waits for and on whom; opened, one
   muted sentence, the session line with "Tell another session…", "Open N" one line per finding with its owner
   line (from "Review and dev sessions follow one protocol"), each fold a blue › with words saying what opens,
   nothing grey clickable, "Done" one line, one muted status line, then the PR's Auto-fix and Auto-push (slim
   switches), Review now, Copy all as prompt and ···. The five-step line shows only while a review runs, as
   Reviewing now's bar. No coloured left bar. Add it to specs/applook-rows.md point 9.
   Confirmed: "I'd go with A" (2026-10-08, to mockups/redesign-rows).
6. **Long bands fold to one-line rows by themselves.** *(M · feature)* The maintainer (2026-10-08) picked it from the
   layouts investigation (~/Workspace/pr-watch-tools/specs/layouts.md, "Unanimous" 3), then "yes" to panel 3 of the
   mockup `~/Workspace/pr-watch-tools/mockups/layouts-picked/layouts-picked.png` (right side). Builds on the one-look item (rows on one surface): after it ships. Build: Your turn and
   Ready for your approval keep their two-line rows. Reviewing, Author's turn and Quiet show one line per PR (title,
   repo #, state, time) when the band has many PRs or the window is narrow; a click opens the card. Each band folds
   at its heading (blue caret, a "Fold" link on the right; folded: the count, a short "nothing needs you" where true,
   "Show <n>") and stays as you left it across reloads. No density switch. Docs and the tour say it. Tests: a band
   over the limit shows one-line rows; Your turn never does; a fold survives a reload; a click on a one-line row
   opens its card.
   Confirmed: "yes" (2026-10-08, to: ~/Workspace/pr-watch-tools/mockups/layouts-picked/layouts-picked.png panel 3, right side).
   Pinned: after "One look across the app: each section one surface, PRs as rows, slim switches."
7. **Move-out: health into a plugin.** *(S · feature)* The plugin architecture's next step (spec
   `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
   development speed, remove coupling, independent components can be tested and developed independently and in
   parallel", "yes to all"). Health (the health check, bin/claudelogin.py, presence.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
   takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
   no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
   pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
   docs and suite stay green; the item says how long its tests take.
   Confirmed: "yes to all" (2026-10-06).

8. **Move-out: my PRs into a plugin.** *(M · feature)* The plugin architecture's next step (spec
   `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
   development speed, remove coupling, independent components can be tested and developed independently and in
   parallel", "yes to all"). Your PRs' private reviews and Auto-fix (bin/selfreview.py, selfstart.py, selfrecheck.py, selfcriteria.py, selfdescribe.py, selfcarry.py, passfound.py, behind.py, autofix.py, localreview.py, dashboard/mine.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
   takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
   no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
   pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
   docs and suite stay green; the item says how long its tests take.
   Confirmed: "yes to all" (2026-10-06).

9. **Move-out: rebase into a plugin.** *(M · feature)* The plugin architecture's next step (spec
   `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
   development speed, remove coupling, independent components can be tested and developed independently and in
   parallel", "yes to all"). Auto-rebase and conflicts (bin/rebase.py, rebasenow.py, rebasestack.py, localbranch.py, rangediff.py, pushcarry.py, conflicts.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
   takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
   no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
   pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
   docs and suite stay green; the item says how long its tests take.
   Confirmed: "yes to all" (2026-10-06).

10. **Move-out: cards into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The cards' read of GitHub (bin/cardread.py, authors.py, ticketkey.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

11. **Move-out: settings into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Settings, rules and switches (bin/listrules.py, switchhelp.py, the settings parts of setup.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

12. **Move-out: updates into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Updates (bin/update.py, ghreleases.py, jobfiles.py, jobwait.py, skillsync.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

13. **Move-out: reviews into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The background reviews (bin/background.py, review-status.py, passloop.py, passcard.py, passmark.py, reviewsteps.py, reviewactions.py, readsnow.py, startsoon.py, switchoff.py, sessionend.py, rogue.py, sessionhistory.py, sessionmemory.py, reviewmodels.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

14. **Move-out: the watcher into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The watcher (bin/pr-watchd.py, watch-prs.py): its cycle becomes the host's check hook, its parts the features' becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

15. **Move-out: the server's routes into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). dashboard/server.py: each feature's routes in its folder (routes.py), the server a router that mounts them becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

16. **Move-out: the dashboard's pages into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). dashboard/index.html: a shell; each feature's components under dashboard/ui/<feature>/, typed with JSDoc that tsc checks in the tests (no build step) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

## Later (parked, not in the queue)

- **The move-outs (26 items, no visible change).** Parked 2026-10-06 until builders run tests again: restructuring
  code with no test run is the likeliest way to break things silently (the maintainer: "yes"). Their texts:
  `~/Workspace/pr-watch-tools/parked/move-outs/`; moving them into `inbox/` with their numbers puts them back, in their
  order (parents first).

- **Public copy on the maintainer's public GitHub.** A separate public repository with no mention of internal
  projects, hosts, orgs or teams. Not now. When done: publish from a filtered export (never this repo's history),
  check it with the company-string check, and ask the maintainer what the public copy ships in place of
  `presets/default-presets.json`. The presets in this repo stay exactly as they are.

## Rules for building

- Build in a worktree on a branch, directly in a session opened here. No build workflow from a service-repo session.
- Items that touch different files may build side by side, each in its own folder `../pr-watch-<item>` on a branch
  named after it. Builders leave WORK.md and CHANGELOG.md alone; the session applies both when it pushes.
- One feature per commit, pushed to `main` as soon as its tests pass; a queue item with several features becomes
  several commits. Each pushed change adds its "### <title>" under "## Unreleased" in CHANGELOG.md. When a few are on `main`,
  cut a release: `bin/release.sh vX.Y.Z` (its notes are that section). Keep each job to
  minutes, not hours.
- The full `tests/run.sh` runs the tests side by side (about 13 min at `TEST_JOBS=4`: five tests job runs in a row,
  2026-10-06; `TEST_JOBS=1` for one at a time). Each test class may be split into parts that each set up again (an
  install is copied, one Chrome per part): a test never relies on what an earlier test changed.
- Before each push, only a parse check of the changed scripts; then push and release. The full `tests/run.sh` runs
  on each release tag in `../pr-watch-test` by the runner's tests job, beside the builds, never in the build folder;
  what fails comes back as an S · bug item. Builders write tests and run none until the suite is fast. Between commits run only the files you touched (`tests/run.sh test_x`).
  Two runs at once slow each other down: a server test can drop a connection under load; rerun that module before
  calling it a failure.
- Do not push this file while a build is running in `../pr-watch-dev`: it forces the build to rebase.
- Tests only with the fake gh (`tests/fake-gh`) in temporary HOMEs; nothing may reach real GitHub or the real
  LaunchAgent. Time-based features use the injectable clock, no long sleeps.
- Headless Chrome runs with `--use-mock-keychain --password-store=basic` and its own `--user-data-dir` (otherwise macOS
  asks for a keychain on the user's screen).
- Before calling a feature done, check: can the user do this without leaving the dashboard?
- No personal or company strings in tracked files, except `support.json` and `presets/default-presets.json`.
- Commit messages plain; no tool attribution.
- A running build agent must not be messaged directly (that starts a second copy editing the same files).

## Decisions

In `DECISIONS.md`. Add a new one there the moment the maintainer settles it, with its reason.
