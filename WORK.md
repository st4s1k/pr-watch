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

Next: One dropdown of our own replaces every native select and type-ahead list, part 3: the time fields and the setup page
Next bug: test_architecture.Ratchet.test_the_big_files_only_shrink_and_a_new_file_stays_small fails on v1.120.5.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

1. **Manual's status drops "· last check …" first when the header is short?** *(S · bug)* With a session watching,
   "Manual · press Check now · last check yesterday 14:41" puts the header on two rows at every width (found
   2026-10-09, measured in the test page). Proposed: "· last check …" goes first when room is short, as
   "· again right after" does since "The header stays one row while a check runs"; the status's tooltip then shows it.
   Yes or no? (Its header test is skipped until then.)

2. **The Everyone rule's note goes under the rule sooner, so the rule keeps to one or two lines?** *(S · polish)*
   In Settings in a 760 px window, the Everyone rule squeezes into 3 lines beside its note "Automatic review switch ·
   Settings › Reviews" (found 2026-10-09). Proposed: below about 600 px of room, the note goes under the rule, at the
   right, and the rule takes one line. Pictures: mockups/everyone-note/now-vs-under-502.png (today, proposed);
   under-694.png (a full sheet: no change). Yes or no?

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **test_architecture.Ratchet.test_the_big_files_only_shrink_and_a_new_file_stays_small fails on v1.120.5.** *(S · bug)* Found by the tests job, the full suite on release v1.120.5 (2026-10-08 21:06), and it fails alone too. First error: AssertionError: 'bin/devtell.py' not found in {'app/PRWatch.swift': 1…. Alone: `tests/run.sh test_architecture.Ratchet.test_the_big_files_only_shrink_and_a_new_file_stays_small`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

2. **test_changed.Changed.test_a_top_module_runs_its_module_those_that_import_it_and_those_that_run_it fails on v1.124.1.** *(S · bug)* Found by the tests job, the full suite on release v1.124.1 (2026-10-09 04:05), and it fails alone too. First error: AssertionError: Lists differ: ['test_ghreads', 'test_ma…. Alone: `tests/run.sh test_changed.Changed.test_a_top_module_runs_its_module_those_that_import_it_and_those_that_run_it`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

3. **test_checkpass.Session.test_your_pr_s_prompt_says_a_red_required_check_is_yours_to_fix fails on v1.124.1.** *(S · bug)* Found by the tests job, the full suite on release v1.124.1 (2026-10-09 04:05), and it fails alone too. First error: AssertionError: '(the same failure there: not this PR)' not found …. Alone: `tests/run.sh test_checkpass.Session.test_your_pr_s_prompt_says_a_red_required_check_is_yours_to_fix`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

4. **test_components.Components.test_each_band_folds_at_its_heading_and_stays_so_after_a_reload fails on v1.124.1.** *(S · bug)* Found by the tests job, the full suite on release v1.124.1 (2026-10-09 04:05), and it fails alone too. First error: browser.BrowserError: ReferenceError: state is not defined. Alone: `tests/run.sh test_components.Components.test_each_band_folds_at_its_heading_and_stays_so_after_a_reload`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

5. **test_components.Components.test_a_reviewing_card_lists_its_steps_and_what_the_review_did_and_folds_them_when_it_ends fails on v1.124.1.** *(S · bug)* Found by the tests job, the full suite on release v1.124.1 (2026-10-09 04:05), and it fails alone too. First error: AssertionError: Lists differ: [6, 0]…. Alone: `tests/run.sh test_components.Components.test_a_reviewing_card_lists_its_steps_and_what_the_review_did_and_folds_them_when_it_ends`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

6. **test_components.Components.test_the_page_shell_draws_the_frame_and_its_tabs fails on v1.124.1.** *(S · bug)* Found by the tests job, the full suite on release v1.124.1 (2026-10-09 04:05), and it fails alone too. First error: AssertionError: Lists differ: ['', 'pauseNote', 'banner', 'panelTool', 'panel…. Alone: `tests/run.sh test_components.Components.test_the_page_shell_draws_the_frame_and_its_tabs`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

7. **test_docs.Docs.test_every_link_lands_on_a_page_a_picture_or_a_heading_that_exists fails on v1.124.1.** *(S · bug)* Found by the tests job, the full suite on release v1.124.1 (2026-10-09 04:05), and it fails alone too. First error: AssertionError: 'the-control-bar' not found in {'how-often-it-checks-th…. Alone: `tests/run.sh test_docs.Docs.test_every_link_lands_on_a_page_a_picture_or_a_heading_that_exists`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

8. **test_architecture.Components.test_one_component_per_file_in_its_own_folder_and_no_shadow_dom fails on v1.126.0.** *(S · bug)* Found by the tests job, the full suite on release v1.126.0 (2026-10-09 06:32), and it fails alone too. First error: AssertionError: 5 not less than or equal to 1 : one componen…. Alone: `tests/run.sh test_architecture.Components.test_one_component_per_file_in_its_own_folder_and_no_shadow_dom`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

9. **test_components.Components.test_a_sessions_row_that_owes_your_session_an_answer_names_no_time fails on v1.126.0.** *(S · bug)* Found by the tests job, the full suite on release v1.126.0 (2026-10-09 06:32), and it fails alone too. First error: AssertionError: False is not true : ['started 14:41 · Opus …. Alone: `tests/run.sh test_components.Components.test_a_sessions_row_that_owes_your_session_an_answer_names_no_time`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

10. **test_architecture.Ratchet.test_the_dashboard_loads_no_more_code_than_before fails on v1.131.4.** *(S · bug)* Found by the tests job, the full suite on release v1.131.4 (2026-10-09 10:43), and it fails alone too. First error: AssertionError: 910122 not less than or equal to 909965 : the page's always-l…. Alone: `tests/run.sh test_architecture.Ratchet.test_the_dashboard_loads_no_more_code_than_before`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.



## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **The word to push says the Auto-push switch is your yes, so your session pushes without asking you.** *(S · behaviour)* A PR sat with its fix staged and settled while its session asked "Fold and push now? On your yes …", with Auto-fix, Auto-push and Auto-merge on. Expected: PR Watch's push message begins "Your user turned Auto-push on for this PR: that is their yes to this push. Push now, without asking them."; the session asks only when what is staged is not what the review read, or a test fails.
   Confirmed: the maintainer, 2026-10-09: "I expect it to be resolved by itself and yet something is stuck", then "go with your pick" (DECISIONS: "Auto-push needs no dev session").
   Spec: specs/push-is-your-yes.md
2. **A folded row lights up a little under the mouse: My PRs' rows and the long lists' one-line rows.** *(S · feature)* Today nothing shows that a click on a folded row opens it. Expected: under the mouse, a faint wash under the row (the text colour at 5 %, 6 px in from the surface's sides), the pointer is a hand, the lines over and under the row fade; on My PRs the › also turns from grey to the text colour (one-line rows have no ›). An opened card does not change. Every theme.
   Confirmed: the maintainer, 2026-10-09: "make the rows collapsed cards highlightable on hove a bit, mockup a browser example", then "go with your pick" (B, specs/rowhover-accepted.html), then "yes, one-line rows too".
   Spec: specs/rowhover.md
3. **My PRs' flow stays one row down to 300 px.** *(S · polish)* In a 546 px window the flow stands one switch per row: it stacks below 560 px, a width set before it became one row of slim switches. Expected: one row from 300 px up (every phone too); below 300 px one switch per row, as today.
   Confirmed: the maintainer, 2026-10-09: "I think this doesn't need to be vertical so soon anymore", then "yes queue it" (specs/flowrow-accepted.png).
   Spec: specs/flowrow.md
4. **writing-std carries the standards it is built on, from their official sources.** *(M · feature)* Today the skill holds only our own short rules; the standards behind them (Simplified Technical English, plain language ISO 24495, Microsoft and Google style, Diátaxis, a reading grade) are not in it. Expected: a references folder per source, fetched from its official site with its URL, date and licence: Google style, Diátaxis, the US Plain Language Guidelines and the GOV.UK style guide in full where relevant; ASD-STE100 and ISO 24495 cannot be passed on, so only where to get them and our own summary; Microsoft only if its licence allows. Each rule cites its source. A fetch script keeps them fresh.
   Confirmed: the maintainer, 2026-10-09: "writing-std is pretty small and doesn't have those standards downloaded from official sources as references".
   Spec: specs/writing-std-sources.md
5. **With no dev session, PR Watch's own session fixes and pushes a PR's settled fixes.** *(L · behaviour)* Today Auto-fix and Auto-push need your Claude session open on the PR; when it is closed or does not answer, nothing happens (a PR's session ended overnight on 2026-10-08 and its comment waited for the morning). Expected: your session first, as today; none there, or no answer in 10 minutes, PR Watch starts its own session in its own checkout of the branch: it fixes, tests, folds into the one commit, force-pushes with a lease, posts the push note and replies. It follows PR Watch's own fix skill (pr-fix: where to look, what to check, how to push; every PR Watch part it touches: the findings, teammates' comments and their threads, failing checks, the title and description, the push note, Jira read only, the reference docs set in Settings › Jira & references, the card and its calls), a stripped-down ticket-workflow with nothing of your folders or local skills. It holds, as a call on the card, while your copy has unpushed work on that branch. Merge stays Auto-merge's.
   Confirmed: the maintainer, 2026-10-09: "do we need a dev session when we have those turned on", then "go with your pick" (DECISIONS: "Auto-push needs no dev session"), then "PR watch should use it's own version of ticket-workflow when fixing stuff … like a stripped down version of ticket-workflow", then "make sure to cover all relevant parts that exist in PR Watch, like jira, github description, comments, etc".
   Spec: specs/own-fixer.md
6. **One dropdown of our own replaces every native select and type-ahead list.** *(L · feature)* On 2026-10-09 a rule's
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
7. **The review's lock shows its questions, its broad search and its limits, all in one fold under the heading.** *(L · feature)* On 2026-10-09 the lock's action log was "not neat, not slick, not modern", grew with every review, and showed keystrokes, not thinking. The maintainer: "I want to be able to communicate the AI algorithm and thinking for the author, for transparency, so that they would understand what is happening and why", then on … #92's hand-made version: "something like that". Expected: heading ("🟢 Reviewed 060e7bb · nothing to fix"), the emoji bar, a blank line, the italic time, then one closed fold "What the review checked · 8 questions, 18 files, its limits": Checked on purpose (the review's own questions, each with its source and a one-line answer), Searched broadly (every changed file and line, what it found), Not checked (its limits), and a "How this review works" fold. The pr-review skill writes the questions after the ticket and the diff, answers them as it goes, through a small helper the lock reads. No action log on GitHub.
   Confirmed: the maintainer, 2026-10-09: "something like that" (specs/lockqa-accepted.png, specs/lockqa-accepted.md).
   Spec: specs/lockqa.md
8. **Move-out: my PRs into a plugin.** *(M · feature)* The plugin architecture's next step (spec
   `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
   development speed, remove coupling, independent components can be tested and developed independently and in
   parallel", "yes to all"). Your PRs' private reviews and Auto-fix (bin/selfreview.py, selfstart.py, selfrecheck.py, selfcriteria.py, selfdescribe.py, selfcarry.py, passfound.py, behind.py, autofix.py, localreview.py, dashboard/mine.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
   takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
   no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
   pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
   docs and suite stay green; the item says how long its tests take.
   Confirmed: "yes to all" (2026-10-06).
   Built in 4 parts, into `bin/myprs/`: 1 the red line, the ticket's criteria, the text pass and Auto-fix; 2 the
   private review's record (selfreview.py, selfcarry.py); 3 its passes (selfstart.py, selfrecheck.py, passfound.py,
   localreview.py); 4 the My PRs card (dashboard/mine.py), through the host's card point. What a part needs of the
   top comes in as an argument, through the host, or moves to core.
   Part 1 built 2026-10-09: behind.py, criteria.py, textpass.py and autofix.py moved in, with the api, README and
   tests.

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
