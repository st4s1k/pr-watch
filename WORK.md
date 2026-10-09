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

Next: Start on a ticket, part 5: a story's subtasks in order
Next bug: test_architecture.Ratchet.test_the_dashboard_loads_no_more_code_than_before fails on v1.144.0.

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

1. **test_architecture.Ratchet.test_the_dashboard_loads_no_more_code_than_before fails on v1.144.0.** *(S · bug)* Found by the tests job, the full suite on release v1.144.0 (2026-10-09 22:57), and it fails alone too. First error: AssertionError: 969580 not less than or equal to 969488 : the page's always-l…. Alone: `tests/run.sh test_architecture.Ratchet.test_the_dashboard_loads_no_more_code_than_before`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

2. **test_mainci.CardsKeepIt.test_a_failed_read_of_main_leaves_the_cards_read fails on v1.144.0.** *(S · bug)* Found by the tests job, the full suite on release v1.144.0 (2026-10-09 22:57), and it fails alone too. First error: AttributeError: module 'cardread' has no attribute 'behind'. Alone: `tests/run.sh test_mainci.CardsKeepIt.test_a_failed_read_of_main_leaves_the_cards_read`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

3. **test_mainci.CardsKeepIt.test_the_repo_s_cards_keep_main_s_ci_and_its_first_red fails on v1.144.0.** *(S · bug)* Found by the tests job, the full suite on release v1.144.0 (2026-10-09 22:57), and it fails alone too. First error: AttributeError: module 'cardread' has no attribute 'behind'. Alone: `tests/run.sh test_mainci.CardsKeepIt.test_the_repo_s_cards_keep_main_s_ci_and_its_first_red`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

4. **test_minechecks.MineChecks.test_a_card_from_before_the_count_is_read_once fails on v1.144.0.** *(S · bug)* Found by the tests job, the full suite on release v1.144.0 (2026-10-09 22:57), and it fails alone too. First error: AttributeError: module 'cardread' has no attribute 'behind'. Alone: `tests/run.sh test_minechecks.MineChecks.test_a_card_from_before_the_count_is_read_once`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

5. **test_minechecks.MineChecks.test_an_unchanged_pr_is_not_read_again_and_keeps_its_checks fails on v1.144.0.** *(S · bug)* Found by the tests job, the full suite on release v1.144.0 (2026-10-09 22:57), and it fails alone too. First error: AttributeError: module 'cardread' has no attribute 'behind'. Alone: `tests/run.sh test_minechecks.MineChecks.test_an_unchanged_pr_is_not_read_again_and_keeps_its_checks`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

6. **test_minechecks.MineChecks.test_a_check_that_ends_is_read_though_the_head_and_updated_at_stay fails on v1.144.0.** *(S · bug)* Found by the tests job, the full suite on release v1.144.0 (2026-10-09 22:57), and it fails alone too. First error: AttributeError: module 'cardread' has no attribute 'behind'. Alone: `tests/run.sh test_minechecks.MineChecks.test_a_check_that_ends_is_read_though_the_head_and_updated_at_stay`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

7. **test_minechecks.MineChecks.test_an_answer_without_the_count_keeps_the_last_one_and_asks_again fails on v1.144.0.** *(S · bug)* Found by the tests job, the full suite on release v1.144.0 (2026-10-09 22:57), and it fails alone too. First error: AttributeError: module 'cardread' has no attribute 'behind'. Alone: `tests/run.sh test_minechecks.MineChecks.test_an_answer_without_the_count_keeps_the_last_one_and_asks_again`. Find why: the item that brought it (its release notes), a test written but never run, or a real break; fix the code or the test so it passes for the right reason; its assertions stay unless the feature changed them on purpose.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **Start on a ticket: PR Watch's own session plans it, asks you on the page, builds a draft PR.** *(L · feature)* Start on a To Do ticket starts PR Watch's own session (one per story, its subtasks in order) in PR Watch's own clone, by a new shipped skill pr-implement (made with create-skill, neutral like pr-fix, a stripped ticket-workflow): it reads the ticket and the reference docs, picks the repo, writes a plan per acceptance criterion, asks you when unsure, waits for Build it, builds with a test per criterion, and opens a draft PR; then My PRs' flow takes over and the same session answers the findings. Questions show on the row in amber and you answer in the ticket's card, also from the phone. The card: the question, the steps, the repo, the criteria, Open terminal, Open in Jira, Stop and Resume. Nobody else may be on the ticket (a branch or PR with the key, your session, a WORK.md; a new claim-ticket command). One Jira write: To Do to In Progress when the build starts. A guard hook refuses merge, pushes to other branches and writes outside its folders, whatever the prompt says.
   Confirmed: the maintainer, 2026-10-09: "wanna new view of jira tasks asignet to me, with details from jira like sprint and stuff, not much, enough to fit in a line, and I want a feature to start implementing it … another universal skill like pr-fix inspired by ticket-workflow", "with toggles like auto-implement", "that new flow should accept extensions, like prompts / skills … I could connect my ticket workflow skill to it, or select a MD file on my mac with rules", then "I'll leave it up to you to improve and brainstorm about it" and "feel free to use adversareal debating whenever you see fit" (the design: specs/mytickets-design.png, after a critic and a rival designer argued over the first draft).
   Spec: specs/mytickets.md (part 2)
   Built in 6 parts: 1 the pr-implement skill, shipped and installed like pr-fix, and the commands it reports with
   (step, ask, its plan.md read); 2 the guard: a hook in its session's settings (and the own fixer's) refuses merge,
   pushes to another branch, a force without the lease, writes outside its folders and Jira writes; 3 the claim:
   nobody else on the ticket (claim-ticket, unclaim-ticket, the row says who); 4 Start, the plan and Build it: one
   session per story in PR Watch's own clone, the one Jira move, the row's states, the Implementing model; 5 a
   story's subtasks in order: Start on another subtask of a story PR Watch's session holds waits ("Waits for
   ABC-11's PR", blockers first, then Jira's rank), and the session takes it once that PR merged; a ticket
   reassigned, Done or out of the sprint stops it before the push; 6 the card: the question and your answer through
   the messenger, the steps, the repo, the criteria, Stop and Resume (part 4 split in two on 2026-10-09: the
   subtasks' order was too much for one build).
   Part 1 built 2026-10-09: the pr-implement skill ships and installs like pr-fix; the session reports with
   `pr-watch-ctl.sh step` and `ask`, kept in the ticket's folder beside its plan.md, read for the row and the card.
   Part 2 built 2026-10-09: the guard (bin/guard/, a PreToolUse hook) holds the own fixer to its limits from its
   launch; part 4 gives it to the implementing session with `guard.limits([worktree, ticket folder], keys=[...])`.
   Part 3 built 2026-10-09: the claim. The row says who is on a ticket (your PR or a teammate's, your session, your
   claim, your WORK.md, a branch on origin); `claim-ticket` and `unclaim-ticket`; a claimed ticket's step says stop.
   Part 4's Start asks `tickets.taken(...)` and refuses when it gives anyone; it reads the one key's branches again
   first, and leaves out its own session's branch and draft PR.
   Part 4 built 2026-10-09: Start, the plan and Build it. Start on a To Do ticket nobody is on starts PR Watch's
   session in a worktree of its clone at main, keyed by the story (bin/ticketstart.py, bin/tickets/start.py); Build
   it tells the session, then moves the ticket to In Progress; the row says each state (Start, Planning, Asks you,
   Plan ready + Build it, Building, Draft PR, Could not start + Start, ended + Resume); "Implementing a ticket" in
   Model per review. Not yet: a second Start on a story PR Watch holds is refused (part 5); the phone hides Build it
   until the card (part 6).
   Pinned: right after "My tickets: your Jira tickets, one line each."
2. **Plan, Build and Ready: My tickets' flow runs by itself.** *(M · feature)* At the top of My tickets, a stepper like My PRs' flow: Plan (PR Watch plans by itself each To Do ticket of your active sprints that nobody is on and nothing blocks, inside the working hours), Build (it builds after the plan without your Build it, for tickets up to 3 points), Ready (it marks the draft PR ready once the private review leaves nothing open and the tests ran), then "then My PRs: Review, Fix, Push, Merge". All off by default. Sessions at once 1 to 4, default 1.
   Confirmed: the maintainer, 2026-10-09: "wanna new view of jira tasks asignet to me, with details from jira like sprint and stuff, not much, enough to fit in a line, and I want a feature to start implementing it … another universal skill like pr-fix inspired by ticket-workflow", "with toggles like auto-implement", "that new flow should accept extensions, like prompts / skills … I could connect my ticket workflow skill to it, or select a MD file on my mac with rules", then "I'll leave it up to you to improve and brainstorm about it" and "feel free to use adversareal debating whenever you see fit" (the design: specs/mytickets-design.png, after a critic and a rival designer argued over the first draft).
   Spec: specs/mytickets.md (part 3)
   Pinned: right after "Start on a ticket: PR Watch's own session plans it, asks you on the page, builds a draft PR."
3. **Your instructions: your own rules and skills on top of PR Watch's skill.** *(M · feature)* Settings › Tickets › Your instructions: a plain list of files on your Mac, installed skills and pasted text, for every repo or one repo; they come on top of pr-implement, the repo's own after every repo's, and the guard stays above them all. A gone file stops the start and says so on the row. "Start in my session": a skill picked here (for you, ticket-workflow) gets a row menu item that opens your own Claude session with it on that ticket; you drive it. One module builds the extra prompt, so Fix can take the same list later.
   Confirmed: the maintainer, 2026-10-09: "wanna new view of jira tasks asignet to me, with details from jira like sprint and stuff, not much, enough to fit in a line, and I want a feature to start implementing it … another universal skill like pr-fix inspired by ticket-workflow", "with toggles like auto-implement", "that new flow should accept extensions, like prompts / skills … I could connect my ticket workflow skill to it, or select a MD file on my mac with rules", then "I'll leave it up to you to improve and brainstorm about it" and "feel free to use adversareal debating whenever you see fit" (the design: specs/mytickets-design.png, after a critic and a rival designer argued over the first draft).
   Spec: specs/mytickets.md (part 4)
   Pinned: right after "Plan, Build and Ready: My tickets' flow runs by itself."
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
7. **Move-out: my PRs into a plugin.** *(M · feature)* The plugin architecture's next step (spec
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
