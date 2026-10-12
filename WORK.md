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

Next: With no dev session, PR Watch's own session fixes and pushes a PR's settled fixes, part 4: the hold while your checkout has unpushed work, the pull note, and its end
Next bug: A teammate's comment your session fixed says where the fix is, as a finding's reply does.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

- **Saved configs still say Full review.** Settings and setup saved the old default into almost every config, so the
  Comments only default changes nothing there; What's new tells how to change it. Should the update also move a
  saved Full review to Comments only, once? It cannot tell a saved default from a chosen one. (2026-10-12)
- **A review whose findings stand drops your earlier approval.** A pass that ends with findings that stand puts
  back no approval you gave at the same commit before it; every other pass now does. Should this one put it back
  too? (2026-10-12)
- **PR Watch's own fixer may run any pr-watch-ctl.sh command.** The rule "PR Watch's own sessions may always run its
  own command" allows it, so a teammate's comment could talk it into `auto-merge-on`. Limit it to the words pr-fix
  answers with (ack, not-mine, reply, comment, claim, unclaim, post-replies, report)? (2026-10-12)

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **A teammate's comment your session fixed says where the fix is, as a finding's reply does.** *(S · bug)* Found by the build of "The review reads only the fix your session's reply names" (2026-10-12). The review now reads only the folder or diff a reply names, and `pr-watch-ctl.sh comment … fixed` names none. A round with only a comment fixed is never read: the review asks where the fix is, and your side cannot reply on a comment. Expected: `comment … fixed` takes `--folder <path>` or `--diff <file>`, and with neither checks the folder it runs in (bin/fixplace.py), refused with the same words; the review's "fixed locally c<id>" message carries that place. Where: bin/commentreport.py, bin/teamcarry.py, bin/teamcomments/. Tests: a comment fixed in a worktree with no finding reply: the read reads that worktree; one from a folder on another branch is refused.
2. **A review stopped before end-pass drops the approval that stood before it.** *(S · bug)* Found by the review of the build of "A Comments-only pass drops the approval that stood before it, and puts nothing back" (2026-10-12). end-pass now puts back our approval at the head when dismissing its lock took it out of the count (bin/passapproval.py put_back). Three other places dismiss a pass's lock and put nothing back: Stop review or a session that died (bin/background.py drop_lock), the one more try of a lock end-pass could not take off (bin/watch-prs.py retry_locks), and a lock that landed after a lost answer (bin/watch-prs.py withdraw_lock). Example: you approved at the head, a pass starts, you press Stop: the lock comes off and the PR asks for a review again. Fix: after each of those dismissals, call passapproval.put_back with the lock's id and the PR's head; a failure is one Errors record with its hint (NotPutBack.hint). Tests: an approval at the head, then each of the three: the approval is posted again; no approval before: nothing posted.
3. **A teammate's comment in your PR's conversation, and a review's own text, show under From reviewers like a line comment.** *(M · bug)* The maintainer, 2026-10-12: "my pr 4672 doesn't see the comment posted". On trading #195 ([API-4672]) lena-kim posted at 14:05Z one conversation comment with three numbered points (string concatenation in RiskTierException, the public canonical constructor of StakeControls, bare String reason constants), each with its location and fix, and a COMMENTED review whose body is only "check comments", with no thread on a line. The My PRs card showed nothing and Auto-fix told the session nothing: bin/teamcomments/read.py reads only `reviewThreads` and the last `reviews` (their state, for a change request); a conversation comment (GitHub's issue comment) and a review's body are never findings. Expected: the same GraphQL read also takes the PR's conversation comments (`comments(last: 100)`: id, author, body, createdAt, url) and each review's body. A conversation comment by a teammate, and a review whose body says more than a few words ("check comments", "LGTM" and the like stay out), are each a finding in From reviewers: "from <login>", "in the conversation" (or "in a review") where a line comment has path:line, its text whole and folded past 6 lines, its link opening it, Copy as prompt, and the status menu. Your reply after it in the conversation marks it "answered, waits for <login>" (muted, not counted), as a thread with your reply last; GitHub cannot resolve a conversation comment, so Done or Not relevant in the status menu closes it here. Left out: your own comments, bots ([bot] logins and the Bot type), PR Watch's own posts (its triage notes, failing-check sections, closing comments, lock bodies: what core/reviewbody.py and the notes mark as its own). Counted on the card's word like the others; with Auto-fix on, each new one goes to the PR's session once (bin/devtell.py), as a thread does, its id `c<number>` for reply. A quiet PR still costs no read (its updated time moves on a new comment). Tests: #195's shape (one long conversation comment, a "check comments" review): one finding from lena-kim with the whole text, none for the short review; a long review body is one finding; your reply after it makes it answered; a bot's and PR Watch's own notes give none; Auto-fix tells it once.
   Confirmed: the maintainer, 2026-10-12: "yes queue it".
4. **health.test_api.Contract.test_it_gives_few_functions_each_typed fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: Lists differ: ['cla[68 chars]_pid', 'once', 'ready', 'sessions', 'setup_l…. Alone: `tests/run.sh health.test_api.Contract.test_it_gives_few_functions_each_typed`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

5. **test_changed.Changed.test_a_core_file_runs_the_kits_tests_every_features_and_those_that_import_core fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: False is not true : the updates run b…. Alone: `tests/run.sh test_changed.Changed.test_a_core_file_runs_the_kits_tests_every_features_and_those_that_import_core`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

6. **test_components.Components.test_the_gallery_shows_every_state_of_every_component_in_every_theme fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: Lists differ: ['ticketcard · asks you: co…. Alone: `tests/run.sh test_components.Components.test_the_gallery_shows_every_state_of_every_component_in_every_theme`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

7. **test_harness.CardsFirst.test_the_config_is_the_one_the_started_copy_reads fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: Tuples differ: ('/pr[211 chars]', '/Users/…/Workspace/pr-…. Alone: `tests/run.sh test_harness.CardsFirst.test_the_config_is_the_one_the_started_copy_reads`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

8. **test_layers.Layers.test_the_code_keeps_the_layers fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: Lists differ: ["bin/ticketstart.py:35: tickets.plan: rea[359 chars]api"] != []. Alone: `tests/run.sh test_layers.Layers.test_the_code_keeps_the_layers`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

9. **test_minereview.Dropped.test_a_repo_s_auto_review_off_keeps_review_now_and_automatic_review_off_takes_all fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: KeyError: 'host'. Alone: `tests/run.sh test_minereview.Dropped.test_a_repo_s_auto_review_off_keeps_review_now_and_automatic_review_off_takes_all`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

10. **test_native.Page.test_a_hidden_page_runs_nothing_and_reads_once_when_it_shows_again fails on v1.148.0.** *(S · bug)* Found by the tests job, the full suite on release v1.148.0 (2026-10-10 04:47), and it fails alone too. First error: AssertionError: Lists differ: [True, 1] != [True, 0]. Alone: `tests/run.sh test_native.Page.test_a_hidden_page_runs_nothing_and_reads_once_when_it_shows_again`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

11. **test_native.Page.test_a_page_loaded_hidden_reads_once_when_it_first_shows fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: never true: sources.every(s => s.readyState === 2) && intervals…. Alone: `tests/run.sh test_native.Page.test_a_page_loaded_hidden_reads_once_when_it_first_shows`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

12. **test_native.Page.test_the_logs_sheet_follows_only_while_the_page_shows fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: 1 != 0 : no timer while the page is hidden. Alone: `tests/run.sh test_native.Page.test_the_logs_sheet_follows_only_while_the_page_shows`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

13. **test_pages.Pages.test_automatic_review_sits_on_the_repos_heading_and_greys_the_repos_switches_while_off fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: browser.BrowserError: TypeError: window.answer i…. Alone: `tests/run.sh test_pages.Pages.test_automatic_review_sits_on_the_repos_heading_and_greys_the_repos_switches_while_off`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

14. **test_pages.Pages.test_every_span_reads_s_min_h_d_then_weeks fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: Lists differ: ['18 w'] != ['· 18 w']. Alone: `tests/run.sh test_pages.Pages.test_every_span_reads_s_min_h_d_then_weeks`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

15. **test_pages.Pages.test_the_panel_s_questions_are_menu_rows_under_line_one fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: Lists differ: ['Shu[15 chars]?', '', [['Shut down, let it finish…. Alone: `tests/run.sh test_pages.Pages.test_the_panel_s_questions_are_menu_rows_under_line_one`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

16. **test_pages.Pages.test_steampunk_keeps_its_colours_on_any_mac_with_no_white fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: Lists differ: ['f_merged_keep_p color rgb(255, 255, 255)[41 ch…. Alone: `tests/run.sh test_pages.Pages.test_steampunk_keeps_its_colours_on_any_mac_with_no_white`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

17. **test_pages.Pages.test_my_prs_shows_each_finding_on_its_line_copies_them_as_prompts_and_keeps_the_marks fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: None != 'Review now' : Review now …. Alone: `tests/run.sh test_pages.Pages.test_my_prs_shows_each_finding_on_its_line_copies_them_as_prompts_and_keeps_the_marks`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

18. **test_pages.Pages.test_the_activity_panel_is_readable_in_every_theme fails on v1.150.0.** *(S · bug)* Found by the tests job, the full suite on release v1.150.0 (2026-10-10 06:10), and it fails alone too. First error: AssertionError: 1.0 not greater than or equal to 4.5 : ('color(srgb 0.159373 0.166588…. Alone: `tests/run.sh test_pages.Pages.test_the_activity_panel_is_readable_in_every_theme`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

19. **test_components.Components.test_the_session_name_is_a_menu_on_every_telling_line_and_lists_all_your_sessions fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: Lists differ: [['',[114 char…. Alone: `tests/run.sh test_components.Components.test_the_session_name_is_a_menu_on_every_telling_line_and_lists_all_your_sessions`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

20. **test_pages.Pages.test_a_rules_words_open_our_own_list_as_wide_as_its_widest_choice fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: False is not true : on a phone, every rule's settings …. Alone: `tests/run.sh test_pages.Pages.test_a_rules_words_open_our_own_list_as_wide_as_its_widest_choice`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

21. **test_pages.Pages.test_a_check_drops_its_status_tail_before_any_button_moves fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: Lists differ: [1, ['cup', 'updicon']] != [2, ['cup', 'updicon…. Alone: `tests/run.sh test_pages.Pages.test_a_check_drops_its_status_tail_before_any_button_moves`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

22. **test_pages.Pages.test_go_first_sends_a_card_in_line_to_the_front fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: never true: !!document.querySelector('.minecard [data-revmine]'). Alone: `tests/run.sh test_pages.Pages.test_go_first_sends_a_card_in_line_to_the_front`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

23. **test_pages.Pages.test_undo_last_save_lists_only_what_it_changes fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: Lists differ: [['/api/rules/check', {'config': {'title': 'Test [2004 char…. Alone: `tests/run.sh test_pages.Pages.test_undo_last_save_lists_only_what_it_changes`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

24. **test_pages.Pages.test_send_to_my_session_tells_the_session_on_the_branch_and_a_finding_told_waits_muted fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: never true: /^Sent to your sessio…. Alone: `tests/run.sh test_pages.Pages.test_send_to_my_session_tells_the_session_on_the_branch_and_a_finding_told_waits_muted`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

25. **test_pages.Pages.test_the_bell_turns_notifications_off_and_on_at_once fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: browser.BrowserError: TypeError: window.answer is not a function. Alone: `tests/run.sh test_pages.Pages.test_the_bell_turns_notifications_off_and_on_at_once`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

26. **test_pages.Pages.test_ocean_stays_light_on_a_dark_mac_with_a_blue_header fails on v1.151.2.** *(S · bug)* Found by the tests job, the full suite on release v1.151.2 (2026-10-10 07:39), and it fails alone too. First error: AssertionError: 1.223705227792079 not greater than or equal to 4.5 : rgb(3, 105,…. Alone: `tests/run.sh test_pages.Pages.test_ocean_stays_light_on_a_dark_mac_with_a_blue_header`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.


## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **The README fits on one screen; its 34-row "To / Do this" table becomes a "How do I…" page in the docs.** *(M · docs)* The maintainer, 2026-10-12, on the README's Daily use table: "readme doesn't look friendly at all so much text", then "yes" to the three lines below. Today README.md is 4,700 words: ten long "what it does" bullets, Install with every macOS prompt, Daily use's table of 34 rows whose cells run to several sentences, the "Why PR Watch is light" table, then the docs list. Expected: README.md at about 300 words, by the writing-std skill: the title and one line on what PR Watch is; the themes picture (docs/using/themes/themes.png, retaken at each release as today); five short lines on what it does (each one line, ≤ 12 words); Install in 3 steps (download the DMG, drag to Applications, Open Anyway once) and one line for a git checkout, each linking docs/install for more; one line for the first run (the setup asks for your repos); the docs list as today; the coffee line. The table moves to docs/using/how-do-i/README.md (listed in docs/README.md and docs/using/README.md): the same 34 questions, grouped under a few headings (Checking, Reviews, Your PRs, Settings, Logs and errors), each answer one or two short lines with a link to the page that tells the rest; nothing the table says is lost, the long parts go to the pages they link. "Why PR Watch is light" moves to docs/how-it-works/README.md as is. The tests that read the README or its links (test_docs and the like) follow the new places. Tests: README.md under 400 words; every link in it and in the new page resolves; each of the 34 questions is a row or line on the new page.
   Confirmed: the maintainer, 2026-10-12: "yes for readme" (to: README on one screen, the table to a "How do I…" page, "Why PR Watch is light" to how-it-works).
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
   Part 3 built 2026-10-12: its commands are fixed at its start, in don't-ask mode: the repo's build and test
   commands, git add, commit --amend, the push with a lease to its own branch, gh on the PR; nothing waits on a prompt.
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
