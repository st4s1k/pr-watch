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

Next: With no dev session, PR Watch's own session fixes and pushes a PR's settled fixes, part 3: its fixed command list
Next bug: A check GitHub does not require gets no failing-check pass, and no pass ever suggests splitting a PR.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **A check GitHub does not require gets no failing-check pass, and no pass ever suggests splitting a PR.** *(S · bug)* Reported 2026-10-12 by the session API-4766-trading on trading #198: twice (at heads 632ff63 and cfb7cb7) the failing-check pass suggested splitting #198 to turn the PR size labeler green. The maintainer's rule: the size check is advisory, a PR is never split over it (DECISIONS "A check's pill is red when GitHub requires it, amber when not": "CI red should ignore PR size labeler, its non blocking"; the pr-review skill: a check GitHub does not require is no finding). What happens: look() in bin/checkpass.py queues a pass for every failing check, "required or not"; its prompt only says "A check that is not required does not block the merge: say so", so the session still writes a Suggestion, and for a size check that is a split. Fix: look() queues no pass for a check whose `required` is false (the card's amber mark already says it does not block; its event line stays); a PR whose failing checks are all not required gets no pass at all; checks-start names only the required ones. The prompt says "Never suggest splitting the PR, whatever the check fails on." The Failing checks section on others' PRs lists only required checks. Tests: a PR with only the labeler failing gets no pass and no section; a PR with test and the labeler failing gets one pass that names test only; the prompt holds the no-split line.
   Confirmed: the maintainer, 2026-10-12: "yes" (to: no pass for a check GitHub does not require, never a split).
2. **The review reads only the fix your session's reply names: its diff, or the folder it says; PR Watch stops guessing where your fix is.** *(M · bug)* "The review cannot find your session's local fix" came 6 times from 2026-10-08 to 2026-10-12 (trading #193, #195, #196 twice, #197; errors-history.log), 4 of them after v1.132.2 ("skips a folder on another branch"), each time from a new place: another branch, a scratch `git clone --local`, a worktree the session made itself, a diff only. folders(), look() and older() in bin/localreview.py guess: the folders PR Watch once told the session, then the repo's own clone, its branches' reflogs. The session that made the fix is never asked, so every new place needs one more patch (the queued "reads your session's fix in a worktree of the repo's clone" is dropped for this item). The maintainer, 2026-10-12, asked for "the real cause and a real fix", then "yes queue it" to this. Build it on "The review reads the fix your session sent as a diff when no folder holds it" (building since 11:48): keep its reading of a sent diff (patch id from `git patch-id --verbatim`, the changed lines from its hunks). Expected: a reply that says fixed locally (`pr-watch-ctl.sh reply … --diff <file>`, or new `--folder <path>`) carries the fix: with --folder, bin/threadreply.py checks there and then that the folder is a clone or worktree of the PR's repo with the PR's branch checked out (or its copy of the branch moved off the reviewed head) and keeps the folder; with neither, it uses the folder the command runs in under the same check. When the check fails, the reply is refused at once in your session: "Say where the fix is: --folder <your worktree> or --diff <file>", so the session that knows answers, and nothing reaches the review. `localreview.py read` then reads only what the newest such reply names (that folder now, or that diff), records which in the read, and folders(), look() and older() go with their "not a clone"/"on another branch" words. Auto-fix's own session passes its worktree with --folder by itself. The skills pr-fix (and the message's ANSWER words in bin/devtell.py) say to name the folder or send the diff. The safety stays: a push counts as reviewed before the push only when its patch id is the one read. Where: bin/threadreply.py, bin/localreview.py, bin/threadreview.py's RULES line, bin/devtell.py, skills/pr-fix/SKILL.md, and the DECISIONS entry "Review before the push" ("in the folder your session sits in (one pr-watch told…, else the repo's folder)" becomes "in the folder or the diff your session's reply names"), with a Then line; its Why already says "my session can tell the reviewer where the local repo is". Tests: a reply with --folder on a worktree on the PR's branch with a staged change: read() reads it, records the folder and the patch id; --diff the same from the diff; a reply from a folder on another branch with neither is refused with the words above; read() never looks at a folder no reply named; a push with the read's patch id moves the review as today.
   Confirmed: the maintainer, 2026-10-12: "yes queue it" (after "what is your opinion and why": the decision's own Why; the guessing loses at every new place; the failure moves to the session that knows).
3. **health.test_api.Contract.test_it_gives_few_functions_each_typed fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: Lists differ: ['cla[68 chars]_pid', 'once', 'ready', 'sessions', 'setup_l…. Alone: `tests/run.sh health.test_api.Contract.test_it_gives_few_functions_each_typed`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

4. **test_changed.Changed.test_a_core_file_runs_the_kits_tests_every_features_and_those_that_import_core fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: False is not true : the updates run b…. Alone: `tests/run.sh test_changed.Changed.test_a_core_file_runs_the_kits_tests_every_features_and_those_that_import_core`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

5. **test_components.Components.test_the_gallery_shows_every_state_of_every_component_in_every_theme fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: Lists differ: ['ticketcard · asks you: co…. Alone: `tests/run.sh test_components.Components.test_the_gallery_shows_every_state_of_every_component_in_every_theme`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

6. **test_harness.CardsFirst.test_the_config_is_the_one_the_started_copy_reads fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: Tuples differ: ('/pr[211 chars]', '/Users/…/Workspace/pr-…. Alone: `tests/run.sh test_harness.CardsFirst.test_the_config_is_the_one_the_started_copy_reads`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

7. **test_layers.Layers.test_the_code_keeps_the_layers fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: Lists differ: ["bin/ticketstart.py:35: tickets.plan: rea[359 chars]api"] != []. Alone: `tests/run.sh test_layers.Layers.test_the_code_keeps_the_layers`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

8. **test_minereview.Dropped.test_a_repo_s_auto_review_off_keeps_review_now_and_automatic_review_off_takes_all fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: KeyError: 'host'. Alone: `tests/run.sh test_minereview.Dropped.test_a_repo_s_auto_review_off_keeps_review_now_and_automatic_review_off_takes_all`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

9. **test_native.Page.test_a_hidden_page_runs_nothing_and_reads_once_when_it_shows_again fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: Lists differ: [True, 1] != [True, 0]. Alone: `tests/run.sh test_native.Page.test_a_hidden_page_runs_nothing_and_reads_once_when_it_shows_again`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

10. **test_native.Page.test_a_page_loaded_hidden_reads_once_when_it_first_shows fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: never true: sources.every(s => s.readyState === 2) && intervals…. Alone: `tests/run.sh test_native.Page.test_a_page_loaded_hidden_reads_once_when_it_first_shows`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

11. **test_native.Page.test_the_logs_sheet_follows_only_while_the_page_shows fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: 1 != 0 : no timer while the page is hidden. Alone: `tests/run.sh test_native.Page.test_the_logs_sheet_follows_only_while_the_page_shows`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

12. **test_pages.Pages.test_automatic_review_sits_on_the_repos_heading_and_greys_the_repos_switches_while_off fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: browser.BrowserError: TypeError: window.answer i…. Alone: `tests/run.sh test_pages.Pages.test_automatic_review_sits_on_the_repos_heading_and_greys_the_repos_switches_while_off`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

13. **test_pages.Pages.test_every_span_reads_s_min_h_d_then_weeks fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: Lists differ: ['18 w'] != ['· 18 w']. Alone: `tests/run.sh test_pages.Pages.test_every_span_reads_s_min_h_d_then_weeks`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

14. **test_pages.Pages.test_the_panel_s_questions_are_menu_rows_under_line_one fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: Lists differ: ['Shu[15 chars]?', '', [['Shut down, let it finish…. Alone: `tests/run.sh test_pages.Pages.test_the_panel_s_questions_are_menu_rows_under_line_one`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

15. **test_pages.Pages.test_steampunk_keeps_its_colours_on_any_mac_with_no_white fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: Lists differ: ['f_merged_keep_p color rgb(255, 255, 255)[41 ch…. Alone: `tests/run.sh test_pages.Pages.test_steampunk_keeps_its_colours_on_any_mac_with_no_white`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

16. **test_pages.Pages.test_my_prs_shows_each_finding_on_its_line_copies_them_as_prompts_and_keeps_the_marks fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: None != 'Review now' : Review now …. Alone: `tests/run.sh test_pages.Pages.test_my_prs_shows_each_finding_on_its_line_copies_them_as_prompts_and_keeps_the_marks`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

17. **test_pages.Pages.test_the_activity_panel_is_readable_in_every_theme fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: 1.0 not greater than or equal to 4.5 : ('color(srgb 0.159373 0.166588…. Alone: `tests/run.sh test_pages.Pages.test_the_activity_panel_is_readable_in_every_theme`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

18. **test_components.Components.test_the_session_name_is_a_menu_on_every_telling_line_and_lists_all_your_sessions fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: Lists differ: [['',[114 char…. Alone: `tests/run.sh test_components.Components.test_the_session_name_is_a_menu_on_every_telling_line_and_lists_all_your_sessions`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

19. **test_pages.Pages.test_a_rules_words_open_our_own_list_as_wide_as_its_widest_choice fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: False is not true : on a phone, every rule's settings …. Alone: `tests/run.sh test_pages.Pages.test_a_rules_words_open_our_own_list_as_wide_as_its_widest_choice`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

20. **test_pages.Pages.test_a_check_drops_its_status_tail_before_any_button_moves fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: Lists differ: [1, ['cup', 'updicon']] != [2, ['cup', 'updicon…. Alone: `tests/run.sh test_pages.Pages.test_a_check_drops_its_status_tail_before_any_button_moves`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

21. **test_pages.Pages.test_go_first_sends_a_card_in_line_to_the_front fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: never true: !!document.querySelector('.minecard [data-revmine]'). Alone: `tests/run.sh test_pages.Pages.test_go_first_sends_a_card_in_line_to_the_front`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

22. **test_pages.Pages.test_undo_last_save_lists_only_what_it_changes fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: Lists differ: [['/api/rules/check', {'config': {'title': 'Test [2004 char…. Alone: `tests/run.sh test_pages.Pages.test_undo_last_save_lists_only_what_it_changes`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

23. **test_pages.Pages.test_send_to_my_session_tells_the_session_on_the_branch_and_a_finding_told_waits_muted fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: never true: /^Sent to your sessio…. Alone: `tests/run.sh test_pages.Pages.test_send_to_my_session_tells_the_session_on_the_branch_and_a_finding_told_waits_muted`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

24. **test_pages.Pages.test_the_bell_turns_notifications_off_and_on_at_once fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: browser.BrowserError: TypeError: window.answer is not a function. Alone: `tests/run.sh test_pages.Pages.test_the_bell_turns_notifications_off_and_on_at_once`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

25. **test_pages.Pages.test_ocean_stays_light_on_a_dark_mac_with_a_blue_header fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: 1.223705227792079 not greater than or equal to 4.5 : rgb(3, 105,…. Alone: `tests/run.sh test_pages.Pages.test_ocean_stays_light_on_a_dark_mac_with_a_blue_header`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.


## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **A click on a blue or green main dot opens the checks page of main's newest commit.** *(S · feature)* The maintainer, 2026-10-12, on auth's blue dot ("main running · its checks still run"): "I wanna be able to click on it and see the checks running". Today only a red dot opens something, the failing check's page (dashboard/ui/cidot/cidot.js, of(): url only on red); bin/mainci.py keeps the commit's sha cut to 7 characters. Expected: mainci.py also keeps the full sha it read (RUNS' head_sha), and of() gives a running or green dot the url of that commit's checks page on GitHub (`https://<host>/<owner>/<repo>/commit/<full sha>/checks`, the repo's own host); a red dot keeps the failing check's page; a grey dot (not read, no checks) has none. The words get the same hint as red: "its checks still run · click the dot for its checks", "its checks passed · click the dot for its checks" (a phone: "tap the dot again for its checks"); the click and the phone's two taps work as on red today. The tour's stop on the dot (tourchapters.js) says: "Green passed, red failed, blue still runs. Click a dot for its checks." Tests: of() on running and green gives the commit's checks url with the full sha and the repo's host; red keeps the failing check's url; grey has none; the words with the hint; mainci keeps the full sha.
   Confirmed: the maintainer, 2026-10-12: "yes" (to: a blue or green dot opens main's newest commit's checks page; red unchanged; the hint in its words).
2. **With no dev session, PR Watch's own session fixes and pushes a PR's settled fixes.** *(L · behaviour)* Today Auto-fix and Auto-push need your Claude session open on the PR; when it is closed or does not answer, nothing happens (a PR's session ended overnight on 2026-10-08 and its comment waited for the morning). Expected: your session first, as today; none there, or no answer in 10 minutes, PR Watch starts its own session in its own checkout of the branch: it fixes, tests, folds into the one commit, force-pushes with a lease, posts the push note and replies. It follows PR Watch's own fix skill (pr-fix: where to look, what to check, how to push; every PR Watch part it touches: the findings, teammates' comments and their threads, failing checks, the title and description, the push note, Jira read only, the reference docs set in Settings › Jira & references, the card and its calls), a stripped-down ticket-workflow with nothing of your folders or local skills. It holds, as a call on the card, while your copy has unpushed work on that branch. Merge stays Auto-merge's.
   Confirmed: the maintainer, 2026-10-09: "do we need a dev session when we have those turned on", then "go with your pick" (DECISIONS: "Auto-push needs no dev session"), then "PR watch should use it's own version of ticket-workflow when fixing stuff … like a stripped down version of ticket-workflow", then "make sure to cover all relevant parts that exist in PR Watch, like jira, github description, comments, etc".
   Spec: specs/own-fixer.md
   Built in 4 parts: 1 the pr-fix skill, shipped and installed like pr-review, and the session Auto-fix starts
   follows it; 2 no answer from your session in 10 min starts PR Watch's own (its card line, a late answer told it is
   taken), and a new teammate's comment starts it too; 3 its fixed command list (the repo's build and test commands,
   git add, commit --amend, push --force-with-lease to that branch only); 4 the hold while your checkout has unpushed
   work on the branch, the pull note to a session that opens there after its push, and its end once the push is seen
   and the replies posted, or once you give the PR back on the card (it is told it no longer has the PR, and its
   claim is refused).
   Part 1 built 2026-10-09: the pr-fix skill ships and installs like pr-review; the session Auto-fix starts follows
   it, and a start without it is a call.
   Part 2 built 2026-10-09: no answer from your session in 10 min, or your session gone, starts PR Watch's own; it
   takes the ticket (its card line says why, a late claim or answer is told it is taken), and a teammate's comment
   alone starts it too.
3. **One caret for every fold, and a PR's row is its own button: a click anywhere on it opens or folds its card; GitHub is "#97 ↗".** *(L · behaviour)* The maintainer, 2026-10-12, on an opened card in Author's turn (… #97): "it is unclear how to collapse the card back to one line after I've expanded it, cause before the title was unclickable, now it opens a PR", then "if the caret is big enough, need to improve that in My PRs as well", "analyze all carrets and their consistency", and picked A on mockups/carets ("carret lgtm"). Today a fold has five looks: the band headings' blue text › (ui/bandfold/), My PRs' rows' and My tickets' Later's grey 12 px chevron (ui/minerow/, ui/mytickets/), the in-card folds' blue text › (ui/minerow/ details), Merged's grey › after its words (ui/mergedlist/), and the browser's filled ▸ on Commits, Errors' items and resolved, the card's steps (ui/cardsteps/), Log's days (ui/logsheet/) and Activity's week (ui/modelweek/); the long bands' lines and their opened cards have none, and an opened card folds only on a click on its row off its title and links. Menus have two: the session picker's filled ▾ (ui/telling/) and the dropdowns' drawn ⌄ (ui/dropdown/). Expected, as mockups/carets column A: every fold one caret, the chevron of ui/minerow/'s svg at 14 px in an 18 px column before its words, › folded, turned down open; grey before a band's name and a PR row's title (the text's colour while the row is under the mouse), the words' colour before a fold's words (blue in a card). Every PR row that opens a card (the long bands' lines, their opened cards, My PRs' rows) is one button: a click anywhere on it, its title too, opens or folds it; the title is plain words, and the PR's link is its number with ↗ after the repo ("… #95 ↗"), which opens GitHub. Escape folds the card opened last while focus is not in a field. Every menu one drawn ⌄ after its value (the session picker's ▾ too). Keys and screen readers: the row's button, aria-expanded. Pager ‹ ›, Next › and the Settings sidebar's › stay. The tour's stops that name the ›, the title link or the ▾ follow. Where: those parts, ui/prrow/ (title, number link, line), index.html's details summaries, and the DECISIONS entries that name them ("Each PR band folds at its heading", My PRs' card structure, "A folded row lights up"), each with a Then line. The build's side-by-side picture (tests/looks/) shows each place before and after. Tests: a click on a line's title opens its card and one on its "#N ↗" opens the PR's URL; a click anywhere on an opened card's row folds it; Escape folds the last opened; every fold's caret is the one svg at 14 px before its words; no summary shows the browser's marker; the session picker draws the dropdowns' ⌄.
   Mockup: mockups/carets (carets.png), column A; the caret centred on its line (mockups/foldcaret, "it isn't vertically centered").
   Confirmed: the maintainer, 2026-10-12: "A: row is the button" and "carret lgtm".
4. **One dropdown of our own replaces every native select and type-ahead list.** *(L · feature)* On 2026-10-09 a rule's
   author field showed the system's type-ahead list as narrow as the field ("bayv", "Dani", "Nicc"); the maintainer:
   "how about we create a plugin or component whatever for the dropdown ... this way we have more control and don't
   rely on macos", then "makes it a feature, and removes the bug fix". Today: 9 native selects (ui/wordpick/ under every
   word of a rule sentence; index.html's Errors filters and Settings fields; ui/telling, owner, reviewmodels, activity,
   logsheet, teamcomments, findings) and 2 datalists (index.html's ruleAuthors and memberAuthors). Expected: one
   component (ui/dropdown/, Preact with htm, on ui/floatmenu/'s placing, keys and outside press) draws each of them:
   its list as wide as its widest choice (never past the window), opening upward when there is no room below, scrolling
   past about 10 rows; ↑ ↓ Enter Esc, typing narrows the list; Tab reaches it and a screen reader reads it as a
   listbox; look A in every theme. The author and group fields type into their box and pick from the same list under
   it. The word picker keeps its look (the word, a dotted underline); only its menu is ours. Whatever the bug fix "A
   rule's word pickers open their list as wide as the widest name in it." added for the native list goes. No context
   menu (there is none today). The menu-bar panel's native-menu rows stay (DECISIONS: the panel is frozen). Built in
   parts if it is too big for one: 1 the component and Settings → Rules (word pickers, author and group fields); 2 the
   page's other lists; 3 the time fields and the setup page. Gallery states for each; tour stops where a stop showed a native menu; dashboard_bytes raised. Tests: each
   former select and datalist opens the component; the list is as wide as its widest choice; the keys pick; typing
   narrows; no <select> or <datalist> is left in dashboard/ (tests/test_architecture).
   Confirmed: the maintainer, 2026-10-09: "makes it a feature" to "one dropdown of our own replaces all 11 ... the author
   and group fields use the same list ... the menu-bar panel's native menu rows stay". Built in 3 parts: part 2 found
   the time fields (common.js) shared with the setup page, which loads no components yet, so they move together in
   part 3, with the setup page's GitHub host and team lists; then tests/test_architecture allows no select at all.
   Part 1 built 2026-10-09: the component (ui/dropdown/) and Settings → Rules (word pickers, author and group fields).
   Part 2 built 2026-10-09: the page's other lists (the Errors, Logs and Activity filters, Settings' lists and Model
   per review, a finding's and a teammate's comment's mark, the card's moves, Tell another session).
5. **My PRs' opened card says whose move it is, shows where the PR stands, and lists the open items by owner.** *(L · feature)* The maintainer, 2026-10-10: "need to improve the visual on my pr cards, hard to read, a lot of text, little structure". Today #195's card is about 1,000 px of text: four full findings, each with its own stuck line, a five-line Session part. Expected (specs/mycard-owners-accepted.png): one sentence with the owner's name as its picker and the one action; a stage strip Review → Fix → Push → Merge; one list of open items (findings, teammates' comments, failing checks, conflicts), one row each, grouped by owner with their state; settled items in one named fold; Checks, Merge and Review one line each; a row opens to its full text, thread, status menu and fix; the review writes a short title per finding. Built in 5 parts, one per build, in the spec's order.
   Confirmed: the maintainer, 2026-10-10: "yeah have a combat", then "now looks better" to the redrawn picture.
   Spec: specs/mycard-owners.md
6. **Move-outs, wave 2: My PRs (parts 2 to 4) and cards, built in parallel.** *(L · feature)* Replaces "Move-out: my PRs into a plugin." (part 1 built 2026-10-09) and "Move-out: cards into a plugin." (their texts: `git show 16641e97:WORK.md`, Queue items 7 and 9; spec ~/Workspace/pr-watch-tools/specs/plugin-architecture.md). How, as wave 1: from origin/main in ../pr-watch-dev, three agents in one message, in the foreground (run_in_background false), each with isolation "worktree": My PRs part 2 (the private review's record), My PRs part 3 (its passes), and cards (the host's card point among it). When all three are back, merge them one by one, each its own commit, resolving what they share (the host's hook points, callers' imports, ARCHITECTURE.md, the README and docs lists, the architecture test's counts). Then one agent builds My PRs part 4 (the My PRs card) on the card point cards gave. Then one reviewer per move-out, in the foreground, all in one message; fix; READY with the last commit. One that fails or conflicts past repair is left out, said in your note, and goes back in the queue as its own item.
   Confirmed: the maintainer, 2026-10-10: "can't move outs be one queue item with agents working in parallel? within a main runner that resolves conflicts? those are different files", then "yes" to turning the remaining move-outs into wave items.

7. **Move-outs, wave 3: the watcher, then the server's routes, then the pages.** *(L · feature)* Replaces "Move-out: the watcher into a plugin.", "Move-out: the server's routes into a plugin." and "Move-out: the dashboard's pages into a plugin." (their texts: `git show 16641e97:WORK.md`, Queue items 13, 14 and 15; spec ~/Workspace/pr-watch-tools/specs/plugin-architecture.md). These are the host itself, so not in parallel: built in 3 parts, one per build, in this order, each part its own READY; the item keeps its title and says under it which parts are built. A part's reviewer runs in the foreground (run_in_background false).
   Confirmed: the maintainer, 2026-10-10: "can't move outs be one queue item with agents working in parallel? ...", then "yes" to turning the remaining move-outs into wave items (wave 3: one after another, they are the host).
   Pinned: right after "Move-outs, wave 2: My PRs (parts 2 to 4) and cards, built in parallel."
8. **The review's lock shows its questions, its broad search and its limits, all in one fold under the heading.** *(L · feature)* On 2026-10-09 the lock's action log was "not neat, not slick, not modern", grew with every review, and showed keystrokes, not thinking. The maintainer: "I want to be able to communicate the AI algorithm and thinking for the author, for transparency, so that they would understand what is happening and why", then on … #92's hand-made version: "something like that". Expected: the line of words and the stepper that "The lock on GitHub opens with one line of words and a stepper of the six steps" makes (built before this; where specs/lockqa.md says the heading, the emoji bar and the italic time, those stand), then one closed fold "What the review checked · 8 questions, 18 files, its limits": Checked on purpose (the review's own questions, each with its source and a one-line answer), Searched broadly (every changed file and line, what it found), Not checked (its limits), and a "How this review works" fold. The pr-review skill writes the questions after the ticket and the diff, answers them as it goes, through a small helper the lock reads. No action log on GitHub: the "What the review did" fold and its per-step tables go. The whole lock as it should look: … #97, review 48146 (hand-written from that review's record; mockups/lockstepper/review-48146-new.md).
   Confirmed: the maintainer, 2026-10-09: "something like that" (specs/lockqa-accepted.png, specs/lockqa-accepted.md).
   Then, 2026-10-12, on that lock on #97: "leave the mockup there".
   Spec: specs/lockqa.md
9. **Move-out: reviews into a plugin, part 2: the sessions.** *(L · feature)* What wave 1 left at the top
   (2026-10-10; part 1 is `bin/reviews/`, ARCHITECTURE.md "Wave 1 of the move-outs"). First the tmux and claude
   calls go to core, with a stand-in for tests. Then into `bin/reviews/`: background.py's queue, starts, turn,
   reopen, save_sessions and timer, review-status.py's loop, readsnow.py, startsoon.py, sessionend.py and rogue.py.
   With them, the parts the other wave 1 items left for this reason: jobfiles.py and jobwait.py (the running jobs,
   from the updates' item), claudedefaults.py, and prwatch.save_config into `bin/settings/` through a "save done"
   hook point that reviews hooks (from the settings' item). skillsync.py moves with the skill files it shares with
   Install. Same rules as wave 1: no visible change, its own tests on the kit, and the item says how long they take.
   Confirmed: "yes to all" (2026-10-06), the four items wave 1 built; the rest of their text.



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
