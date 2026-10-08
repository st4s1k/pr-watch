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

Next: PR Watch keeps a log of what moved: merges, approvals, closed PRs, checks going red or green, your own PRs.
Next bug: A background review's ls of the review record folder is refused, though it may read and write there.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **A background review's ls of the review record folder is refused, though it may read and write there.** Claude Code refused a plain `ls` of the self-review folder, so the session went without the list of earlier review files. *(S · bug)* Errors record e09e71c646f3 (2026-10-07 13:13, background reviews): "Background review of … #73: a step was refused: ls /Users/…/Workspace/tickets/.pr-watch/self-review/…" (https://github.….com/…-…/…-svc-…/pull/73). The call had its " — to <why>" description ("List earlier review files — to find the earlier findings in full"); Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode" (transcript: ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-73/bfa7bfca-….jsonl, cwd the pass checkout). The session looked for the full text because of "self-start cuts each earlier finding at 160 characters with no mark of the cut."; that fix removes this reason, not the gap. Where: allowed_tools() in bin/background.py has Edit on tickets_dir and Read, but no Bash read (ls) there, and the record folder is outside the session's folder, so Claude Code's own read-only allowance does not cover it. Fix: let a review list the record folder (an --add-dir for tickets_dir's self-review folder, or Bash(ls <record folder>/*) in its spellings), writes stay as they are. Test: allowed_tools() or the launch flags cover `ls <tickets_dir>/.pr-watch/self-review/<repo>`; no Errors record for it.

2. **A ticket's session is never one named for another story.** *(S · bug)* Seen 2026-10-07: … #73 (API-3895,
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

3. **Telling fails when two sessions share the ticket session's name.** The messenger is told to pick between rows of one name by their folder, which ListAgents does not show, so it gives up though pr-watch gave it the session id. *(S · bug)* Errors record 4bb229f4defd (2026-10-07 13:38, my PRs): "… #73: pr-watch could not tell API-013: ListAgents shows two sessions named API-013 ([a5942f], started 15h ago, and [b8056f], renamed from API-3334 4m ago), but it doesn't show their folders, so I couldn't tell which one is in /Users/…/Workspace/…-svc-…." (no link). Two sessions of one name happen as a matter of course: the maintainer renamed a session to its story's label while another had it. Where: PROMPT in bin/devtell.py ("if ListAgents shows several rows with that name, take the one in that folder, with its [ref]"); the prompt already carries the session id. Fix: match the row by the session id (find what ListAgents' [ref] is, e.g. the id's start, and say so in the prompt), the folder only as a last resort; still none: FAILED as now. Test: the prompt names the way to pick by session id; two rows named API-013 with refs from two ids: the one whose ref matches the id is told. That #73 (story API-018) went to API-013 at all is "A ticket's session is never one named for another story." (inbox), not this item.

4. **A pass's own folder is made at the commit its clone was cloned at, not at the PR's head, so Read and Grep show old files.** Every pass worktree starts at the commit pr-watch's clone had when it was cloned, which the fetch never moves, so a review that reads files in its folder reads code weeks older than the PR. *(S · bug)* Errors record 5ab320190780 (2026-10-07 14:32, reported by the session pr-watch-…-74): "… PR 74: Text pass on … 74: the pass checkout .passes/…-74 is at b137ffa (old main), not the PR head 3e9589c, so Grep and Read in it show old files" (https://github.….com/…-…/…-svc-…/pull/74). Seen on this Mac: the clone checkouts/… sits at b137ffa (main of 2026-09-25) while origin/main is c79a1ae (2026-10-07), and all three pass folders (.passes/…-74, -85, -86) are at b137ffa. Where: own_copy() in bin/background.py runs `git worktree add --detach <path> HEAD` in the clone; checkout() only fetches (it "never touches the files"), so the clone's HEAD stays at its clone-time main. Only checks-start (bin/checkpass.py) fetches refs/pull/<n>/head and checks the head out; start-pass and self-start (also --text and --recheck) do not, and nothing tells the session its folder's files are not the PR's. Fix: make the pass's worktree at the PR's head (fetch +refs/pull/<n>/head first, as checkpass does), falling back to origin/main and saying so in the start lines when the head cannot be fetched; a repos[].folder stays untouched. Test: own_copy() for a PR whose clone sits at an old commit gives a folder at the PR's head; with the head unfetchable, at origin/main and the start lines say the files are not the PR's.
5. **A failing-checks pass may not read its own PR with gh pr view, and the refusal is filed as a background review's.** The checks pass's list has no gh read of the PR, so it went without the PR's base, head and check states, and Errors calls it a background review's gap. *(S · bug)* Errors record ba2a983b4384 (2026-10-07 14:21, background reviews): "Background review of … #74: a step was refused: gh pr view 74 --repo …-…/…-svc-… --json baseRefName,headRefName,headRefOid,mergeStateStatus,statusCheckRollup" (https://github.….com/…-…/…-svc-…/pull/74). The session was not a review: it was the "Investigate the failing checks" pass (session 60251dda-5317-444a-8fb0-01dc06f39e3d, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-74/60251dda-5317-444a-8fb0-01dc06f39e3d.jsonl). The only red check was stale-main; the session wanted the PR's base and head "to see which branch the stale check looked up and whether it was deleted". The call had its " — to <why>" description; Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode". It got there by git log instead and wrote a right verdict (old base branch feature/API-3895 deleted; close and reopen). A review session on the same PR ran a gh pr view --json a minute earlier without trouble (its list has Bash(gh *)). Where: allowed_tools() in bin/checkpass.py (only its commands, Bash(gh run view * --log-failed), Read, Grep, Glob, writes in its own folder): add the exact read it needs, per DECISIONS "A background session's allowed list stays tight" (e.g. Bash(gh pr view * --json *), or a checks-pr command that prints base, head, merge state and checks); and refused() in bin/background.py, which writes every pass kind's refusal as "Background review of …" with REFUSED_HINT about the review's list: name the pass kind (failing checks, conflicts, short pass) and its list. Test: checkpass.allowed_tools() covers `gh pr view <n> --repo <owner/repo> --json <fields>`; a refusal in a checks pass is filed as the checks pass's.

6. **A failing-checks pass may not list a workflow's runs, see a run's summary or read git log in its folder.** The checks pass's list has only its commands and gh run view --log-failed, so four plain reads were refused and it went without them. *(S · bug)* Errors records e23934bb3e7f, e0b7fddc7546, a7c7555fc14a, 05952d71e156 (2026-10-07 15:10, filed as "Background review of … #86", https://github.….com/…-…/…-svc-…/pull/86). The session was the "Investigate the failing checks" pass (session 5e77bb30-1d71-4ad7-b79c-067cdac9ff60, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-86/5e77bb30-1d71-4ad7-b79c-067cdac9ff60.jsonl). Refused, each with its " — to <why>": `gh run view 405077 --repo <owner/repo>` (main's last Code Quality run, to see if it resolved the same checkstyle action); `gh run list --repo <owner/repo> --workflow code-quality.yml --limit 15` and the same for pr-size-labeler.yml (to see if the action fails on other PRs too, and if it ever passes); `git -C <its own pass folder> log --oneline -8 origin/main -- .github/workflows/code-quality.yml .github/workflows/pr-size-labeler.yml` (did main change the workflows since the PR branched). Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode". Where: allowed_tools() in bin/checkpass.py; its prompt (no "no git -C" line, unlike the review's). Per DECISIONS "A background session's allowed list stays tight": a plain pr-watch command (e.g. checks-runs <workflow> printing its last runs on all branches, and main's workflow-file history in checks-start) or the exact read spellings (Bash(gh run view <n> --repo *), Bash(gh run list --repo * --workflow *)), and git in its own folder without -C said in the prompt. The label "Background review of" is "A failing-checks pass may not read its own PR with gh pr view, and the refusal is filed as a background review's.", not this item. Test: checkpass.allowed_tools() or its commands cover each of the four reads; no Errors record for them.

7. **test_components.Components.test_a_teammates_comment_shows_your_sessions_word_its_reply_with_post_and_counts_in_the_result fails on v1.107.1.** *(S · bug)* Found by the tests job, the full suite on release v1.107.1 (2026-10-07 18:33), and it fails alone too. First error: AssertionError: Lists differ: […. Alone: `tests/run.sh test_components.Components.test_a_teammates_comment_shows_your_sessions_word_its_reply_with_post_and_counts_in_the_result`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

8. **test_docs.Docs.test_each_page_says_what_it_covers_and_links_back_to_the_readme fails on v1.107.1.** *(S · bug)* Found by the tests job, the full suite on release v1.107.1 (2026-10-07 18:33), and it fails alone too. First error: AssertionError: '](../../../README.md)' not found in '# Logs\n\nThe full r…. Alone: `tests/run.sh test_docs.Docs.test_each_page_says_what_it_covers_and_links_back_to_the_readme`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

9. **test_app.Unbuilt.test_nothing_it_runs_writes_into_the_app fails on v1.108.0.** *(S · bug)* Found by the tests job, the full suite on release v1.108.0 (2026-10-08 02:53), and it fails alone too. First error: AssertionError: Lists differ: ['/private/var/folders/8n/6580jfnn489d6hxh[178 chars]ket'] != []. Alone: `tests/run.sh test_app.Unbuilt.test_nothing_it_runs_writes_into_the_app`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
10. **test_components.Components.test_a_working_hours_time_steps_its_hour_or_its_minutes_with_the_arrows fails on v1.108.0.** *(S · bug)* Found by the tests job, the full suite on release v1.108.0 (2026-10-08 02:53), and it fails alone too. First error: browser.BrowserError: TypeError: Cannot read properti…. Alone: `tests/run.sh test_components.Components.test_a_working_hours_time_steps_its_hour_or_its_minutes_with_the_arrows`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
11. **test_docs.Docs.test_every_link_lands_on_a_page_a_picture_or_a_heading_that_exists fails on v1.108.0.** *(S · bug)* Found by the tests job, the full suite on release v1.108.0 (2026-10-08 02:53), and it fails alone too. First error: AssertionError: 'the-controls-row' not found in {'notifications', 'on-t…. Alone: `tests/run.sh test_docs.Docs.test_every_link_lands_on_a_page_a_picture_or_a_heading_that_exists`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
12. **test_kit.TheAppsHost.test_the_errors_feature_is_plugged_in fails on v1.108.0.** *(S · bug)* Found by the tests job, the full suite on release v1.108.0 (2026-10-08 02:53), and it fails alone too. First error: AssertionError: {'err[22 chars]minutes': 30}, 'auto_merge': {'on': False, 'method': 'squash'}}…. Alone: `tests/run.sh test_kit.TheAppsHost.test_the_errors_feature_is_plugged_in`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
13. **test_native.Served.test_the_hand_is_for_links_only fails on v1.108.0.** *(S · bug)* Found by the tests job, the full suite on release v1.108.0 (2026-10-08 02:53), and it fails alone too. First error: AssertionError: Lists differ: ['.mergedlist details.molder > summary { l[100 chars]; }'] != []. Alone: `tests/run.sh test_native.Served.test_the_hand_is_for_links_only`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
14. **test_pages.Pages.test_the_pills_menu_by_keyboard_closes_and_stays_on_a_phone fails on v1.108.0.** *(S · bug)* Found by the tests job, the full suite on release v1.108.0 (2026-10-08 02:53), and it fails alone too. First error: AssertionError: 345 != 320 : nothing scrolls sideways. Alone: `tests/run.sh test_pages.Pages.test_the_pills_menu_by_keyboard_closes_and_stays_on_a_phone`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
15. **When a lower PR of yours merges, PR Watch moves the PR above it onto main and its note says "merged".**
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
16. **A failing-checks pass may not save a whole failed log to a file or put --repo after --log-failed.** The pass's one log read, Bash(gh run view * --log-failed), matches only when --log-failed ends the command, so a session that adds --repo after it or saves the log with > is refused and goes without the whole log. *(S · bug)* Errors record 02ca1e071d3e (2026-10-08 08:34, filed as "Background review of … #74", https://github.….com/…-…/…-svc-…/pull/74): "a step was refused: gh run view 405552 --log-failed --repo …-…/…-svc-… > /private/tmp/claude-…/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-74/c0a5553a-…/scratchpad/pr-405552.log". The session was the "Investigate the failing checks" pass (session c0a5553a-85da-4b4a-9295-19ad920b624c, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-74/c0a5553a-85da-4b4a-9295-19ad920b624c.jsonl). The call had its " — to <why>" description ("Save the PR run's failed log to scratchpad — to see the test order and the NFR timings"); Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode". It had used checks-log for main's run 404991 fine. Where: allowed_tools() in bin/checkpass.py ("Bash(gh run view * --log-failed)") and PROMPT there ("a whole failed log: gh run view <run> --log-failed as written"; it says no ;, &&, |, $(...) but not no > and no --repo). A whole log is long, so wanting it in a file to Grep is natural. Fix, per DECISIONS "A background session's allowed list stays tight": a checks-log option that writes the whole failed log to a file in the pass's own folder and prints its path (Read and Grep then work on it), or the prompt saying exactly "gh run view <run> --log-failed, nothing after it, no > (the folder's repo is used)". The same session's gh run list --workflow refusal (record b40c1c533ed2) is "A failing-checks pass may not list a workflow's runs, see a run's summary or read git log in its folder."; the "Background review of" label is "A failing-checks pass may not read its own PR with gh pr view, and the refusal is filed as a background review's."; neither is this item. Test: the checks pass's list or commands give a whole failed log in a file it can Grep; the prompt names the one spelling; no Errors record for it.
17. **The theme menu and Settings' Mode match their accepted look.** *(S · bug)* The maintainer (2026-10-08), on v1.112.0's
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
18. **The stage ring and its dot are one SVG; the glow is an SVG filter.** *(S · bug)* The maintainer (2026-10-08), on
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
19. **A failing check's pass says "slower since <commit>" when a timing test climbs, and main's runs show every attempt.**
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
20. **The review cannot answer your session about a finding it has already recorded as fixed.** threadreply.py knows only the open findings, so when a pass moves a finding to "fixed" before the review answers your session's message about it, the answer is refused and never reaches your session. *(S · bug)* Errors record 5b60f76037cf (2026-10-08 10:02, reported by the review session pr-watch-…-89, https://github.….com/…-…/…-svc-…/pull/89): "threadreply.py … 89 f2 fails: 'no finding f2; its findings: none'. self-end recorded f1 and f2 as fixed, so the branch session's message about f2 cannot be answered and it gets no reply." What happened (talk.json, …#89): at 09:59:14 the private review at db9a13f gave f1 and f2 (both on the description); at 10:00:04 your session answered each ("Took it. Description edit, no push" on f1; "Already fixed before your read landed" on f2); at 10:01:36 a new pass at the same head recorded "0 new, 2 fixed" and moved both into 89.json's "fixed"; the review, reopened to answer the f2 message, ran `threadreply.py … 89 f2` and was refused. The fixed count was right (both were fixed in the description), so this is not "A pass that leaves out an earlier finding marked not relevant counts it as fixed, so it comes back as new.". Where: ids_of() in bin/threadreply.py builds `known` from the review's "findings" only, and reply()'s refusal lists only those; RULES in bin/threadreview.py tells the review to answer every finding with "{reply} {repo} {pr} <id>". Fix: ids_of() also knows the ids in the review's "fixed" (an answer about a fixed finding is still an answer), and the refusal names open and fixed ids. Comment ids (c<n>) and a message that names no id are "The review cannot answer your session about a teammate's comment fixed locally: threadreply.py takes only its own finding ids.", not this item. Test: reply() with an id that sits only in "fixed" (findings empty) keeps the message and returns 0; an id in neither still exits 1.
21. **test_app.Source.test_the_menu_bar_icon_says_shut_down_in_its_corner_and_greys_in_manual fails on v1.115.0.** *(S · bug)* Found by the tests job, the full suite on release v1.115.0 (2026-10-08 14:14), and it fails alone too. First error: AssertionError: 'let state = off ? "shut down" : nil' not found i…. Alone: `tests/run.sh test_app.Source.test_the_menu_bar_icon_says_shut_down_in_its_corner_and_greys_in_manual`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
22. **test_changed.Changed.test_a_features_file_runs_its_own_tests_its_older_module_those_that_import_it_and_the_guards fails on v1.115.0.** *(S · bug)* Found by the tests job, the full suite on release v1.115.0 (2026-10-08 14:14), and it fails alone too. First error: AssertionError: Lists differ: ['err[20 …. Alone: `tests/run.sh test_changed.Changed.test_a_features_file_runs_its_own_tests_its_older_module_those_that_import_it_and_the_guards`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
23. **test_decisions.FailureLog.test_once_then_every_30_min_then_recovered_once fails on v1.115.0.** *(S · bug)* Found by the tests job, the full suite on release v1.115.0 (2026-10-08 14:14), and it fails alone too. First error: AssertionError: Lists differ: ['202[76 chars]om', "2026-10-08T11:03:29Z paused:…. Alone: `tests/run.sh test_decisions.FailureLog.test_once_then_every_30_min_then_recovered_once`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.
24. **The check for personal or company words fails on the writing-std skill.** *(S · bug)* Every full suite since v1.112.0 fails "no personal or company strings in tracked files" at skills/writing-std/SKILL.md:248: the rule on writing in a colleague's language lists "…" among its domain words, and that word is on the check's list. The tests job never queued it: each run had more than 8 failures and this one came after the first 8. Replace the company's domain words in that rule with neutral ones (an example that keeps the point: domain words stay as the team says them, never translated), and look for others the check would catch in skills/. The skill is also installed and edited by other sessions: change the installed copy the same way, or the next take-in brings the word back.
25. **A private pass may not list a repo's CI runs with gh run list, so it cannot check a description's claim about past runs.** The private review's list has gh run view but not gh run list, so a text pass was refused the read it needed to check "failed 3 of the 8 CI runs since #79". *(S · bug)* Errors record c21e1bcb0985 (2026-10-07 15:29, filed as "Background review of … #74", https://github.….com/…-…/…-svc-…/pull/74): "a step was refused: gh run list --repo <owner/repo> --limit 30 --json databaseId,headSha,headBranch,event,status,conclusion,createdAt,attempt". The session was the private text pass on your own PR ("Check the title and description of your own PR 74 … in private mode", session 399ac983-baa0-4d18-9c85-44613a3fd0a1, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-74/399ac983-baa0-4d18-9c85-44613a3fd0a1.jsonl). The call had its " — to <why>" description ("List recent CI runs — to check \"the test has failed 3 of the 8 CI runs since #79\""); Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode". The pass went on and recorded 0 findings, so that claim went unchecked. Where: allowed_tools() in bin/selfreview.py (gh pr view/diff/checks/list and Bash(gh run view *), no gh run list) and its prompt line "Only read-only GitHub commands are allowed (gh pr view, diff, checks and list, gh run view)". Per DECISIONS "A background session's allowed list stays tight": add the exact read, Bash(gh run list *), to the list and the prompt line. The "Background review of" label is item "A failing-checks pass may not read its own PR with gh pr view, and the refusal is filed as a background review's." (refused() in bin/background.py), not this one. Test: selfreview.allowed_tools() covers `gh run list --repo <owner/repo> --limit 30 --json <fields>`; no Errors record for it.

26. **The review cannot answer your session about a teammate's comment fixed locally: threadreply.py takes only its own finding ids.** When your session fixes a GitHub comment locally, pr-watch asks the review to read that work, but the review's one answer command refuses every id it has, so its "ready to push" never reaches your session. *(S · bug)* Errors record 4c59192c842e (2026-10-07 18:19, reported by the reopened review of trading PR 190, https://github.….com/…-…/…-trading/pull/190): "threadreply.py refuses every id when the PR's private review has no findings (all: 'no finding all; its findings: none'; f2, fixed: 'no finding f2'), so the review cannot send 'ready to push' to the branch session after localreview.py read of a staged fix for a GitHub comment". What happened (talk.json, trading#190): at 18:18:39 ask_review() in bin/teamcarry.py sent the review READ_IT, "fixed locally c14628, jordan-park's comment on GitHub at …KafkaTestHelper.java:299 (not one of your findings) … read the local work again before the push", with ids []; the review reopened, ran localreview.py read (record "local" at 18:18:46), and could not reply; at 18:19:07 Auto-push's offer (bin/fixpush/words.py OFFER) still went out, so the push was not blocked, only the review's own words were lost and an Errors record was raised. Where: ids_of() in bin/threadreply.py knows only the private review's "findings" ("all": open ones only, None when none), while RULES in bin/threadreview.py tells the review to answer with "{reply} {repo} {pr} <id>" and say "ready to push" with the reply. Fix: let threadreply.py take the comment's id (c<n>, the ids teamcarry tells) or reply with no id on a message that names none, and say in RULES how to answer a comment fixed locally. Test: reply() with a told comment id, and with the private review's findings empty, keeps the message and returns 0; an unknown id still exits 1.

27. **A reopened review window may write the push threadread.py start handed it, though a review of that push waits in the queue.** threadread.py start gives a reopened review's window a newer push to read and its file to write, then the Write hook refuses that file because a review of the same push is queued, so the reading the window was told to do cannot be saved. *(S · bug)* Errors record 09868bfc4b67 (2026-10-08 13:24:52, warning, reported by the review session pr-watch-…-90-reopened): "… PR 90: threadread.py start … 90 handed this session the push 754590f and the file 90.talk.new.json to write, but the Write hook (background.py why) then refused that file: a newer review of 754590f is queued and this session is about b24e6ce. The two disagree on who reviews the p…", https://github.….com/…-…/…-svc-…/pull/90. The window was opened for b24e6ce (reopened.json); threadread.py start let it read 754590f (it refuses only while a private review runs, not while one is queued), and once recorded that reading is meant to take the queued pass for 754590f off the queue (drop_queued()). But newer_refusal() in bin/background.py counts that same queued pass as "a newer review" and refuses every change from the reopened session, its own <pr>.talk.new.json included. Where: start() and runs() in bin/threadread.py, newer_refusal() in bin/background.py (its queue.json branch), the hook call near line 2301. Fix: the two agree on one rule: a reopened window that threadread.py start handed a push may write its own thread files (readsnow.THREAD: <pr>.talk.start.json, <pr>.talk.new.json) while the only newer review is the queued one for that same head; or threadread.py start refuses (exit 3, with why) when the hook would refuse. Test: a reopened session at head A, a private review of head B queued, threadread.py start hands it B; its Write of <pr>.talk.new.json is not refused, threadread.py end records it and the queued pass for B leaves the queue; a change to any other file from that session stays refused.

28. **A background review may not read a file inside a dependency jar, so it cannot check the platform library version the service uses.** The review's list has no read of a jar in the local Maven folder, so `unzip -p <jar> <entry>` is refused and the review goes without what that pinned library version really ships. *(S · bug)* Errors records dcdc3ca0d14e (2026-10-08 13:22:51, background reviews: "Background review of … #91: a step was refused: unzip -p /Users/…/.m2/repository/acme/api/common-cloudevents/1.6.0/common-cloudevents-1.6.0.jar META-INF/spring/org.springframework.boot.autoconfigure.AutoConfiguration.imports") and 66586cc07140 (13:22:44, reported by the review session pr-watch-…-91: "Background pass could not read a dependency jar: 'unzip -p <jar> <entry>' is not on the allowed list, so the platform library version the service uses could not be checked"), both https://github.….com/…-…/…-svc-…/pull/91; one refusal filed twice. The session was the review of … #91 (session 893a6e01-fde7-44d8-b8b3-a3f93123664c, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-91/893a6e01-fde7-44d8-b8b3-a3f93123664c.jsonl). It found the jar with Glob in ~/.m2/repository (allowed), then ran the unzip with its " — to <why>" description ("Read the auto-configuration list inside the platform cloudevents 1.6.0 jar — to see which configurations the service's version registers"); Claude Code refused it in don't-ask mode. The review approved at 325436f but told the author it could not confirm that point. The reference repos are read at latest main, so they cannot answer for an older pinned version (1.6.0 here); the jar is the only source. Where: allowed_tools() in bin/background.py (Skill, Read, Grep, Glob, gh, git, its scripts; no unzip) and the review prompt. Fix, per DECISIONS "A background session's allowed list stays tight": a plain read-only pr-watch command (e.g. jar-entry <jar under ~/.m2/repository> <entry>, printing one entry, or listing entries with no entry given) on the list and named in the prompt, or the exact spelling Bash(unzip -p <home>/.m2/repository/* *) in each spelling of the home path (no unzip that extracts). Test: allowed_tools() or a pr-watch command covers `unzip -p ~/.m2/repository/<group>/<artifact>/<version>/<artifact>-<version>.jar <entry>`; a path outside ~/.m2/repository and unzip without -p stay refused; no Errors record for it.

29. **The answer clock reads your session's old replies as owed on the review's new findings of the same id.** A new review numbers its findings from f1 again, and the clock matches your session's replies by id only, so replies about earlier, fixed findings make the new ones "wait for the review's answer", remind the review with no message text, and turn red at once. *(S · bug)* Errors record 991e73be23d4 (2026-10-08 13:48:12, warning, reported by the review session pr-watch-…-90): "… PR 90: Message brought to the review window says the dev session's message on f1, f2, f3 waits since 09:33 UTC, but the message text itself is not included, and neither 90.json nor localreview.py read shows it; the review cannot answer what it never saw. 09:33 UTC is also before the revie…", https://github.….com/…-…/…-svc-…/pull/90. What happened (talk.json and actions.log, …#90): at 09:33:28 your session replied on f1 and on f2, f3, f4 (old findings, all fixed by 13:27:47, "Fixed: f1, f8"); at 13:47:21 a title-and-description pass at 754590f gave three new findings, again f1, f2, f3; at 13:47:26 the clock logged "reminded the review of f2, f3 and f1 (no answer in 10 min)" and "stuck, the review has not answered f2, f3 and f1" five seconds after they were made, and sent the nudge "f2, f3 and f1: the dev session's message wait for your answer since 09:33 (UTC). Answer it with the reply command, as before." The review answered each "Your message did not reach me. Please send it again", and those replies went to your session as noise. Where: waiting() in bin/thread/record.py keys the last reply per finding id over the whole log; open_now() and tick() in bin/answerclock.py keep the ids open now, so a reused id brings old replies back; REMIND_REVIEW carries no message text. Fix: a reply counts as waiting only for the finding it was about (a reply older than the result that made the finding open now, or than the finding's own first telling, is not owed on it); the nudge to the review quotes the waiting message (or says where to read it). Tests: replies on f1–f3, those fixed, then a new pass gives new f1–f3: nothing is owed, no nudge, no red; a reply on the new f1 left unanswered 10 min is nudged with its text.

30. **The card's session line says a closing time already past while the review's window waits to answer your session.** *(S · bug)* Found by the build of "A review's window never closes while it owes your session an answer" (2026-10-08): since that build, a finished private review's window that owes your session an answer stays open past `stay_open_minutes`, but its card's session line (dashboard/ui/sessionline/, `closesAt` from bin/background.py and dashboard/sessionsheet.py) still says "review done · open for questions until 10:30" at 12:00. Fix: while the window owes an answer (bin/reviewowes.py, sessionend.owes()), the line says "review done · open until it answers your session", and the Sessions sheet's row says the same instead of a time. Tests: a held window's card line and Sessions row name no past time; one that owes nothing keeps its time.

31. **test_components.Components.test_the_gallery_shows_every_state_of_every_component_in_every_theme fails on v1.117.2.** *(S · bug)* Found by the tests job, the full suite on release v1.117.2 (2026-10-08 17:33), and it fails alone too. First error: AssertionError: Lists differ: ["rules · the mockup's rule…. Alone: `tests/run.sh test_components.Components.test_the_gallery_shows_every_state_of_every_component_in_every_theme`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

32. **A background review may not read a public spec page with WebFetch, so it cannot quote the rule it cites.** The review's list has no WebFetch, so a review that wanted the OpenAPI page's exact words was refused and posted its finding from memory, asking the author to confirm. *(S · bug)* Errors record a4d83c6e8301 (2026-10-08 14:37:43, warning, background reviews): "Background review of auth #225: a step was refused: WebFetch" (https://github.….com/…-…/…-auth/pull/225). The session was the review of auth #225 (session 40a92243-ccbb-4722-a97b-c9dd913aaee1, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-auth-225/40a92243-ccbb-4722-a97b-c9dd913aaee1.jsonl). At 14:35:22 it called WebFetch on https://swagger.io/docs/specification/v3_0/describing-parameters/ ("Quote exactly what this page says about header parameters named Accept, Content-Type or Authorization in OpenAPI 3.0, and what to use instead"); Claude Code answered "Permission to use WebFetch has been denied because Claude Code is running in don't ask mode". It said "Can't fetch the web from here, so I'll rest the finding on the OpenAPI spec text and ask the author to confirm in Swagger UI", and posted one comment (use a bearer security scheme instead of an Authorization header parameter). The record's detail is only the tool name, not the URL, so Errors cannot show what was looked up. Where: allowed_tools() in bin/background.py (Skill, Read, Grep, Glob, gh, git, its scripts; no WebFetch) and the review PROMPT there (says nothing about the web); refused_steps() in bin/sessionfile.py, which names a non-Bash step by its file_path or path only, so a WebFetch is the bare tool name. Fix, per DECISIONS "A background session's allowed list stays tight": either the exact spellings for the few public spec sites a review cites (WebFetch(domain:swagger.io), WebFetch(domain:spec.openapis.org)), or the prompt says plainly the web is off and a spec rule is cited by its section, so the session does not try; and refused_steps() names a WebFetch by its url and a WebSearch by its query. Test: allowed_tools() covers a WebFetch of the swagger.io page above and refuses another domain, or the prompt names the rule; a refused WebFetch's record detail carries its URL; no Errors record for it.

33. **A My PRs card says which check still runs and since when.** *(S · bug)* The maintainer (2026-10-08): "the PR I
    have is not showing the CI status, all looks green and auto merge is on, but not merged". … #89: its
    required `test` ran 17:24–17:39 and the card showed nothing; only Merge's muted "waits for checks" hinted at it.
    The card's ci keeps only a count of running checks ({"running": 1}). Build: keep each running check's name, its
    start (startedAt) and whether it is required. While a required check runs on a PR of yours, the card's state
    words say "Waits for test" (two or more: "Waits for 2 checks", the names under it), the second line "running
    since 17:24", plus "· then Merge merges it" with Merge on and nothing else open, else "· approved" when approved;
    a blue mark (something moves, nobody acts). Opened: the sentence "Merge merges it when test passes" and one line
    per running check: its name, "running since 17:24", "required", "<n> other checks passed", and Details on GitHub
    (the check's page). Merge's line names it: "waits for test (running since 17:24)". A check that is not required
    and still runs changes nothing (Merge does not wait for it). A failed check shows as today. Today's card gets the
    same words (the line under its title and the merge line) until look A ships; look A's rows follow the mockup.
    Docs and the tour say it. Tests: one required check running gives the words and the merge line; two name both; a
    running check that is not required changes nothing; Merge on and off; a failed one shows as today.
    Confirmed: "yes" (2026-10-08, to: ~/Workspace/pr-watch-tools/mockups/ci-running/ci-running.png).

34. **A skill clash right after an update runs the new skilltalk against the old messenger, and fails after the message went.** pr-watchd runs check_for_update(), which swaps the code, and then imports skilltalk in the same process, so the new skilltalk.py meets the messenger module loaded before the swap. *(S · bug)*
    Errors record 062031f6deb1 (2026-10-08 18:35, warning, updates): "Skill jira-ticket: kept both versions of SKILL.md", yours /Users/…/tickets/.pr-watch/skills/jira-ticket/SKILL.md, the update's SKILL.md.new; no link. The record itself is the expected line (DECISIONS "The installed skills are your copy"), and the clash settled at 18:36. The defect is in actions.log next to it: at 15:35:11Z v1.118.0 -> v1.118.1 swapped the app (this release added messenger.MISSED and its use in skilltalk.py, commit a75005b4); at 15:35:27Z "skill clash jira-ticket/SKILL.md@d6053501c3a8 not followed: module 'messenger' has no attribute 'MISSED'". The message had already gone (the channel file channels/SKILL-jira-ticket-SKILL.md-d6053501c3a8.md has it and the session's SETTLED), so the step failed after send() and before it recorded the ask: the clash was not marked asked, and a session that answered slower could have been asked a second time. Same kind, 2026-10-06 21:21 and 22:01: "background failed: No module named 'channeljoin'" / "'talkcarry'" right after updates (check whether the same path).
    Where: the end of the start in bin/pr-watchd.py (check_for_update() at about line 502, then `import skilltalk` and skilltalk.follow(CONFIG)); messenger is imported earlier in that process. Fix: after an update that swapped the code, this process runs no more steps: it ends (or re-execs, as Check now does with os.execv) and the next start runs skilltalk.follow on the new code throughout. Test: a start whose check_for_update() swaps the code does not call skilltalk.follow in that process; the next start does; a start with no update still follows the clash.

35. **A step a private pass is told not to use, such as git grep, is filed in Errors as a gap in its list.** git grep is kept off a private pass's list on purpose and the prompt points to the Grep tool, yet each try is a warning that says the list lacks the step and to send it to whoever keeps pr-watch. *(S · bug)* Errors records d47fc566c3f9 and 449b705bec80 (2026-10-08 16:18:09, warning, background reviews, https://github.….com/…-…/…-trading/pull/192): "Background review of trading #192: a step was refused: git grep -n -A1 -E "DATASET_(FUTURE_MAPPINGS|UNCHANGED_FUTURE_MAPPINGS|ENDED_AND_LIVE_COMPETITION_MAPPINGS) =" ce76410f0… -- src/test" and "… a step was refused: grep -n -i -E "authoritative|scope|mappings|usage|competitionCount|future|later" <tickets_dir>/…-trading/API-39/API-4424/API-4424.xml"; fix hint REFUSED_HINT ("pr-watch's list of what a background review may run lacks this step: Copy details and send it to whoever keeps your pr-watch"). The session was the private text pass on your own PR trading #192 ("Check the title and description of your own PR 192 … in private mode", session d3d46f0a-b6c8-4d74-a8da-6cff35703523, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-trading-192-d3d46f0a/d3d46f0a-b6c8-4d74-a8da-6cff35703523.jsonl). Its prompt said "not git grep: the Grep tool, or git show <commit>:<path>" and "reading files"; both calls had their " — to <why>"; Claude Code answered "Permission to use Bash has been denied because Claude Code is running in don't ask mode". Within seconds it read the ticket with Read and the datasets with git show, so nothing was lost. Nothing is missing from the list: git grep stays off because its -O<pager> runs a command (selfreview.py's GIT_READS comment, commit 39a6a724), and a Bash grep of a file outside the pass folder is what the Grep tool does. The wrong part is the record: a warning (so the runner's errors loop takes it for triage) whose hint asks to add the step. The "Background review of" label on a text pass is "A failing-checks pass may not read its own PR with gh pr view, and the refusal is filed as a background review's.", not this item. Where: refused() in bin/background.py (every refused step is a warning with REFUSED_HINT), sessionfile.refused_steps(), and the private PROMPT in bin/selfreview.py (names git grep, not a Bash grep of the ticket or record files). Fix, per DECISIONS "A background session's allowed list stays tight" (the list does not grow): refused() tells a step kept off on purpose (git grep; a plain grep, cat, ls or find where the Read, Grep and Glob tools do the same) from a gap, and files it as info with a true hint ("off on purpose: the prompt names the Grep tool; nothing to add"), so Errors still shows it but no one is asked to change the list; the private prompt says "grep: the Grep tool, also for the ticket and the record files". Test: refused() on a log with a refused git grep and a refused Bash grep writes info records with the new hint; a refused step that is a real gap (e.g. gh run list in a private pass) stays a warning with REFUSED_HINT; the private prompt names the Grep tool for grep.

36. **post-replies can post a reply twice: it trusts the last read, not GitHub, for a reply of yours already there.** After Auto-push's push, pr-watch told your session to post its drafted replies though the session had already replied on GitHub, and post-replies would have posted them again because it checks only the last check's read. *(S · bug)* Errors record 5ea7a4e805ed (2026-10-08 16:30:05Z, warning, reported by API-4424-trading, https://github.….com/…-…/…-trading/pull/192): "trading PR 192: Asked to run post-replies for c14681 after the replies were already on GitHub (r14682 under c14681, r14683 under c14680); running it would have posted them twice. post-replies should check GitHub for an existing reply first." Nothing was posted twice: the session did not run it. actions.log: 16:26:34Z the push offer ("… Any PR comment follows your own rules"); 16:29:25Z "your session pushed 7bf0499 as Auto-push told it: fixes c14681; it is told to post its replies to c14681"; 16:29:45Z the message "Now post the replies you drafted …" sent. The session replied by its own rules (words.THREADS: "After the push, reply to each comment that has no reply of yours on GitHub yet") between its push and pr-watch's message, so the cached read still showed the threads unanswered. Where: bin/teamcomments/post.py post() (refuses only on thread.get("answered") from the last read), bin/postreplies.py run() (teamcomments.replies() from said.json), bin/pushseen.py seen() (asks for post-replies without a fresh read). Fix: before the write, post() reads the thread fresh from GitHub (one GraphQL read of its comments) and posts nothing when a reply of yours is newer than the teammate's last comment, marking it answered and saying "a reply of yours is there already"; pushseen's message names only the threads still without a reply of yours at that read. Test: post-replies on a thread whose cached read says unanswered but GitHub has your reply posts nothing and says so; a thread with no reply still posts once; Post on the card takes the same check.

37. **A PR found at a repo's first look says its review starts at the next push, not "review: auto".** *(S · bug)* The
    maintainer (2026-10-08), after adding a repo whose two open PRs a rule gives Comments only: "with ... disabled
    autoreview, why it is not starting, if higher overrides?". The rules were right (a new push gets an automatic
    Comments only review); the first look at a newly watched repo reviews nothing by itself (events.log: "review:
    notify only (first look)"), but the card said "review: auto". Build: a PR whose last event is the first look, with
    no push since, says "review: from the next push (repo just added)" where it said "review: auto", and its Review now
    stays as it is. Once a push or a new event comes, the card says what the rules say, as today. Tests: a first-look
    PR's card line; after a push the line follows the rules; Review now on a first-look PR still starts a pass.
    Confirmed: "ok" (2026-10-08, to: "the card says 'review: from the next push (repo just added) · Review now starts it'").

38. **localreview.py read skips a folder whose branch holds your session's fix but has another branch checked out, and reads a stale folder as "no change".** When your session commits its fix on the PR's branch in your clone and that clone then moves to another branch, the review reads PR Watch's own dev worktree, still at the head reviewed, says "no change" and must trust your session's word. *(S · bug)* Errors record 474174b61011 (2026-10-08 16:50, warning, reported by the review session pr-watch-trading-193, https://github.….com/…-…/…-trading/pull/193): "localreview.py read trading 193 reads .dev/trading-193 and says 'no change', but the branch session committed its fix dc87fa8 on feature/API-4673 in ~/Workspace/…-trading (now checked out on feature/API-4672). The review could not read the local fix and had to trust the diff". What happened: talk.json trading#193 "folders" is [your clone ~/Workspace/…-trading, <state_dir>/checkouts/.dev/trading-193]; the clone's refs/heads/feature/API-4673 is dc87fa8 (an amend of 617e8bb on 5abb8b5) but its worktree is on feature/API-4672, so checkout() in bin/localreview.py dropped it ("is on feature/API-4672, not on the PR's …"); .dev/trading-193 is on feature/API-4673 at 617e8bb, clean, so read() printed "no change against the head reviewed"; actions.log 16:49:56 "I mark it once I can read dc87fa8; it is not in .dev/trading-193". Where: checkout() and read() in bin/localreview.py (folders() order, the branch check via devsession.branch_of()). Fix: in each known folder, a local branch of the PR's name whose tip is not the head reviewed is the work: read it with `git diff <head> refs/heads/<branch>` (committed work only) when that branch is not checked out there, and prefer a folder whose branch moved over one still at the head; when no folder has the work, say which folders were looked at and where each branch sits, never a bare "no change". Test: a clone with the branch amended but another branch checked out, plus a clean worktree at the head: read returns the amended diff and its patch id; only the clean worktree: "no change" names it.

39. **Settings' Groups show each group's whole name, not its first 70 px.** *(S · bug)* The maintainer (2026-10-08),
    a screenshot of Settings › Repos & rules › Groups: "…-dotnet" and "…-java" show as "…-d" and
    "…-ja". The name is an input with `width: 70px; min-width: 70px; field-sizing: content`
    (dashboard/ui/rulegroups/rulegroups.css): an explicit width wins over field-sizing in every engine, and the app's
    WebKit view may not support field-sizing at all. Build: the names take one column as wide as the longest name
    (at least 70 px, at most about a third of the row; past that, an ellipsis and the whole name on hover), set from
    the names themselves (no field-sizing), and it follows a rename as you type; the member line and the opened member
    list start at that column. Tests: a 14-letter name shows whole; the longest name sets the column for all; a long
    rename widens it; a name past the limit ends in an ellipsis with the whole name on hover.

40. **A rule's word pickers open their list as wide as the widest name in it.** *(S · bug)* The maintainer (2026-10-08),
    on Settings › Repos & rules: "also dropdowns for the rules cut off names, should be to the width of the widest
    name". A rule reads as a sentence whose words are pickers (dashboard/ui/wordpick/): a typed word (a login or a
    group, "PRs by ___") is an input as wide as the word it shows ("anyone"), with a datalist taken on focus, and the
    app's WebKit sizes that list to the input, so longer logins and group names are cut. Build: while a picker is open
    or being typed in, its box, and so its list, is as wide as its widest choice (measured in the page's font, capped
    at the row's width); closed, the sentence shows the word as today. The same for the select pickers (repo, level,
    approval) wherever their menu comes out narrower than a choice. Tests: a picker with a 22-letter login opens a list
    that shows it whole; closed, the word keeps its width; a phone-width row caps the list at the row.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **PR Watch keeps a log of what moved: merges, approvals, closed PRs, checks going red or green, your own PRs.**
   *(M · feature)* The first part of the pulse page (round 3, ~/Workspace/pr-watch-tools/specs/layouts.md "Round 3";
   the maintainer, 2026-10-08: "B, I want main's CI" to ~/Workspace/pr-watch-tools/mockups/pulse/pulse.png panel B).
   events.log misses merges, approvals with no text, closed PRs, a check going green again and your own PRs, so the
   page's "Since 09:10: 2 merged · 1 went red" and its Today list cannot be built from it. Build: at each check,
   write those moves to <state_dir>/pulse.log (one JSON line: time, repo, PR, kind, who; kinds new, pushed, reviewed,
   approved, merged, closed, red, green), a file of its own so no new line can start a review (several parts read
   events.log). Kept 14 days. Read through one function the page will use (today's lines, and the counts since a
   time). Nothing visible yet. Tests: each kind is written once per move, not at every check; a merge seen after a
   restart is written once; lines older than 14 days go; events.log is unchanged.
   Confirmed: "B, I want main's CI" (2026-10-08, to: ~/Workspace/pr-watch-tools/mockups/pulse/pulse.png panel B).
2. **PR Watch reads main's own CI in each repo: green, or red since when and which check.** *(M · feature)* The second
   part of the pulse page (the maintainer, 2026-10-08: "B, I want main's CI" to
   ~/Workspace/pr-watch-tools/mockups/pulse/pulse.png panel B). Today main's runs are read only inside a
   failing-check pass. Build: at each check, one read per repo of the check runs on its default branch's newest
   commit (with the ETag the other reads use, so an unchanged main costs no rate), kept with the repo's card data:
   state (green, red, running), since when it went red, the failing check's name and its page. A red main is written
   to pulse.log ("main went red", "main green again"). Nothing visible yet but that log line. Tests: green, red with
   the check named, running; "red since" keeps the first red time across checks; an unchanged main reads from the
   ETag; a repo whose read fails keeps its last state and says so.
   Confirmed: "B, I want main's CI" (2026-10-08, to: ~/Workspace/pr-watch-tools/mockups/pulse/pulse.png panel B).
3. **One look across the app: each section one surface, PRs as rows, slim switches.** *(L · polish)* The maintainer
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
4. **Long bands fold to one-line rows by themselves.** *(M · feature)* The maintainer (2026-10-08) picked it from the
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
5. **The pulse page: a view-only page for a second screen, live.** *(M · feature)* The maintainer (2026-10-08) picked
   panel B of ~/Workspace/pr-watch-tools/mockups/pulse/pulse.png ("B, I want main's CI"), after round 3 of the layouts
   investigation (~/Workspace/pr-watch-tools/specs/layouts.md, "Round 3"). Builds on the two items before it (the
   pulse log, main's CI) and on look A (rows on one surface). Build: the dashboard at #pulse, wide, no buttons,
   updated live by the page's stream. On top "Since 09:10: 3 new · 5 pushed · 4 reviewed · 2 merged · 1 went red"
   (since your last visit to the dashboard on this Mac; the first visit of the day counts from the working hours'
   start); each word lists its PRs. Left, Today: one row per move from the pulse log, newest first, icon, "orders
   #312 approved by you", time. Right, Repos: one line per repo, "main green · 2 open · oldest 4 h", "main red since
   14:02 · 4 open · 1 red" in red; then Waiting longest: the 3 PRs with no move for the longest, "auth #225 · author's
   turn · no move 3 d". A click on a line opens its card in the dashboard. On the phone the parts stack in one column.
   A link to it in the dashboard's header. Docs and the tour say it. Tests: each part from a fixed log and cards;
   the counts since a visit; live update on a new log line; a click opens the card; the phone's one column.
   Confirmed: "B, I want main's CI" (2026-10-08, to: ~/Workspace/pr-watch-tools/mockups/pulse/pulse.png panel B).
   Pinned: after "One look across the app: each section one surface, PRs as rows, slim switches."
6. **Move-out: health into a plugin.** *(S · feature)* The plugin architecture's next step (spec
   `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
   development speed, remove coupling, independent components can be tested and developed independently and in
   parallel", "yes to all"). Health (the health check, bin/claudelogin.py, presence.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
   takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
   no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
   pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
   docs and suite stay green; the item says how long its tests take.
   Confirmed: "yes to all" (2026-10-06).

7. **Move-out: my PRs into a plugin.** *(M · feature)* The plugin architecture's next step (spec
   `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
   development speed, remove coupling, independent components can be tested and developed independently and in
   parallel", "yes to all"). Your PRs' private reviews and Auto-fix (bin/selfreview.py, selfstart.py, selfrecheck.py, selfcriteria.py, selfdescribe.py, selfcarry.py, passfound.py, behind.py, autofix.py, localreview.py, dashboard/mine.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
   takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
   no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
   pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
   docs and suite stay green; the item says how long its tests take.
   Confirmed: "yes to all" (2026-10-06).

8. **Move-out: rebase into a plugin.** *(M · feature)* The plugin architecture's next step (spec
   `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
   development speed, remove coupling, independent components can be tested and developed independently and in
   parallel", "yes to all"). Auto-rebase and conflicts (bin/rebase.py, rebasenow.py, rebasestack.py, localbranch.py, rangediff.py, pushcarry.py, conflicts.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
   takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
   no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
   pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
   docs and suite stay green; the item says how long its tests take.
   Confirmed: "yes to all" (2026-10-06).

9. **Move-out: cards into a plugin.** *(M · feature)* The plugin architecture's next step (spec
   `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
   development speed, remove coupling, independent components can be tested and developed independently and in
   parallel", "yes to all"). The cards' read of GitHub (bin/cardread.py, authors.py, ticketkey.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
   takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
   no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
   pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
   docs and suite stay green; the item says how long its tests take.
   Confirmed: "yes to all" (2026-10-06).

10. **Move-out: settings into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Settings, rules and switches (bin/listrules.py, switchhelp.py, the settings parts of setup.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

11. **Move-out: updates into a plugin.** *(M · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). Updates (bin/update.py, ghreleases.py, jobfiles.py, jobwait.py, skillsync.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

12. **Move-out: reviews into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The background reviews (bin/background.py, review-status.py, passloop.py, passcard.py, passmark.py, reviewsteps.py, reviewactions.py, readsnow.py, startsoon.py, switchoff.py, sessionend.py, rogue.py, sessionhistory.py, sessionmemory.py, reviewmodels.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

13. **Move-out: the watcher into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The watcher (bin/pr-watchd.py, watch-prs.py): its cycle becomes the host's check hook, its parts the features' becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

14. **Move-out: the server's routes into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). dashboard/server.py: each feature's routes in its folder (routes.py), the server a router that mounts them becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

15. **Move-out: the dashboard's pages into a plugin.** *(L · feature)* The plugin architecture's next step (spec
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
