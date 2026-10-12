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

Next: The card calls the ticket's criteria what the ticket calls them, and says when it has none.
Next bug: The review reads the fix your session sent as a diff when no folder holds it, and a folder that is gone says so.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **The review reads the fix your session sent as a diff when no folder holds it, and a folder that is gone says so.** When your session fixes a PR in a copy PR Watch does not know and sends the fix with `reply --diff`, the review's `localreview.py read` looks only in folders, finds nothing, and the review cannot mark the finding fixed locally. *(S · bug)* Errors record e5d220416a32 (2026-10-09 22:17:32Z, warning, seen once, reported by pr-watch-trading-197-reopened: "trading PR 197: localreview.py read could not find the branch session's checkout: it looked only at the main clone (on feature/API-4766, its feature/API-4675 at the reviewed head) and at .dev/trading-193 (not a clone of trading), while API-023-trading says its fix is staged", no detail, link https://github.….com/…-…/…-trading/pull/197). What happened: API-023-trading (the user's session, given API-3937 on #197's card at 22:03) sits in ~/Workspace/…-trading, on another branch. It made the #197 fix in a `git clone --local` in its own scratchpad, staged it, and at 22:17:04 ran `pr-watch-ctl.sh reply trading 197 f1 "Fixed locally …" --diff <scratchpad>/sbk4675-fix.diff`. The review got the text and the diff, but RULES in bin/threadreview.py sends it to `localreview.py read`, which reads only folders() (the thread's told folders, then the repo's own): the main clone, its feature/API-4675 still at the head reviewed, and checkouts/.dev/trading-193, a worktree already removed at 21:56Z yet still in the thread's "folders", reported as "not a clone of trading". So no read, no "fixed locally" mark, and an error. It passed only because the session pushed 703defb at 22:18 and the review checked that push. Where: work() and read() in bin/localreview.py, look() there (the "not a clone" words), folders() and thread "folders" (bin/thread/record.py), the stored reply diff (bin/threadreply.py). Fix: when no folder holds work off the head reviewed, read() takes the newest diff the session sent with a reply on that PR since the review (the patch id from `git patch-id --verbatim` on it, the changed lines from its hunks; the record's "folder" says "the diff sent with the reply"), and says so in its output; the RULES line names that fallback. A told folder that no longer exists is skipped and named "gone", not "not a clone". Tests: a reply with --diff and no folder holding the work reads as local work with the same patch id a push of that change gets in landed(); a told folder deleted from disk shows as gone.

2. **A review that cannot start holds back only its own PR: the others still start.** *(S · bug)* On 2026-10-09 from 22:47Z no background review started: trading #196's start failed with "tmux: command too long" at every check, and the start loop in bin/background.py (the `except` around start(): not_started(..., every=True) then `break`) ends the round on any failure, so #195 waited behind it all night. The Health row said "none started since 01:47". Expected: a start that fails is held for that PR only (failing.json under its own key, e.g. "trading#196", said once, tried again at each check) and the loop goes on to the next PR. Only when a second PR fails the same way in the same round is it a failure of every PR, as today (key "", the round ends): logged out or tmux missing fail for all. The header and the Health row then say which PR waits and why. Test: three queued PRs, the first's start raises "tmux: command too long" once, the other two start in that round; every start raising "not logged in" still stops after the second.

3. **"Background reviews not starting" opens Errors, not Setup, when Setup cannot fix it.** *(S · bug)* The maintainer, 2026-10-10: "that's a weird easteregg, clicking on background reviews not starting opens the setup". The header link always goes to /setup (renderHeader() in dashboard/index.html), built for Claude Code logged out, whose fix is Setup's Check. On 2026-10-10 the cause was "tmux: command too long" (failing.json "" since 2026-10-09 22:47Z): Setup has nothing for it, while the Errors panel's Health row "Background reviews" names it. Expected: the link opens Setup only while the cause is one Setup fixes (not logged in); any other cause opens the Errors panel (#errors, openErrors()). The "need tmux" and "need the pr-review skill" links stay on Setup. Test: in test_pages.py beside "Background reviews not starting", failing.json with "tmux: command too long" opens the Errors panel on click; "not logged in" still goes to /setup.

4. **The Errors panel's Fix for a review that cannot start names the real cause, not "check that tmux starts".** *(S · bug)* The maintainer showed the Health row on 2026-10-10: "Background reviews: none started since 01:47: tmux: command too long. Fix: Check that tmux starts a session: tmux new-session in a terminal says why." tmux worked; the review's start command for trading #196 was too long for it (errors record fa0468956705, detail "trading PR 196: tmux: command too long"). start_hint() in bin/background.py gives every tmux error that one hint. Expected: "command too long" gets its own Fix naming the PR, for example "The review of trading #196 cannot start: its start command is too long for tmux. This is a PR Watch fault, nothing to fix on your side. The other PRs start." (wording to writing-std); the generic tmux hint stays for the other tmux errors. Needs the PR in start_hint() (it has repo and why today). Test: start_hint() for "tmux: command too long" names the PR and does not say "tmux new-session"; another tmux error keeps today's hint.
5. **health.test_api.Contract.test_it_gives_few_functions_each_typed fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: Lists differ: ['cla[68 chars]_pid', 'once', 'ready', 'sessions', 'setup_l…. Alone: `tests/run.sh health.test_api.Contract.test_it_gives_few_functions_each_typed`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

6. **test_architecture.Ratchet.test_the_dashboard_loads_no_more_code_than_before fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: 970665 not less than or equal to 970617 : the page's always-l…. Alone: `tests/run.sh test_architecture.Ratchet.test_the_dashboard_loads_no_more_code_than_before`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

7. **test_changed.Changed.test_a_core_file_runs_the_kits_tests_every_features_and_those_that_import_core fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: False is not true : the updates run b…. Alone: `tests/run.sh test_changed.Changed.test_a_core_file_runs_the_kits_tests_every_features_and_those_that_import_core`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

8. **test_components.Components.test_the_gallery_shows_every_state_of_every_component_in_every_theme fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: Lists differ: ['ticketcard · asks you: co…. Alone: `tests/run.sh test_components.Components.test_the_gallery_shows_every_state_of_every_component_in_every_theme`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

9. **test_harness.CardsFirst.test_the_config_is_the_one_the_started_copy_reads fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: Tuples differ: ('/pr[211 chars]', '/Users/…/Workspace/pr-…. Alone: `tests/run.sh test_harness.CardsFirst.test_the_config_is_the_one_the_started_copy_reads`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

10. **test_layers.Layers.test_the_code_keeps_the_layers fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: Lists differ: ["bin/ticketstart.py:35: tickets.plan: rea[359 chars]api"] != []. Alone: `tests/run.sh test_layers.Layers.test_the_code_keeps_the_layers`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

11. **test_minereview.Dropped.test_a_repo_s_auto_review_off_keeps_review_now_and_automatic_review_off_takes_all fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: KeyError: 'host'. Alone: `tests/run.sh test_minereview.Dropped.test_a_repo_s_auto_review_off_keeps_review_now_and_automatic_review_off_takes_all`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

12. **test_native.Page.test_a_hidden_page_runs_nothing_and_reads_once_when_it_shows_again fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: Lists differ: [True, 1] != [True, 0]. Alone: `tests/run.sh test_native.Page.test_a_hidden_page_runs_nothing_and_reads_once_when_it_shows_again`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

13. **test_native.Page.test_a_page_loaded_hidden_reads_once_when_it_first_shows fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: never true: sources.every(s => s.readyState === 2) && intervals…. Alone: `tests/run.sh test_native.Page.test_a_page_loaded_hidden_reads_once_when_it_first_shows`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

14. **test_native.Page.test_the_logs_sheet_follows_only_while_the_page_shows fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: 1 != 0 : no timer while the page is hidden. Alone: `tests/run.sh test_native.Page.test_the_logs_sheet_follows_only_while_the_page_shows`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

15. **test_pages.Pages.test_automatic_review_sits_on_the_repos_heading_and_greys_the_repos_switches_while_off fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: browser.BrowserError: TypeError: window.answer i…. Alone: `tests/run.sh test_pages.Pages.test_automatic_review_sits_on_the_repos_heading_and_greys_the_repos_switches_while_off`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

16. **test_pages.Pages.test_every_span_reads_s_min_h_d_then_weeks fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: Lists differ: ['18 w'] != ['· 18 w']. Alone: `tests/run.sh test_pages.Pages.test_every_span_reads_s_min_h_d_then_weeks`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

17. **test_pages.Pages.test_the_panel_s_questions_are_menu_rows_under_line_one fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: Lists differ: ['Shu[15 chars]?', '', [['Shut down, let it finish…. Alone: `tests/run.sh test_pages.Pages.test_the_panel_s_questions_are_menu_rows_under_line_one`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

18. **test_pages.Pages.test_steampunk_keeps_its_colours_on_any_mac_with_no_white fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: Lists differ: ['f_merged_keep_p color rgb(255, 255, 255)[41 ch…. Alone: `tests/run.sh test_pages.Pages.test_steampunk_keeps_its_colours_on_any_mac_with_no_white`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

19. **test_pages.Pages.test_my_prs_shows_each_finding_on_its_line_copies_them_as_prompts_and_keeps_the_marks fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: None != 'Review now' : Review now …. Alone: `tests/run.sh test_pages.Pages.test_my_prs_shows_each_finding_on_its_line_copies_them_as_prompts_and_keeps_the_marks`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

20. **test_pages.Pages.test_the_activity_panel_is_readable_in_every_theme fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: 1.0 not greater than or equal to 4.5 : ('color(srgb 0.159373 0.166588…. Alone: `tests/run.sh test_pages.Pages.test_the_activity_panel_is_readable_in_every_theme`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

21. **test_components.Components.test_the_session_name_is_a_menu_on_every_telling_line_and_lists_all_your_sessions fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: Lists differ: [['',[114 char…. Alone: `tests/run.sh test_components.Components.test_the_session_name_is_a_menu_on_every_telling_line_and_lists_all_your_sessions`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

22. **test_pages.Pages.test_a_rules_words_open_our_own_list_as_wide_as_its_widest_choice fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: False is not true : on a phone, every rule's settings …. Alone: `tests/run.sh test_pages.Pages.test_a_rules_words_open_our_own_list_as_wide_as_its_widest_choice`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

23. **test_pages.Pages.test_a_check_drops_its_status_tail_before_any_button_moves fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: Lists differ: [1, ['cup', 'updicon']] != [2, ['cup', 'updicon…. Alone: `tests/run.sh test_pages.Pages.test_a_check_drops_its_status_tail_before_any_button_moves`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

24. **test_pages.Pages.test_go_first_sends_a_card_in_line_to_the_front fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: never true: !!document.querySelector('.minecard [data-revmine]'). Alone: `tests/run.sh test_pages.Pages.test_go_first_sends_a_card_in_line_to_the_front`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

25. **test_pages.Pages.test_undo_last_save_lists_only_what_it_changes fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: Lists differ: [['/api/rules/check', {'config': {'title': 'Test [2004 char…. Alone: `tests/run.sh test_pages.Pages.test_undo_last_save_lists_only_what_it_changes`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

26. **test_pages.Pages.test_send_to_my_session_tells_the_session_on_the_branch_and_a_finding_told_waits_muted fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: never true: /^Sent to your sessio…. Alone: `tests/run.sh test_pages.Pages.test_send_to_my_session_tells_the_session_on_the_branch_and_a_finding_told_waits_muted`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

27. **test_pages.Pages.test_the_bell_turns_notifications_off_and_on_at_once fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: browser.BrowserError: TypeError: window.answer is not a function. Alone: `tests/run.sh test_pages.Pages.test_the_bell_turns_notifications_off_and_on_at_once`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

28. **test_pages.Pages.test_ocean_stays_light_on_a_dark_mac_with_a_blue_header fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: 1.223705227792079 not greater than or equal to 4.5 : rgb(3, 105,…. Alone: `tests/run.sh test_pages.Pages.test_ocean_stays_light_on_a_dark_mac_with_a_blue_header`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.


## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **The card calls the ticket's criteria what the ticket calls them, and says when it has none.** *(M · behaviour)* Today the private review decides what counts as a criterion: it numbers unnumbered ones itself, calls a "Definition of done" "AC", and with none may build some from the description, so the card shows "AC 3 of 3 met" for criteria the ticket never had. Expected (specs/acs-kinds-accepted.png): "AC" and a number only when the ticket has them; another heading shows as the ticket names it ("Definition of done: 2 of 2 met"); unnumbered ones show bullets; each row in the ticket's own words, verdict on the right, file, line and test muted under it; the fold ends "From API-4590 · Acceptance criteria"; no criteria: "API-4673 has no acceptance criteria · checked against the description", nothing made up.
   Confirmed: the maintainer, 2026-10-10: "then maybe those aren't ACs, to not confuse them with ACs from actual ticket", then "yes" to the picture.
   Spec: specs/acs-kinds.md
2. **The pulse page goes; main's CI becomes a dot before each repo, and a notification when main goes red.** *(M · behaviour)* The maintainer, 2026-10-09: "drop, seems useless, we have recent on the main page, activity log, and stuff except the main build status". Remove the #pulse page and all that only it uses: dashboard/ui/pulse/ (and pulsevisit.js), the header's pulse link and its "‹ Dashboard", the Mac app's window for it (app/PRWatch.swift), pulse.log and its writer (bin/pulse/: record, moves, logfile, visit, pageview, routes, api, reviews), `POST /api/pulse/visit`, `/api/status?pulse=1`, the stream's "pulse" kind, its tour stop, docs/using/pulse/ and every mention in README.md, docs/ and ARCHITECTURE.md, its tests and the fake-gh parts only they use; `dashboard_bytes` goes down by what left. Keep main's own CI read (bin/mainci.py, one read per repo per check with its ETag) and "mainCi" on the repo's cards. Show it (specs/main-ci-dot-accepted.png): a dot before each repo's name on the Repos list (ui/repos/): dim green when main's checks passed, red with a halo when one failed, blue while they run, a grey ring when not read yet or main has no checks. Its hover (and a tap on a phone) says what the colour means: "main red since 14:02 · build (ubuntu-latest) failed"; a click on a red dot opens the failing check's page. Two notifications, by the app's Notifications switch: "trading: main went red" (the check, the time) when a repo's main turns red, and "trading: main is green again" (how long it was red) when a red one passes; none for running, grey or a re-run that fails again. DECISIONS: "The pulse page is the dashboard at #pulse" and "What moved goes to pulse.log" are taken out, with one line saying why in "Main's own CI is one read per repo", which now says the dot and the notifications. The tour gets a stop for the dot. Tests: each colour and its words, the click, the two notifications and the cases with none; `git grep -i pulse` finds nothing outside DECISIONS.md and CHANGELOG.md.
   Confirmed: the maintainer, 2026-10-10: "how about a circle indicator before the repo name, and on hover it displays the status of the color", "show me", then "ok" to specs/main-ci-dot-accepted.png and to notifying only main going red and green again.
3. **My tickets groups by where the work is: a started ticket is never "Later", each sprint is its own fold, and your Done tickets show by past sprint.** *(M · behaviour)* Today the tab shows each active sprint open, then one fold "Later · backlog · 2" for every other ticket not done. The maintainer, 2026-10-12, on that fold holding API-1662 (Deployed on DEV, "Your WORK.md for API-1662") and API-4766 ("Your session is on it"): "Later backlog includes a ticket Deployed on dev for example, the organization is not the best". Before that: "I want my tickets to include all tickets, for all sprints assigned to me, current sprint expanded, even backlog, or those without a value in Sprint field" ("I only see sprint 20 … but there were other sprints": Jira holds 92 tickets of theirs, 86 Done, Sprints 8 to 19 all Done). Expected, top to bottom:
   1. Each active sprint, open, as today: "Sportsbo Sprint 20 · ends Tue 13 Oct · 4". Under its rows, its Done tickets in a closed fold, "Done · 33".
   2. "Started, no sprint · 2", open: the tickets not done outside an active sprint that are started: Jira's "in progress" category, or your PR, session or WORK.md on them (who.py's "on").
   3. One closed fold per future sprint, the soonest first, then Jira's order: "Sprint 21 · starts Mon 19 Oct · 3" (no date when Jira gives the sprint none).
   4. "Backlog · n", closed: not done, not started, in no active or future sprint.
   5. One closed fold per past sprint, the newest first: "Sprint 19 · ended Mon 28 Sep · 23", its Done tickets. A ticket in several sprints counts in its last one.
   6. "Done, no sprint · 9", closed, last.
   A Done row shows as a row does today, with no Start and no ⋯ menu. Plan, Build and Ready never act on a Done ticket or one outside an active sprint, as today. A fold opened stays open across reloads, as the Later fold does. The phone the same. The read: the JQL drops "statusCategory != Done" (every page, as today; one page holds 92 now), and keeps each sprint's start and end. Where: bin/tickets/search.py (JQL, the sprint's start), read.py, view.py groups() (the "later" fold), dashboard/ui/mytickets/ (draws "later"), the tour's stop if it names Later, and the DECISIONS entry "My tickets: your Jira tickets not done, one line each" (its title and its "then the fold Later" sentence, with a Then line). Tests: a started ticket with no sprint goes to Started, not Backlog; an Open one with your session on it the same; two future sprints give two folds, soonest first; a Done ticket in Sprints 18 and 19 shows only under 19; the active sprint's Done fold; no Start on a Done row.
   Confirmed: the maintainer, 2026-10-12: "yes" to Done tickets by past sprint, each its own closed fold, newest first, and "yes" to started tickets never under Later (this item replaces "My tickets: each future sprint is its own fold, and the backlog is one more").
4. **With no dev session, PR Watch's own session fixes and pushes a PR's settled fixes.** *(L · behaviour)* Today Auto-fix and Auto-push need your Claude session open on the PR; when it is closed or does not answer, nothing happens (a PR's session ended overnight on 2026-10-08 and its comment waited for the morning). Expected: your session first, as today; none there, or no answer in 10 minutes, PR Watch starts its own session in its own checkout of the branch: it fixes, tests, folds into the one commit, force-pushes with a lease, posts the push note and replies. It follows PR Watch's own fix skill (pr-fix: where to look, what to check, how to push; every PR Watch part it touches: the findings, teammates' comments and their threads, failing checks, the title and description, the push note, Jira read only, the reference docs set in Settings › Jira & references, the card and its calls), a stripped-down ticket-workflow with nothing of your folders or local skills. It holds, as a call on the card, while your copy has unpushed work on that branch. Merge stays Auto-merge's.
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
5. **One dropdown of our own replaces every native select and type-ahead list.** *(L · feature)* On 2026-10-09 a rule's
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
6. **The review's lock shows its questions, its broad search and its limits, all in one fold under the heading.** *(L · feature)* On 2026-10-09 the lock's action log was "not neat, not slick, not modern", grew with every review, and showed keystrokes, not thinking. The maintainer: "I want to be able to communicate the AI algorithm and thinking for the author, for transparency, so that they would understand what is happening and why", then on … #92's hand-made version: "something like that". Expected: heading ("🟢 Reviewed 060e7bb · nothing to fix"), the emoji bar, a blank line, the italic time, then one closed fold "What the review checked · 8 questions, 18 files, its limits": Checked on purpose (the review's own questions, each with its source and a one-line answer), Searched broadly (every changed file and line, what it found), Not checked (its limits), and a "How this review works" fold. The pr-review skill writes the questions after the ticket and the diff, answers them as it goes, through a small helper the lock reads. No action log on GitHub.
   Confirmed: the maintainer, 2026-10-09: "something like that" (specs/lockqa-accepted.png, specs/lockqa-accepted.md).
   Spec: specs/lockqa.md
7. **My PRs' opened card says whose move it is, shows where the PR stands, and lists the open items by owner.** *(L · feature)* The maintainer, 2026-10-10: "need to improve the visual on my pr cards, hard to read, a lot of text, little structure". Today #195's card is about 1,000 px of text: four full findings, each with its own stuck line, a five-line Session part. Expected (specs/mycard-owners-accepted.png): one sentence with the owner's name as its picker and the one action; a stage strip Review → Fix → Push → Merge; one list of open items (findings, teammates' comments, failing checks, conflicts), one row each, grouped by owner with their state; settled items in one named fold; Checks, Merge and Review one line each; a row opens to its full text, thread, status menu and fix; the review writes a short title per finding. Built in 5 parts, one per build, in the spec's order.
   Confirmed: the maintainer, 2026-10-10: "yeah have a combat", then "now looks better" to the redrawn picture.
   Spec: specs/mycard-owners.md
8. **Move-outs, wave 2: My PRs (parts 2 to 4) and cards, built in parallel.** *(L · feature)* Replaces "Move-out: my PRs into a plugin." (part 1 built 2026-10-09) and "Move-out: cards into a plugin." (their texts: `git show 16641e97:WORK.md`, Queue items 7 and 9; spec ~/Workspace/pr-watch-tools/specs/plugin-architecture.md). How, as wave 1: from origin/main in ../pr-watch-dev, three agents in one message, in the foreground (run_in_background false), each with isolation "worktree": My PRs part 2 (the private review's record), My PRs part 3 (its passes), and cards (the host's card point among it). When all three are back, merge them one by one, each its own commit, resolving what they share (the host's hook points, callers' imports, ARCHITECTURE.md, the README and docs lists, the architecture test's counts). Then one agent builds My PRs part 4 (the My PRs card) on the card point cards gave. Then one reviewer per move-out, in the foreground, all in one message; fix; READY with the last commit. One that fails or conflicts past repair is left out, said in your note, and goes back in the queue as its own item.
   Confirmed: the maintainer, 2026-10-10: "can't move outs be one queue item with agents working in parallel? within a main runner that resolves conflicts? those are different files", then "yes" to turning the remaining move-outs into wave items.

9. **Move-outs, wave 3: the watcher, then the server's routes, then the pages.** *(L · feature)* Replaces "Move-out: the watcher into a plugin.", "Move-out: the server's routes into a plugin." and "Move-out: the dashboard's pages into a plugin." (their texts: `git show 16641e97:WORK.md`, Queue items 13, 14 and 15; spec ~/Workspace/pr-watch-tools/specs/plugin-architecture.md). These are the host itself, so not in parallel: built in 3 parts, one per build, in this order, each part its own READY; the item keeps its title and says under it which parts are built. A part's reviewer runs in the foreground (run_in_background false).
   Confirmed: the maintainer, 2026-10-10: "can't move outs be one queue item with agents working in parallel? ...", then "yes" to turning the remaining move-outs into wave items (wave 3: one after another, they are the host).
   Pinned: right after "Move-outs, wave 2: My PRs (parts 2 to 4) and cards, built in parallel."
10. **Move-out: reviews into a plugin, part 2: the sessions.** *(L · feature)* What wave 1 left at the top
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
