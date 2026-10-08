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

writing-std holds only writing rules; each skill that uses it keeps its own details.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

- **Up to 8 workers: the "% of a 5-hour window" in the question past 4.** Shipped without it: the app cannot read
  your plan's window (only Claude Code's keychain login can, at an unpublished address, as usage.py does). The line
  says only "about 410 MB on this Mac". Read the window that way, show usage in units instead, or leave it out?
- **The full suite takes 13 min now (it took 44).** Builders still run no tests ("until the suite is fast"), and
  move-outs stay parked until they do. Should builders run their own tests again, or keep testing later?

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **test_pages.Pages.test_the_setup_extras_are_three_switches_that_say_what_each_gives fails on v1.98.0.** *(S · bug)* Found by the tests job, the full suite on release v1.98.0 (2026-10-07 06:11), and it fails alone too. First error: AssertionError: Lists differ: [['wh[420 chars]dings when it is the tic…. Alone: `tests/run.sh test_pages.Pages.test_the_setup_extras_are_three_switches_that_say_what_each_gives`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

2. **test_pages.Pages.test_review_now_on_several_cards_at_once fails on v1.98.0.** *(S · bug)* Found by the tests job, the full suite on release v1.98.0 (2026-10-07 06:11), and it fails alone too. First error: AssertionError: {'209': 'api #209 is 2nd in the queue: it starts at the fi[75 chars]und'} != {'…. Alone: `tests/run.sh test_pages.Pages.test_review_now_on_several_cards_at_once`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

3. **self-start cuts each earlier finding at 160 characters with no mark of the cut.** The earlier findings list self-start prints ends a finding's problem mid-sentence, so the session reads half a finding and thinks it whole. *(S · bug)* Reported by the review session of trading PR 190 (2026-10-07 12:32, https://github.….com/…-…/…-trading/pull/190): `self-start --text` printed f1 ending at "so a reviewer", and the rest had to be read from 190.json. Where: `finding_line` in bin/selfstart.py calls `prwatch.one_line(problem, 160)`, and `one_line` (bin/core/log.py) slices with no "…"; the same list prints for every self-start, not only `--text`. Print the whole problem, or mark the cut and say where the full text is.

4. **A pass that leaves out an earlier finding marked not relevant counts it as fixed, so it comes back as new.** self-end moves every earlier finding the pass does not name into "fixed", whatever its mark, so a finding you marked Not relevant drops off the record and the next pass raises it again. *(S · bug)* Reported twice by the review session of trading PR 190 (2026-10-07, https://github.….com/…-…/…-trading/pull/190): at 12:43 self-end printed "1 fixed since f36a526" though 190.new.json had "fixed": [] and kept only f2; the other earlier finding, f3 (the title, marked not relevant), landed in 190.json's "fixed" (record 1c1bb68338ef). At 12:34: self-start --text did not list the title finding an earlier pass had marked not relevant, so the pass raised it a third time as f3 (record a90e329237d3). Same cause: the 2026-10-06 text passes at 13:55 and 17:52 left out f1 (the title, not relevant), as self-start's "one marked not relevant or left as is was left on purpose: never raise it as a new finding" invites, and self-end said "2 fixed". Where: merge() in bin/selfreview.py, `fixed = [... for key, item in earlier.items() if key not in kept]`, ignores the mark and the draft's own "fixed" list (the docstring "An earlier finding the pass does not name again ... counts as fixed"). It breaks the settled rule that a finding marked Done or Not relevant is never raised again (DECISIONS.md). Fix: an earlier finding marked not relevant or left as is that the pass does not name stays in "findings" with its mark and is not counted as fixed. Tests: merge() with such a finding left out keeps it with its mark and an empty "fixed"; the next self-start (and --text) lists it.

5. **A background review's gh call with a quoted --jq ".comments[-1].body" is refused though gh is on its list.** Claude Code refused one gh read in a background review, so the session went without it. *(S · bug)* Errors record 36c6c395b094 (2026-10-07 12:42, background reviews): "Background review of … #84: a step was refused: gh pr view 84 --repo …-…/…-svc-… --json comments --jq ".comments[-1].body"" (https://github.….com/…-…/…-svc-…/pull/84). The call had its " — to <why>" description; Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode" (transcript: ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-84/fd72412c-….jsonl). It is the only refused one of 56 gh calls with --jq in review sessions since 2026-10-06; others with brackets ran (--jq '.[] | [.id, ...]', --jq "[.run_attempt, ...]"), so the new thing is likely "[-1]" inside double quotes. Where: allowed_tools() in bin/background.py (Bash(gh *)) and the launch flags; the earlier fix "Background reviews' git and gh steps are refused though git and gh are on their list." covered other spellings. Find the rule Claude Code applies to this spelling (a short headless test in dontAsk mode with the same --allowedTools) and fix the list or flags so it runs. Test: allowed_tools() covers it; no Errors record for it.

6. **A background review's ls of the review record folder is refused, though it may read and write there.** Claude Code refused a plain `ls` of the self-review folder, so the session went without the list of earlier review files. *(S · bug)* Errors record e09e71c646f3 (2026-10-07 13:13, background reviews): "Background review of … #73: a step was refused: ls /Users/…/Workspace/tickets/.pr-watch/self-review/…" (https://github.….com/…-…/…-svc-…/pull/73). The call had its " — to <why>" description ("List earlier review files — to find the earlier findings in full"); Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode" (transcript: ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-73/bfa7bfca-….jsonl, cwd the pass checkout). The session looked for the full text because of "self-start cuts each earlier finding at 160 characters with no mark of the cut."; that fix removes this reason, not the gap. Where: allowed_tools() in bin/background.py has Edit on tickets_dir and Read, but no Bash read (ls) there, and the record folder is outside the session's folder, so Claude Code's own read-only allowance does not cover it. Fix: let a review list the record folder (an --add-dir for tickets_dir's self-review folder, or Bash(ls <record folder>/*) in its spellings), writes stay as they are. Test: allowed_tools() or the launch flags cover `ls <tickets_dir>/.pr-watch/self-review/<repo>`; no Errors record for it.

7. **A ticket's session is never one named for another story.** *(S · bug)* Seen 2026-10-07: … #73 (API-3895,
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

8. **Telling fails when two sessions share the ticket session's name.** The messenger is told to pick between rows of one name by their folder, which ListAgents does not show, so it gives up though pr-watch gave it the session id. *(S · bug)* Errors record 4bb229f4defd (2026-10-07 13:38, my PRs): "… #73: pr-watch could not tell API-013: ListAgents shows two sessions named API-013 ([a5942f], started 15h ago, and [b8056f], renamed from API-3334 4m ago), but it doesn't show their folders, so I couldn't tell which one is in /Users/…/Workspace/…-svc-…." (no link). Two sessions of one name happen as a matter of course: the maintainer renamed a session to its story's label while another had it. Where: PROMPT in bin/devtell.py ("if ListAgents shows several rows with that name, take the one in that folder, with its [ref]"); the prompt already carries the session id. Fix: match the row by the session id (find what ListAgents' [ref] is, e.g. the id's start, and say so in the prompt), the folder only as a last resort; still none: FAILED as now. Test: the prompt names the way to pick by session id; two rows named API-013 with refs from two ids: the one whose ref matches the id is told. That #73 (story API-018) went to API-013 at all is "A ticket's session is never one named for another story." (inbox), not this item.

9. **A pass's own folder is made at the commit its clone was cloned at, not at the PR's head, so Read and Grep show old files.** Every pass worktree starts at the commit pr-watch's clone had when it was cloned, which the fetch never moves, so a review that reads files in its folder reads code weeks older than the PR. *(S · bug)* Errors record 5ab320190780 (2026-10-07 14:32, reported by the session pr-watch-…-74): "… PR 74: Text pass on … 74: the pass checkout .passes/…-74 is at b137ffa (old main), not the PR head 3e9589c, so Grep and Read in it show old files" (https://github.….com/…-…/…-svc-…/pull/74). Seen on this Mac: the clone checkouts/… sits at b137ffa (main of 2026-09-25) while origin/main is c79a1ae (2026-10-07), and all three pass folders (.passes/…-74, -85, -86) are at b137ffa. Where: own_copy() in bin/background.py runs `git worktree add --detach <path> HEAD` in the clone; checkout() only fetches (it "never touches the files"), so the clone's HEAD stays at its clone-time main. Only checks-start (bin/checkpass.py) fetches refs/pull/<n>/head and checks the head out; start-pass and self-start (also --text and --recheck) do not, and nothing tells the session its folder's files are not the PR's. Fix: make the pass's worktree at the PR's head (fetch +refs/pull/<n>/head first, as checkpass does), falling back to origin/main and saying so in the start lines when the head cannot be fetched; a repos[].folder stays untouched. Test: own_copy() for a PR whose clone sits at an old commit gives a folder at the PR's head; with the head unfetchable, at origin/main and the start lines say the files are not the PR's.
10. **A failing-checks pass may not read its own PR with gh pr view, and the refusal is filed as a background review's.** The checks pass's list has no gh read of the PR, so it went without the PR's base, head and check states, and Errors calls it a background review's gap. *(S · bug)* Errors record ba2a983b4384 (2026-10-07 14:21, background reviews): "Background review of … #74: a step was refused: gh pr view 74 --repo …-…/…-svc-… --json baseRefName,headRefName,headRefOid,mergeStateStatus,statusCheckRollup" (https://github.….com/…-…/…-svc-…/pull/74). The session was not a review: it was the "Investigate the failing checks" pass (session 60251dda-5317-444a-8fb0-01dc06f39e3d, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-74/60251dda-5317-444a-8fb0-01dc06f39e3d.jsonl). The only red check was stale-main; the session wanted the PR's base and head "to see which branch the stale check looked up and whether it was deleted". The call had its " — to <why>" description; Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode". It got there by git log instead and wrote a right verdict (old base branch feature/API-3895 deleted; close and reopen). A review session on the same PR ran a gh pr view --json a minute earlier without trouble (its list has Bash(gh *)). Where: allowed_tools() in bin/checkpass.py (only its commands, Bash(gh run view * --log-failed), Read, Grep, Glob, writes in its own folder): add the exact read it needs, per DECISIONS "A background session's allowed list stays tight" (e.g. Bash(gh pr view * --json *), or a checks-pr command that prints base, head, merge state and checks); and refused() in bin/background.py, which writes every pass kind's refusal as "Background review of …" with REFUSED_HINT about the review's list: name the pass kind (failing checks, conflicts, short pass) and its list. Test: checkpass.allowed_tools() covers `gh pr view <n> --repo <owner/repo> --json <fields>`; a refusal in a checks pass is filed as the checks pass's.

11. **A failing-checks pass may not list a workflow's runs, see a run's summary or read git log in its folder.** The checks pass's list has only its commands and gh run view --log-failed, so four plain reads were refused and it went without them. *(S · bug)* Errors records e23934bb3e7f, e0b7fddc7546, a7c7555fc14a, 05952d71e156 (2026-10-07 15:10, filed as "Background review of … #86", https://github.….com/…-…/…-svc-…/pull/86). The session was the "Investigate the failing checks" pass (session 5e77bb30-1d71-4ad7-b79c-067cdac9ff60, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-86/5e77bb30-1d71-4ad7-b79c-067cdac9ff60.jsonl). Refused, each with its " — to <why>": `gh run view 405077 --repo <owner/repo>` (main's last Code Quality run, to see if it resolved the same checkstyle action); `gh run list --repo <owner/repo> --workflow code-quality.yml --limit 15` and the same for pr-size-labeler.yml (to see if the action fails on other PRs too, and if it ever passes); `git -C <its own pass folder> log --oneline -8 origin/main -- .github/workflows/code-quality.yml .github/workflows/pr-size-labeler.yml` (did main change the workflows since the PR branched). Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode". Where: allowed_tools() in bin/checkpass.py; its prompt (no "no git -C" line, unlike the review's). Per DECISIONS "A background session's allowed list stays tight": a plain pr-watch command (e.g. checks-runs <workflow> printing its last runs on all branches, and main's workflow-file history in checks-start) or the exact read spellings (Bash(gh run view <n> --repo *), Bash(gh run list --repo * --workflow *)), and git in its own folder without -C said in the prompt. The label "Background review of" is "A failing-checks pass may not read its own PR with gh pr view, and the refusal is filed as a background review's.", not this item. Test: checkpass.allowed_tools() or its commands cover each of the four reads; no Errors record for them.

12. **merged.test_merged.Merged.test_a_branch_another_open_pr_is_on_or_a_fork_s_is_never_deleted fails on v1.107.1.** *(S · bug)* Found by the tests job, the full suite on release v1.107.1 (2026-10-07 18:33), and it fails alone too. First error: TypeError: keywords must be strings. Alone: `tests/run.sh merged.test_merged.Merged.test_a_branch_another_open_pr_is_on_or_a_fork_s_is_never_deleted`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

13. **merged.test_merged.Merged.test_a_branch_deleted_elsewhere_meanwhile_reads_as_deleted fails on v1.107.1.** *(S · bug)* Found by the tests job, the full suite on release v1.107.1 (2026-10-07 18:33), and it fails alone too. First error: TypeError: keywords must be strings. Alone: `tests/run.sh merged.test_merged.Merged.test_a_branch_deleted_elsewhere_meanwhile_reads_as_deleted`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

14. **merged.test_merged.Merged.test_a_refusal_is_one_line_on_the_card_and_one_errors_record fails on v1.107.1.** *(S · bug)* Found by the tests job, the full suite on release v1.107.1 (2026-10-07 18:33), and it fails alone too. First error: TypeError: keywords must be strings. Alone: `tests/run.sh merged.test_merged.Merged.test_a_refusal_is_one_line_on_the_card_and_one_errors_record`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

15. **merged.test_merged.Merged.test_delete_makes_one_delete_call_to_that_ref_and_the_card_says_branch_deleted fails on v1.107.1.** *(S · bug)* Found by the tests job, the full suite on release v1.107.1 (2026-10-07 18:33), and it fails alone too. First error: TypeError: keywords must be strings. Alone: `tests/run.sh merged.test_merged.Merged.test_delete_makes_one_delete_call_to_that_ref_and_the_card_says_branch_deleted`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

16. **test_architecture.Ratchet.test_the_dashboard_loads_no_more_code_than_before fails on v1.107.1.** *(S · bug)* Found by the tests job, the full suite on release v1.107.1 (2026-10-07 18:33), and it fails alone too. First error: AssertionError: 686197 not less than or equal to 685886 : the page's always-l…. Alone: `tests/run.sh test_architecture.Ratchet.test_the_dashboard_loads_no_more_code_than_before`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

17. **test_components.Components.test_a_teammates_comment_shows_your_sessions_word_its_reply_with_post_and_counts_in_the_result fails on v1.107.1.** *(S · bug)* Found by the tests job, the full suite on release v1.107.1 (2026-10-07 18:33), and it fails alone too. First error: AssertionError: Lists differ: […. Alone: `tests/run.sh test_components.Components.test_a_teammates_comment_shows_your_sessions_word_its_reply_with_post_and_counts_in_the_result`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

18. **test_docs.Docs.test_each_page_says_what_it_covers_and_links_back_to_the_readme fails on v1.107.1.** *(S · bug)* Found by the tests job, the full suite on release v1.107.1 (2026-10-07 18:33), and it fails alone too. First error: AssertionError: '](../../../README.md)' not found in '# Logs\n\nThe full r…. Alone: `tests/run.sh test_docs.Docs.test_each_page_says_what_it_covers_and_links_back_to_the_readme`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

19. **A private pass may not list a repo's CI runs with gh run list, so it cannot check a description's claim about past runs.** The private review's list has gh run view but not gh run list, so a text pass was refused the read it needed to check "failed 3 of the 8 CI runs since #79". *(S · bug)* Errors record c21e1bcb0985 (2026-10-07 15:29, filed as "Background review of … #74", https://github.….com/…-…/…-svc-…/pull/74): "a step was refused: gh run list --repo <owner/repo> --limit 30 --json databaseId,headSha,headBranch,event,status,conclusion,createdAt,attempt". The session was the private text pass on your own PR ("Check the title and description of your own PR 74 … in private mode", session 399ac983-baa0-4d18-9c85-44613a3fd0a1, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-74/399ac983-baa0-4d18-9c85-44613a3fd0a1.jsonl). The call had its " — to <why>" description ("List recent CI runs — to check \"the test has failed 3 of the 8 CI runs since #79\""); Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode". The pass went on and recorded 0 findings, so that claim went unchecked. Where: allowed_tools() in bin/selfreview.py (gh pr view/diff/checks/list and Bash(gh run view *), no gh run list) and its prompt line "Only read-only GitHub commands are allowed (gh pr view, diff, checks and list, gh run view)". Per DECISIONS "A background session's allowed list stays tight": add the exact read, Bash(gh run list *), to the list and the prompt line. The "Background review of" label is item "A failing-checks pass may not read its own PR with gh pr view, and the refusal is filed as a background review's." (refused() in bin/background.py), not this one. Test: selfreview.allowed_tools() covers `gh run list --repo <owner/repo> --limit 30 --json <fields>`; no Errors record for it.

20. **The review cannot answer your session about a teammate's comment fixed locally: threadreply.py takes only its own finding ids.** When your session fixes a GitHub comment locally, pr-watch asks the review to read that work, but the review's one answer command refuses every id it has, so its "ready to push" never reaches your session. *(S · bug)* Errors record 4c59192c842e (2026-10-07 18:19, reported by the reopened review of trading PR 190, https://github.….com/…-…/…-trading/pull/190): "threadreply.py refuses every id when the PR's private review has no findings (all: 'no finding all; its findings: none'; f2, fixed: 'no finding f2'), so the review cannot send 'ready to push' to the branch session after localreview.py read of a staged fix for a GitHub comment". What happened (talk.json, trading#190): at 18:18:39 ask_review() in bin/teamcarry.py sent the review READ_IT, "fixed locally c14628, jordan-park's comment on GitHub at …KafkaTestHelper.java:299 (not one of your findings) … read the local work again before the push", with ids []; the review reopened, ran localreview.py read (record "local" at 18:18:46), and could not reply; at 18:19:07 Auto-push's offer (bin/fixpush/words.py OFFER) still went out, so the push was not blocked, only the review's own words were lost and an Errors record was raised. Where: ids_of() in bin/threadreply.py knows only the private review's "findings" ("all": open ones only, None when none), while RULES in bin/threadreview.py tells the review to answer with "{reply} {repo} {pr} <id>" and say "ready to push" with the reply. Fix: let threadreply.py take the comment's id (c<n>, the ids teamcarry tells) or reply with no id on a message that names none, and say in RULES how to answer a comment fixed locally. Test: reply() with a told comment id, and with the private review's findings empty, keeps the message and returns 0; an unknown id still exits 1.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **A "waits for another service" note is a heads-up, and Merge merges only a head that is current with main.**
   *(S · behaviour)* The maintainer (2026-10-08): "maybe PR watch should learn a thing or two from ticket workflow",
   then "queue 123". Two parts:
   - The private review of your PR never turns "this works once another service ships" into "Do not merge": the merge
   breaks nothing here, and where a merge to main deploys by itself, holding it holds the deploy for nothing. Orders
   #149, 2026-10-03: the private review turned "deploy after … sends `result`" into "Do not merge before";
   the maintainer: "not a hard blocker, just an inter service communication hiccup". A learned rule in
   skills/pr-review (own PRs) with these words; "Do not merge" stays for what the merge itself breaks (the build,
   data, a contract).
   - Merge (bin/automerge/) in a repo without a Stale main check waits while the branch is behind main ("waits: behind
   main") and for green checks on the updated head. A PR that removes a method can break main with no conflict
   (API-3854, 2026-09-30: #59 removed `record…Outcome` after #58 merged two tests calling it).
   Tests: the rule is in pr-review; a PR behind main in a repo without Stale main waits with those words.
   Confirmed: "queue 123" (2026-10-08).
2. **The old `push-fixes` command goes.** *(S · polish)* The maintainer (2026-10-08), "yes" to the Auto-push plan:
   "`push-fixes` writes nothing for one release (says to push your own way), then goes." It writes nothing since
   "Auto-push: your session pushes the settled fixes, its own way."; build this only once a release after that one is
   out. Remove `pushfixes.py`'s main and its usage, the `push-fixes` line and usage of `pr-watch-ctl.sh`,
   `fixpush.gone` and its words, its test in tests/test_pushfixes.py, and its lines in docs/using/my-prs/README.md and
   DECISIONS.md ("Auto-fix pushes once everything is settled").
   Confirmed: "yes" (2026-10-08, to the plan in specs/autopush-session.md, its step 3).
3. **A PR of yours keeps one commit, and your session replies to and resolves review comments by your rules.**
   *(M · behaviour)* The maintainer (2026-10-08), on a session that replied and resolved #74's threads against PR
   Watch's message: "what's up with those discrepancies", then "maybe PR watch should learn a thing or two from ticket
   workflow, read it all", then "queue 123". Today three rules disagree: bin/devtell.py's TEAMMATE message says "never
   commit, never push … The reply is a draft: your user posts it with one click … Never answer or resolve the comment
   on GitHub yourself"; the maintainer's own ticket-workflow says reply after the push, resolve the threads that are
   fixed, keep open (with a reply saying why) the ones you disagree with or that wait on something; the queued Auto-push
   spec says threads are never resolved. Fix:
   - One commit per PR, never a new commit per fix (the maintainer, same day: "also 1 commit per PR, not a new
   commit per fix"). PR Watch's messages say a fix is folded into the PR's one commit and force-pushed with a lease
   on the old head, never pushed as a second commit; nothing PR Watch does adds a commit to a PR of yours. A PR of
   yours with more than one commit says so on its card ("2 commits: fold them into one").
   - PR Watch's messages say what the comment is and ask what it did (the `comment` command stays, `--reply`
   optional). They drop "never commit, never push", "the reply is a draft" and "never answer or resolve"; after the
   push your session replies, resolves the threads that are fixed, and keeps open, with a reply saying why, the
   ones it disagrees with or that wait on something.
   - The card reads GitHub: a reply of yours in the thread marks the comment answered (its draft and Post go); a
   resolved thread shows as resolved. A draft keeps Post only until a reply appears.
   - PR Watch itself still never resolves a thread.
   - specs/autopush-session.md's "pr-watch and your session never resolve a thread" becomes "pr-watch never resolves
   a thread; your session follows its own rules"; DECISIONS.md's teammates' comments entry says the same, with these
   words. No personal strings: the code never names ticket-workflow.
   Tests (more): no message suggests a second commit; a PR with two commits shows "2 commits: fold them into one".
   Tests: no message carries "never answer", "never commit" or "never push"; a reply on GitHub clears the draft; a
   resolved thread shows resolved; PR Watch sends no resolve call.
   Confirmed: "queue 123" and "also 1 commit per PR, not a new commit per fix" (2026-10-08, to: PR Watch follows your rule, shows what happened on GitHub, never resolves
   itself).
4. **writing-std holds only writing rules; each skill that uses it keeps its own details.** *(M · docs)* The maintainer
   (2026-10-08): "why does writing-std know about it's usages, isn't it hard coupling?", then "yes" to the fix. A
   standard knows rules, not its users: they point at it, it never points back. The rules stay the same; only where
   they live changes. Out of skills/writing-std/SKILL.md, each to where it belongs:
   - Line 17's instruction to other skills ("A skill that writes for people says …"): each skill that uses
   writing-std already carries its own line ("Follow the writing-std skill.").
   - The Jira details: the ticket folder for a comment's file (`<tickets_dir>/<service>/<STORY-KEY>/`, lines 97–100),
   the learned rule "A story's status comment uses the status template" with `jira-ticket/jira-comment.py`
   (lines 247–251): into skills/jira-ticket/SKILL.md. writing-std keeps "Write the result to a file so it can be
   copied, and say the path". Its config.sh goes (nothing else in the skill reads the pr-watch config).
   - The tools that show text: "Every text a mod draws … panes, bands, status lines, toasts" becomes "every text an
   app or a tool shows or prints"; "Where a rule gives way" keeps its three rules without the pane and its story;
   "(a ticket-writing skill keeps its own template)" goes.
   - The learned rule "A title says what changes": "the runners' own words ("ship", "lane", "in flight")" becomes
   "a system's own words".
   The From PR Watch header (lines 10–12, 164) stays: every shipped skill has it. Tests: tests/test_writingstd.py
   no longer expects config.sh; a test that writing-std's SKILL.md names no other skill, no script outside its own
   folder and no pr-watch config key; jira-ticket's SKILL.md has the moved parts. Not run by the builder.
   Confirmed: "yes" (2026-10-08, to: writing-std keeps only rules by kind of text, each user keeps its own pointer
   line and its own details, the rules unchanged).
5. **Themes by family with Light · Dark · Auto, and a GitHub theme.** *(M · polish)* The maintainer: "add a github
   theme somewhere in the queue, dark light, and segregate colored themes by dark and light, or maybe have them in
   the picker same row, for the same theme with different modes", picked B, then for Settings "figure out an elegant
   solution ... don't take too much vertical space, don't stack them vertically", then "ok, but its big change and
   low priority". New: GitHub Light and GitHub Dark, in GitHub's own Primer colours (canvas, foreground, accent,
   success, attention, danger), tuned to the contrast checks. The themes become families: Plain (Light, Dark),
   GitHub (Light, Dark), Spring (Light = Spring, Dark = Spring Night), Ocean Breeze (light only), Cosmic and
   Steampunk (dark only); a family with both modes also has Auto (its Light by day, its Dark by night, as macOS);
   Plain · Auto is today's Auto (the default; ui.json keeps "auto" and the old ids as they are). The header's picker:
   one row per family, its swatch, name and hint, and Light · Dark · Auto buttons on the row, only the modes it has
   (look: `~/Workspace/pr-watch-tools/specs/themepick-accepted.png`, B). Settings → General: one row of family tiles
   (a preview split light/dark when it has both, a ring on the chosen one, names wrap, never cut) and under it one
   Mode control for the chosen family, its missing modes greyed with why ("Cosmic is dark only") (look:
   `specs/themesettings-accepted.png`). The menu-bar panel and the phone follow. DECISIONS: "Themes" and "The theme
   picker has two groups" change with these words; the theme preview picture and themes.png gain GitHub. Tests: every
   family and mode in the gallery's contrast check; Auto follows the OS for each family; an old ui.json id still
   loads; no cut tile name at 600 px.

6. **A PR card's controls in one bar on top; each finding's two on one row under it.** *(M · polish)* The
   maintainer (2026-10-06), on a repo's card: "buttons are all over the place": 9 controls in 6 places
   (Review now on the title line, Reopen terminal and Export in a fact line, Copy and Close in the channel box, Copy
   as prompt and the mark select on the finding's right, Auto-fix and Copy all as prompt at the foot); then
   (2026-10-07): "I'd like to see controls on top of the card". Spec: one bar on top of the card, right under its
   title and fact lines, above the folds and the findings: the Auto-fix switch and, beside it, the PR's Auto-push,
   left; right: Review now (the primary button), Copy all as prompt, and ⋯, a
   menu with the rare ones (Reopen terminal, Export, and any other card action of that kind). The menu floats over
   what is below it, as the header's interval menu does: the card keeps its height; near the window's bottom it opens
   upward; Escape or a click outside closes it; arrow keys move in it. The push line ("pushed 4a1b2c3 · fixes f1, f3",
   or why not) stays under the findings. Each finding: its text and code first, then one row: who was told and when
   on the left (muted), the mark select and Copy as prompt on the right. No button stays on the title line, in a fact
   line or at the foot. Others' PRs' cards follow the same rule with their own actions. On a phone the bar wraps under
   the switches. Look: today's controls, moved; the bar's place as in `~/Workspace/pr-watch-tools/specs/cardtop-proposal.png`
   (right column); its colours and the folds' new look are the restyle's (not this item's). While the channel box is
   still on the card, its Copy and Close stay in it. The tour and docs (My PRs, their pictures) follow. Tests: a card's
   actions are in its top bar and none on its title line or at its foot; ⋯ opens a menu that does not change the
   card's height and closes on Escape; each finding has its select and Copy as prompt on one row under its text.
   Confirmed: "I'd like to see controls on top of the card" (2026-10-07, replacing the foot bar accepted 2026-10-06).
7. **PR Watch knows the skill edits it took in; only a real clash is discussed, with the session that made it.** *(L · behaviour)* The maintainer (2026-10-06), after four "kept both versions" warnings: "PR watch should not be mentioned in the skills themselves, but when the skills are changed PR watch should be aware of those changes, and if any conflicts arise with the new changes and the pr-watch app, open a discussion with the session, and if necessary wait for my input on this matter". Spec: ~/Workspace/pr-watch-tools/specs/skill-edits-aware.md
   Confirmed: "yes queue it"

8. **PR Watch pauses by itself while it can't reach GitHub or Claude, and goes on when the health check is green.**
   *(L · behaviour)* The maintainer (2026-10-06): "if connection disappears assume it's paused, to avoid a multitude of
   errors", "when connection reappears resume", "make everything everywhere graceful, pr-watch & devboard I mean",
   "resumed automatically if healthcheck is green", "operations that don't require claude let them finish". What
   you'll see: one line, "Paused · can't reach GitHub since 12:36"; no new errors, no notifications. By itself:
   checks, reviews, rebases and the update check wait; a review cut off by the drop goes back in the queue; green
   again (GitHub, Claude's servers, Claude's login answer), PR Watch checks at once and the reviews go on; the
   errors from the drop close themselves. Stays: real errors with the network up show as today; no Pause button
   (Manual stays the only off switch). Sleep: time the Mac sleeps does not count toward a review's time limit
   ("what if mac goes to sleep"). Spec: `~/Workspace/pr-watch-tools/specs/offline-pause.md`.
   Confirmed: "yes go" (2026-10-06).

9. **Rules in four groups, the switches as built-in rules, checked on Save, with an effective settings grid.** *(L · feature)*
   The maintainer: "not represented intuitively, maybe we should group them and be able to drag them in the
   list, and validate if the rule order is valid ... autoreview can be a rule ... the toggle is just a heuristic, a
   shortcut", "how can we guarantee they are not contradictory?". Rules in Everyone, Each repo, Authors, Repo + author
   (the most specific on top and higher wins everywhere, a login over a group ("ok", "yes"); the order matters only between overlapping rules of one kind; no drag between groups, either way, refused with why: change a rule's repo or author and it moves to its group); each repo's Auto review and the Reviews
   defaults as locked built-in rules synced with their switches (a repo's off can be overridden by a more specific rule;
   the global Automatic review is the Everyone rule, overridden the same way: "I don't want to worry about global rules when I set a specific rule"); amber checks on Save (never applies, disagrees with, changes nothing);
   a repos × authors grid of what each PR gets, the deciding rule on hover. Replaces "Settings → Repos & rules: each rule
   reads as a sentence". Confirmed: "lgtm" (looks: specs/rules-groups-accepted.png, specs/rules-grid-accepted.png).
   Spec: `~/Workspace/pr-watch-tools/specs/rules-model.md`.

10. **One look across the app: each section one surface, PRs as rows, slim switches.** *(L · polish)* The maintainer
    (2026-10-08): "my PRs header should be a whole app style consistency redesign", then of two mockups "I'd go with A".
    Every page and panel takes the look of `~/Workspace/pr-watch-tools/mockups/redesign-rows/redesign-rows.png`: a
    section is one surface with its sentence-case heading inside; PRs are rows (title, a state mark with its words,
    the time), no coloured left bars; Reviewing now shows the current step large over one segmented bar; every switch
    is the slim one; tabs are words with an underline; My PRs gets its header with the four steps. Only the nine theme
    tokens differ per theme, every other shade a color-mix() of them. Same words and features; the menu-bar panel
    stays as accepted. Flat, no 3D (the maintainer: "3d is too oldschool"): no shadows, lifted cards or top lights. Replaces "PR Watch takes the dev board's look" (its flat parts kept, see the spec) and the held "My PRs' header looks like its mockup". Spec:
    `~/Workspace/pr-watch-tools/specs/applook-rows.md`.
    Confirmed: "I'd go with A" (2026-10-08, to mockups/redesign-rows).
11. **Move-out: health into a plugin.** *(S · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Health (the health check, bin/claudelogin.py, presence.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

12. **Move-out: my PRs into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Your PRs' private reviews and Auto-fix (bin/selfreview.py, selfstart.py, selfrecheck.py, selfcriteria.py, selfdescribe.py, selfcarry.py, passfound.py, behind.py, autofix.py, localreview.py, dashboard/mine.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

13. **Move-out: rebase into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Auto-rebase and conflicts (bin/rebase.py, rebasenow.py, rebasestack.py, localbranch.py, rangediff.py, pushcarry.py, conflicts.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

14. **Move-out: cards into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The cards' read of GitHub (bin/cardread.py, authors.py, ticketkey.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

15. **Move-out: settings into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Settings, rules and switches (bin/listrules.py, switchhelp.py, the settings parts of setup.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

16. **Move-out: updates into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Updates (bin/update.py, ghreleases.py, jobfiles.py, jobwait.py, skillsync.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

17. **Move-out: reviews into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The background reviews (bin/background.py, review-status.py, passloop.py, passcard.py, passmark.py, reviewsteps.py, reviewactions.py, readsnow.py, startsoon.py, switchoff.py, sessionend.py, rogue.py, sessionhistory.py, sessionmemory.py, reviewmodels.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

18. **Move-out: the watcher into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The watcher (bin/pr-watchd.py, watch-prs.py): its cycle becomes the host's check hook, its parts the features' becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

19. **Move-out: the server's routes into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). dashboard/server.py: each feature's routes in its folder (routes.py), the server a router that mounts them becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

20. **Move-out: the dashboard's pages into a plugin.** *(L · feature)* The plugin architecture's next step (spec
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
