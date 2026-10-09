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

Next: One dropdown of our own replaces every native select and type-ahead list, part 2: the rest
Next bug: Rules lines are cut in Settings when the window is under about 860 px wide.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

1. **Manual's status drops "· last check …" first when the header is short?** *(S · bug)* With a session watching,
   "Manual · press Check now · last check yesterday 14:41" puts the header on two rows at every width (found
   2026-10-09, measured in the test page). Proposed: "· last check …" goes first when room is short, as
   "· again right after" does since "The header stays one row while a check runs"; the status's tooltip then shows it.
   Yes or no?

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **Rules lines are cut in Settings when the window is under about 860 px wide.** *(S · bug)* Found while fixing the
   gallery test (2026-10-09). In a full Settings sheet the Rules field is 694 px wide; in a window 760 px wide it is 502 px,
   and its Everyone line ("PRs get Full review · approval manual · conflicts on · checks on") runs past its box. The
   gallery's Rules states drawn 560 px wide show 23 cut boxes. Why: a rule's settings stay on one line (`.rr-s`, `.rr-opt`
   nowrap) until `@media (max-width: 700px)` in dashboard/ui/rules/rules.css, which keys on the window, not on the field.
   Fix: wrap by the field's own width (a container query on `.rulesf`), as the phone already wraps. Test: Settings in a
   760 px window shows no Rules box whose content is wider than it, with the gallery's mockup rules.

2. **A conflict pass tries to read back the comment it posted, and Errors files the refused read as a gap in its list.** conflict-end answers only "suggestions posted as one PR comment", so the pass reads the PR's last comment with gh api to check the text went whole; nothing is missing from its list, yet Errors asks you to send the step to whoever keeps pr-watch. *(S · bug)* Errors record 68b8207901dd (2026-10-09 07:09:03Z, warning, background reviews: "Conflict pass of … #97: a step was refused: gh api --hostname github.….com repos/…-…/…-…/issues/97/comments --jq ".[-1].body"", https://github.….com/…-…/…-…/pull/97). The session (c5a48cf5-b99f-4aeb-ab44-6e442626bad4, transcript ~/.claude/projects/-Users-…-Workspace-tickets--pr-watch-checkouts--passes-…-97/c5a48cf5-b99f-4aeb-ab44-6e442626bad4.jsonl) did all three steps: conflict-start, the suggestions file, conflict-end ("suggestions posted as one PR comment"). Then it ran the read "— to confirm the posted suggestions are complete"; don't-ask mode refused it, and the pass ended saying it could not read the comment back. The comment was posted. Where: end() in bin/conflicts.py (its answer drops the posted comment's id and html_url), PROMPT step 3 there (says nothing of what conflict-end confirms), allowed_tools() there (stays as it is, per DECISIONS "A background session's allowed list stays tight": gh api can write). Fix: conflict-end answers with the comment's link and that it holds the whole suggestions file ("posted as one PR comment: <url>, the whole file"); the prompt's step 3 says conflict-end posts the file as written and prints the link, so there is nothing to read back. The same for the private case ("kept on the My PRs card"). Test: end() on a team PR returns the posted comment's html_url in its message; the prompt's step 3 says there is nothing to read back; allowed_tools() still has no gh.

3. **Pulse has a way back: "‹ Dashboard" at its top left, and ⌘1 works from it.** *(S · bug)* On 2026-10-09 the
   maintainer pressed Pulse in the desktop app (v1.132.1): it opened in the same window (PRWatch.swift
   createWebViewWith: the app's own pages load in its window), and the page has no button, so there was no way back:
   "how do I exit the pulse", "seems like it opened in the same window", then "keep it like that, but add a button".
   ⌘1 (View → Dashboard) does nothing there either: show(hash: nil) loads only when the host, the port or a hash
   differs, and #pulse alone differs. Expected: Pulse still opens in the same window. Its top line starts with a plain
   blue link "‹ Dashboard" (look A's links), before the title "Pulse", in the app and in a browser alike; a click clears
   #pulse and the dashboard shows as it was. ⌘1 from Pulse brings the dashboard back too (show(hash: nil) loads the base
   when the page's URL has a fragment). The tour's Pulse stop and docs/using/pulse/README.md say how to go back. Where:
   dashboard/ui/pulse/pulse.js (its top line), pulse.css, app/PRWatch.swift show(hash:activate:). Tests: Pulse draws the
   link first in its top line; a click on it leaves #pulse and the dashboard's bands show; the app's show(hash: nil)
   loads the base when the URL ends in #pulse.
   Confirmed: the maintainer, 2026-10-09: "yes" to "‹ Dashboard at the top left of Pulse, before its title, plain blue;
   it or ⌘1 brings the dashboard back in the same window".
4. **On a phone, the Everyone rule's note "Automatic review switch · Settings › Reviews" runs off the row's right edge.** *(S · bug)* Found by the review of "A rule's word pickers open their list as wide as the widest name in it." (2026-10-09), in a 320 px shot of Settings › Repos & rules. Where: `.rr-src` in dashboard/ui/rules/rules.css never wraps (`white-space: nowrap`), and the built-in Everyone row (dashboard/ui/rulebuiltin/rulebuiltin.js) puts that long note beside its sentence. Fix: below 700 px the note wraps, or goes under the sentence, so nothing sticks out of the row. Test: at 320 px, every part of each rule row ends inside the row.
5. **A full review may open a page in your browser: its list allows every gh command.** *(S · bug)*
   Found by the review of "A private pass may open a page in your browser" (2026-10-09). The full background review's
   list allows `Bash(gh *)` (allowed_tools() in bin/reviewtools.py), and it starts with no refused list. So
   `gh pr view 7 --web`, `gh browse` or `gh repo view -w` would open a browser window on your screen. Nothing has done
   it yet. Fix: launch it with --disallowedTools: bin/ghbrowser.py's rules, plus gh browse and the --web of the other
   gh commands it may run (repo view, issue view and list). Test: those are refused; `gh pr view 7 --comments` and
   `gh run list -R acme/api -w ci.yml` still run.
6. **My PRs' flow sits in one row: the switches joined end to end, each name centred under its switch, its words on hover.** *(S · bug)* On 2026-10-09 (v1.132.10, a band about 600 px wide) the flow's words wrapped onto 2 or 3 lines ("your / session / fixes"), the steps sat at uneven heights and the lines between them were short stubs. The maintainer: "I don't like how this looks", "A" to the stepper mockup, then "no need for those hints under the names, make the names hoverable as tooltips". Expected: four equal columns, each the switch on top and its name under it, one line, centred; no words under the names (here and stacked on a phone); a name's hover and focus show its "?" words, as today; the switches on one level, the line between two running switch edge to switch edge, green when both are on, dashed grey otherwise. Below 560 px the flow stacks one step per row, as today. Where: dashboard/ui/mineflow/mineflow.css and mineflow.js (STEPS lose their words), the tour's flow stop, docs/using/my-prs/README.md. Tests: at 600 px each name one line with nothing under it, the tracks level, each line ends within 14 px of its tracks; hover on a name shows its words; at 500 px stacked.
   Confirmed: the maintainer, 2026-10-09: "A", then "no need for those hints under the names, make the names hoverable as tooltips" (specs/mineflow-stepper-accepted.png).
   Spec: specs/mineflow-stepper.md
7. **The header's tests know today's parts.** *(S · bug)* Found on 2026-10-09 while building "The header stays one
   row while a check runs", measured in the test page. `test_the_wrapped_header_works_in_every_theme` and
   `test_the_header_keeps_to_one_line_with_an_update_waiting` fail on main: they list the header's parts without
   `controls` (Check now and the interval), the line before Power (`sep powsep`) and `powerBtn` (`two_rows` and `RIGHT`
   in tests/test_pages.py). The rows at 700 px are [titlebox, chip, controls] and [hright, pulseLink, updBtn,
   versionBtn, coffeeBtn, themepick, bellBox, gearBtn, sep powsep, powerBtn]. Expected: the tests name today's parts:
   Power last, at the right edge; the line before it left out of the even gaps.
   `test_the_header_keeps_to_one_line_with_the_longest_chips` fails too: "Can't reach GitHub · VPN?" with an update
   waiting is one row from 1240 px, not 1100; its Manual case waits for the question under "Waiting for the
   maintainer".
8. **test_architecture.Ratchet.test_the_big_files_only_shrink_and_a_new_file_stays_small fails on v1.120.5.** *(S · bug)* Found by the tests job, the full suite on release v1.120.5 (2026-10-08 21:06), and it fails alone too. First error: AssertionError: 'bin/devtell.py' not found in {'app/PRWatch.swift': 1…. Alone: `tests/run.sh test_architecture.Ratchet.test_the_big_files_only_shrink_and_a_new_file_stays_small`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

9. **test_changed.Changed.test_a_top_module_runs_its_module_those_that_import_it_and_those_that_run_it fails on v1.124.1.** *(S · bug)* Found by the tests job, the full suite on release v1.124.1 (2026-10-09 04:05), and it fails alone too. First error: AssertionError: Lists differ: ['test_ghreads', 'test_ma…. Alone: `tests/run.sh test_changed.Changed.test_a_top_module_runs_its_module_those_that_import_it_and_those_that_run_it`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

10. **test_checkpass.Session.test_your_pr_s_prompt_says_a_red_required_check_is_yours_to_fix fails on v1.124.1.** *(S · bug)* Found by the tests job, the full suite on release v1.124.1 (2026-10-09 04:05), and it fails alone too. First error: AssertionError: '(the same failure there: not this PR)' not found …. Alone: `tests/run.sh test_checkpass.Session.test_your_pr_s_prompt_says_a_red_required_check_is_yours_to_fix`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

11. **test_components.Components.test_each_band_folds_at_its_heading_and_stays_so_after_a_reload fails on v1.124.1.** *(S · bug)* Found by the tests job, the full suite on release v1.124.1 (2026-10-09 04:05), and it fails alone too. First error: browser.BrowserError: ReferenceError: state is not defined. Alone: `tests/run.sh test_components.Components.test_each_band_folds_at_its_heading_and_stays_so_after_a_reload`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

12. **test_components.Components.test_a_reviewing_card_lists_its_steps_and_what_the_review_did_and_folds_them_when_it_ends fails on v1.124.1.** *(S · bug)* Found by the tests job, the full suite on release v1.124.1 (2026-10-09 04:05), and it fails alone too. First error: AssertionError: Lists differ: [6, 0]…. Alone: `tests/run.sh test_components.Components.test_a_reviewing_card_lists_its_steps_and_what_the_review_did_and_folds_them_when_it_ends`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

13. **test_components.Components.test_the_page_shell_draws_the_frame_and_its_tabs fails on v1.124.1.** *(S · bug)* Found by the tests job, the full suite on release v1.124.1 (2026-10-09 04:05), and it fails alone too. First error: AssertionError: Lists differ: ['', 'pauseNote', 'banner', 'panelTool', 'panel…. Alone: `tests/run.sh test_components.Components.test_the_page_shell_draws_the_frame_and_its_tabs`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

14. **test_docs.Docs.test_every_link_lands_on_a_page_a_picture_or_a_heading_that_exists fails on v1.124.1.** *(S · bug)* Found by the tests job, the full suite on release v1.124.1 (2026-10-09 04:05), and it fails alone too. First error: AssertionError: 'the-control-bar' not found in {'how-often-it-checks-th…. Alone: `tests/run.sh test_docs.Docs.test_every_link_lands_on_a_page_a_picture_or_a_heading_that_exists`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

15. **test_architecture.Components.test_one_component_per_file_in_its_own_folder_and_no_shadow_dom fails on v1.126.0.** *(S · bug)* Found by the tests job, the full suite on release v1.126.0 (2026-10-09 06:32), and it fails alone too. First error: AssertionError: 5 not less than or equal to 1 : one componen…. Alone: `tests/run.sh test_architecture.Components.test_one_component_per_file_in_its_own_folder_and_no_shadow_dom`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

16. **test_components.Components.test_a_sessions_row_that_owes_your_session_an_answer_names_no_time fails on v1.126.0.** *(S · bug)* Found by the tests job, the full suite on release v1.126.0 (2026-10-09 06:32), and it fails alone too. First error: AssertionError: False is not true : ['started 14:41 · Opus …. Alone: `tests/run.sh test_components.Components.test_a_sessions_row_that_owes_your_session_an_answer_names_no_time`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

17. **test_architecture.Ratchet.test_the_dashboard_loads_no_more_code_than_before fails on v1.131.4.** *(S · bug)* Found by the tests job, the full suite on release v1.131.4 (2026-10-09 10:43), and it fails alone too. First error: AssertionError: 910122 not less than or equal to 909965 : the page's always-l…. Alone: `tests/run.sh test_architecture.Ratchet.test_the_dashboard_loads_no_more_code_than_before`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.



## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **My PRs' opened card in named parts: Open, Session, Checks, Merge, Review, on its own surface, a › on each row.** *(M · feature)* On 2026-10-09 (v1.132.10) an opened card was seven blocks with no names, a bare "waits for 1 open finding" that is Merge's, lines between some blocks only, and two opened cards ran into each other; nothing showed a row opens and closes. The maintainer: "it is unclear where what starts, a bit of a jumble", then "your pick" to C2 + ›. Expected: a › before each title (right closed, down open); an opened card on a slightly darker flat surface; under its sentence one line, then each part with its name in a muted left column, split by space: Open (findings), Session, Checks (the check's name is its Details link), Merge, Review (summary, AC fold, steps fold with the status line's facts on it); the buttons last. Closed rows as today.
   Confirmed: the maintainer, 2026-10-09: "your pick" to C2 + › (specs/mycard-parts-accepted.png, right column).
   Spec: specs/mycard-parts.md
2. **A finished review is one line on its card; "What it did" opens its steps in a panel, steps left, rows right.** *(M · polish)*
   On 2026-10-09 a card's finished review opened into six step lines and a 4-column table of every action ("What the
   review did · 61 actions", most of them bookkeeping, long text wrapping); the maintainer: "I still hate this", picked
   A (~/Workspace/pr-watch-tools/mockups/reviewdid/reviewdid.png, git-ignored, column A), then shaped the panel
   (mockups/whatitdid/whatitdid.png): "I wanna be able to see all the steps if I need to, no more and N ... more",
   "I want it to collapse for ergonomics, all collapsed", "expand the rows of what it did as much as it can in the
   viewscreen, and then add a scroll bar". Expected: after a pass, the card's last line is "✓ Reviewed in 6 min · 6
   steps · 61 actions" (a skipped step: "4 steps done, 2 skipped") with "What it did" at its right, a blue link; no step
   lines and no table on the card (ui/cardsteps/ cardSteps.finished). "What it did" opens a panel over the page as Logs
   does (its title "What the review did", under it the PR, "review of <head> · <when> · <how long>", Close, Esc closes):
   a summary line (steps done, actions, the findings in amber, comments posted, the verdict when the pass recorded
   them), then two panes (mockups/whatitdid3/whatitdid3.png, column D; the maintainer, on "imagine dozens of rows": "D").
   Left, every step, Lock included, one entry each that never scrolls away: ✓ (or – skipped) its name and "N", what it
   does under it in grey, cut with …; the picked one tinted with a blue edge. Right, the picked step's every row the
   pass recorded, in the order they ran: its what, its why under it in grey, ×N at the right; the app's own
   bookkeeping rows in the faint grey, never hidden; no "N more", nothing cut; this pane scrolls on its own with a
   scrollbar. A click on a step, or ↑ ↓, picks it; the panel opens on the first step with rows. The panel is as tall
   as the window allows less its margins (its title and summary stay); narrow (a phone), the steps sit above the
   rows. The live view while a review runs stays as it is. Tour stop and docs/using/ follow;
   DECISIONS' "A reviewing card lists the review's six steps" says the finished card's line and the panel. Tests: a
   finished card has one line and no table; the panel lists every step on the left; picking one shows all its rows on
   the right, bookkeeping included; a step of 200 rows scrolls in the right pane while the steps stay; ↑ ↓ pick.
   On a card built to "My PRs' opened card in named parts" (queued before this, specs/mycard-parts.md), the one line is
   the last line of the card's Review part, above the buttons, in place of its steps fold.
   Confirmed: the maintainer, 2026-10-09: "go with a and mock up the what it did", then the three requests above on the
   mockup, then "D" (steps on the left, the picked step's rows on the right).
3. **One dropdown of our own replaces every native select and type-ahead list.** *(L · feature)* On 2026-10-09 a rule's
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
   rest. Gallery states for each; tour stops where a stop showed a native menu; dashboard_bytes raised. Tests: each
   former select and datalist opens the component; the list is as wide as its widest choice; the keys pick; typing
   narrows; no <select> or <datalist> is left in dashboard/ (tests/test_architecture).
   Confirmed: the maintainer, 2026-10-09: "makes it a feature" to "one dropdown of our own replaces all 11 ... the author
   and group fields use the same list ... the menu-bar panel's native menu rows stay". Built in 2 parts.
   Part 1 built 2026-10-09: the component (ui/dropdown/) and Settings → Rules (word pickers, author and group fields).
4. **Move-out: my PRs into a plugin.** *(M · feature)* The plugin architecture's next step (spec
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

5. **Move-out: rebase into a plugin.** *(M · feature)* The plugin architecture's next step (spec
   `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
   development speed, remove coupling, independent components can be tested and developed independently and in
   parallel", "yes to all"). Auto-rebase and conflicts (bin/rebase.py, rebasenow.py, rebasestack.py, localbranch.py, rangediff.py, pushcarry.py, conflicts.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
   takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
   no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
   pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
   docs and suite stay green; the item says how long its tests take.
   Confirmed: "yes to all" (2026-10-06).

6. **Move-out: cards into a plugin.** *(M · feature)* The plugin architecture's next step (spec
   `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
   development speed, remove coupling, independent components can be tested and developed independently and in
   parallel", "yes to all"). The cards' read of GitHub (bin/cardread.py, authors.py, ticketkey.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
   takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
   no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
   pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
   docs and suite stay green; the item says how long its tests take.
   Confirmed: "yes to all" (2026-10-06).

7. **Move-out: settings into a plugin.** *(M · feature)* The plugin architecture's next step (spec
   `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
   development speed, remove coupling, independent components can be tested and developed independently and in
   parallel", "yes to all"). Settings, rules and switches (bin/listrules.py, switchhelp.py, the settings parts of setup.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
   takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
   no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
   pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
   docs and suite stay green; the item says how long its tests take.
   Confirmed: "yes to all" (2026-10-06).

8. **Move-out: updates into a plugin.** *(M · feature)* The plugin architecture's next step (spec
   `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
   development speed, remove coupling, independent components can be tested and developed independently and in
   parallel", "yes to all"). Updates (bin/update.py, ghreleases.py, jobfiles.py, jobwait.py, skillsync.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
   takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
   no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
   pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
   docs and suite stay green; the item says how long its tests take.
   Confirmed: "yes to all" (2026-10-06).

9. **Move-out: reviews into a plugin.** *(L · feature)* The plugin architecture's next step (spec
   `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
   development speed, remove coupling, independent components can be tested and developed independently and in
   parallel", "yes to all"). The background reviews (bin/background.py, review-status.py, passloop.py, passcard.py, passmark.py, reviewsteps.py, reviewactions.py, readsnow.py, startsoon.py, switchoff.py, sessionend.py, rogue.py, sessionhistory.py, sessionmemory.py, reviewmodels.py) becomes one feature folder: its api.py (few public functions, typed), README (what it
   takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
   no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
   pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
   docs and suite stay green; the item says how long its tests take.
   Confirmed: "yes to all" (2026-10-06).

10. **Move-out: the watcher into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). The watcher (bin/pr-watchd.py, watch-prs.py): its cycle becomes the host's check hook, its parts the features' becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

11. **Move-out: the server's routes into a plugin.** *(L · feature)* The plugin architecture's next step (spec
    `~/Workspace/pr-watch-tools/specs/plugin-architecture.md`; the maintainer, 2026-10-06: "my goal is to improve
    development speed, remove coupling, independent components can be tested and developed independently and in
    parallel", "yes to all"). dashboard/server.py: each feature's routes in its folder (routes.py), the server a router that mounts them becomes one feature folder: its api.py (few public functions, typed), README (what it
    takes, what it gives, the state files it owns), its hooks on the host, and its own tests on the test kit (seconds,
    no install, no Chrome). Its contract gets type hints checked by pyright in the tests (the first move-out sets
    pyright up, on this Mac only, never shipped). The big files shrink by what moves. No visible change; the tour,
    docs and suite stay green; the item says how long its tests take.
    Confirmed: "yes to all" (2026-10-06).

12. **Move-out: the dashboard's pages into a plugin.** *(L · feature)* The plugin architecture's next step (spec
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
