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

Next: Move-outs, wave 2: My PRs (parts 2 to 4) and cards, built in parallel.
Next bug: A criterion named by a word on a My PRs card breaks letter by letter: "M / et / ric", "W / AR / N / lo / g".

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

- **Re-run and Solve on the card's rows.** The accepted card picture shows Re-run on a failing check and Solve on a
  conflict. Neither exists yet: Re-run would run the check's failed jobs again on GitHub, and Solve has no set
  meaning. Should Re-run be queued as its own item, and what should Solve do? (2026-10-12)
- **Saved configs still say Full review.** Settings and setup saved the old default into almost every config, so the
  Comments only default changes nothing there; What's new tells how to change it. Should the update also move a
  saved Full review to Comments only, once? It cannot tell a saved default from a chosen one. (2026-10-12)
- **A review whose findings stand drops your earlier approval.** A pass that ends with findings that stand puts
  back no approval you gave at the same commit before it; every other pass now does. Should this one put it back
  too? (2026-10-12)
- **PR Watch's own fixer may run any pr-watch-ctl.sh command.** The rule "PR Watch's own sessions may always run its
  own command" allows it, so a teammate's comment could talk it into `auto-merge-on`. Limit it to the words pr-fix
  answers with (ack, not-mine, reply, comment, claim, unclaim, post-replies, report)? (2026-10-12)
- **One reply of yours answers every comment on no line before it.** A reply in the conversation marks each earlier
  teammate's comment there answered, as the item asked, so a second drafted reply is never posted. Should a reply
  answer only the comment it names (its @login or its link)? (2026-10-12)

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **A criterion named by a word on a My PRs card breaks letter by letter: "M / et / ric", "W / AR / N / lo / g".** *(S · bug)* The maintainer, 2026-10-13, a screenshot of trading #196's criteria fold. Its record (self-review/trading/196.json, acs_key API-3937, acs_numbered true) has rows "1" to "6" and two the ticket names by a word, "Metric" and "WARN log" (its observability lines, partly met). dashboard/ui/criteria/criteria.css gives the label column 16px (`grid-template-columns: 16px minmax(0, 1fr) auto`, made for "1" or "•") and the row has `overflow-wrap: anywhere`, so a word breaks inside itself. Expected: the label column is as wide as the fold's widest label (one width for every row, so the texts line up: subgrid over .acrows), at least 16px as now, and a label never breaks inside a word (it may wrap between words when it passes about 9em). Numbers only: the fold looks as it does now. Tests: the component gallery gains a fold with "1", "2", "Metric" and "WARN log": each label is on one line, every row's text starts at the same x, and a fold of numbers only keeps the 16px column.

2. **tests/looks/ pictures show real ticket keys, a repo's name and a teammate's name in their mockup half.** *(S · bug)* Found by the tools runner, 2026-10-13: side-by-side.py put the accepted mockup into tests/looks/ as drawn, and ~/Workspace/pr-watch-tools/specs/mycard-owners-accepted.png holds real ticket keys, repo names and a teammate's name, so tests/looks/mycard-owners-part1.png to part5.png hold them. The rule: no personal or company strings in tracked files; tests/run.sh's check skips *.png. The tools fix (9ea462f, on tools main) gives side-by-side.py --redraw. Expected, one commit: each such picture (at least mycard-owners-part1 to part5; look at every other picture in tests/looks/ too) drawn again with `~/Workspace/pr-watch-tools/pictures/side-by-side.py tests/looks/<name>.png <its accepted spec> --redraw <N> --out tests/looks/<name>.png`: N is the number in the picture's left name line "Built · built.png · N px wide" (--built-name <file> when that line names another file); --mockup-clip X,Y,W,H when the old mockup half was a crop (CSS px of the accepted picture); --mockup-page ~/Workspace/pr-watch-tools/mockups/<folder>/<folder>.html for a mockup with no page beside it. The built half stays; the mockup half says "names made neutral". Look at each new picture: no ticket key of the team's prefixes, no real repo's or person's name. Git history keeps the old ones.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **My tickets colours each status by its kind and each priority by Jira's arrow, a dot before the status.** *(S · polish)* The maintainer, 2026-10-13: "add some colors here, some ideas: closed - green like in jira, also priority colors maybe, medium blue, low gray … maybe you have better ideas", then "ok" to mockup C (~/Workspace/pr-watch-tools/mockups/ticket-colors/ticket-colors.png). Today bin/tickets/view.py drawn() tones a status by its name only (TONES: "to do", "in progress", "in review"; every other name muted, Closed too) and a priority amber for High and Highest, every other muted (dashboard/ui/mytickets/mytickets.css .tst.prog blue, .tst.rev green, .tm.high amber). Expected, in the row's status cell a small ● then the status, both in its colour, by Jira's own status category (search.category(): new, indeterminate, done), so any team's names work: new grey (muted); indeterminate blue, but a name with "review" purple (var(--merged)) and one with "block" red (var(--red)); done green, and the row's title muted (500). Priority as Jira shows it: "⇈ Highest" red, "↑ High" amber, "= Medium" in the text colour, "↓ Low" and "⇊ Lowest" muted; another name as it is, muted. Only the theme's tokens (--muted, --blue, --merged, --red, --green, --amber, --text), so every theme stays readable; a ticket of someone else's (.theirs) keeps its muted look. The phone keeps what it shows now. Tests (bin/tickets tests and tests/test_pages.py): a done-category status with any name ("Closed", "Verified") is green with its title muted; "In Review" purple, "Blocked" red, "In Progress" blue, "To Do" grey; each priority's arrow and colour; contrast ≥ 4.5 in every theme for each colour on the band.
   Confirmed: the maintainer, 2026-10-13: "ok" to mockup C (status by its kind with a dot, priority by its arrow, colour only for the urgent).
2. **A PR's one-line row starts with its number, "#97 ↗", in a column of its own; the repo's name follows the title, whole.** *(S · polish)* The maintainer, 2026-10-13: "would be nice PR links to be in a column" (a screenshot of the Author's turn band: "auth #225 ↗", "settlem… #99 ↗", "wager… #122 ↗" in one 96 px cell, so the numbers do not line up and the repo names are cut), then "I like C, easy to scan fast PR numbers, especially if you already know them" (~/Workspace/pr-watch-tools/mockups/pr-number-column/pr-number-column.png, panel C). Today dashboard/ui/prrow/prrow.css .onerow is `18px minmax(0, 1fr) 96px 200px 44px` (caret, title, .onum: the repo in bold then the link, the state, the time). Expected: `18px 62px minmax(0, 1fr) 84px 200px 44px`: the caret; the link "#97 ↗" (tabular figures, left-aligned, the same 62 px in every band so the numbers line up down the page); the title; the repo's name in its own column, whole for the watched repos' names (cut with … only past 84 px); the state; the time. The row stays its own button: a click anywhere on it opens or folds its card, except the link, which opens the PR on GitHub (as since "One caret for every fold, and a click anywhere on a PR's row opens or folds its card"). A narrow band (ui/bandfold/ NARROW: a phone, a two-column window) keeps the number before the title and leaves the repo out, as it does now. Every band that draws .onerow (PR reviews' and My PRs' long bands) the same. Tests (tests/test_pages.py): in a band of PRs from repos of different name lengths, every row's link starts at one x and the title after it; the repo's name is whole for "…" and "…"; a click on the title or the repo opens the card, a click on the link does not; at 390 px the number is first and no repo shows.
   Confirmed: the maintainer, 2026-10-13: "I like C" (the number first in its own column, the title, then the repo).
3. **Settings has a GitHub tab with the host, your login and Check GitHub access; Save and Undo last save keep Settings open.** *(M · behaviour)* The maintainer, 2026-10-13, on Settings' bottom bar ("Check GitHub access", "Undo last save", Save): "these should be on the left or on top … when I save, I don't want to close the settings window", "not sure what check github access has to do with the saving UX-wise", then "github settings should have a separate tab in settings". Today (dashboard/index.html) GitHub host (github_host) and Your login (me) sit in General ("… and your GitHub account"), Check GitHub access (#cfgCheck: sendConfig(true), reads each repo of the form and the login, saves nothing) sits in the bar beside Undo and Save, and Save and Undo last save both end with closeSettings(). Expected: SECTIONS gains "GitHub" after General ("Your GitHub host and login, and whether PR Watch can read each repo."): GitHub host and Your login move there, and Check GitHub access is a button at its end with its answer beside it ("8 repos and your login read: all good", or the repo or login that failed, as the bar's note says it now), the form's unsaved values checked as now; General's line drops "and your GitHub account". The bar keeps only what saves: Undo last save on the left, then "N changes", Discard and Save on the right; on a phone one row, the same order. Save keeps Settings open: the form shows what was saved (it becomes the loaded config, no changes counted), Save and Discard go away, the bar's note says "Saved at HH:MM" with what applied (the toast's words) and stays till the next change; a save that reloads the watcher says so the same way. Undo last save keeps it open too, the form redrawn with what it put back. Closing stays the sheet's ✕ and Esc. The tour's Settings stop, a search for "login", "host" or "access", and an at= link to github_host or me land on the GitHub tab. Docs: docs/configuration (the GitHub tab, the bar). Tests (tests/test_pages.py): the GitHub tab holds the host, the login and the button, and General none of them; Check GitHub access on the tab reads the form's repos and says so beside it, saving nothing; the bar's order on desktop and at 390 px; after Save the sheet is open with no changes counted and "Saved at"; after Undo last save it is open with the form put back.
   Confirmed: the maintainer, 2026-10-13: "github settings should have a separate tab in settings", after the bar's sketch (Undo on the left; changes, Discard, Save on the right; Save never closes Settings).
4. **Move-outs, wave 2: My PRs (parts 2 to 4) and cards, built in parallel.** *(L · feature)* Replaces "Move-out: my PRs into a plugin." (part 1 built 2026-10-09) and "Move-out: cards into a plugin." (their texts: `git show 16641e97:WORK.md`, Queue items 7 and 9; spec ~/Workspace/pr-watch-tools/specs/plugin-architecture.md). How, as wave 1: from origin/main in ../pr-watch-dev, three agents in one message, in the foreground (run_in_background false), each with isolation "worktree": My PRs part 2 (the private review's record), My PRs part 3 (its passes), and cards (the host's card point among it). When all three are back, merge them one by one, each its own commit, resolving what they share (the host's hook points, callers' imports, ARCHITECTURE.md, the README and docs lists, the architecture test's counts). Then one agent builds My PRs part 4 (the My PRs card) on the card point cards gave. Then one reviewer per move-out, in the foreground, all in one message; fix; READY with the last commit. One that fails or conflicts past repair is left out, said in your note, and goes back in the queue as its own item.
   Confirmed: the maintainer, 2026-10-10: "can't move outs be one queue item with agents working in parallel? within a main runner that resolves conflicts? those are different files", then "yes" to turning the remaining move-outs into wave items.

5. **Move-outs, wave 3: the watcher, then the server's routes, then the pages.** *(L · feature)* Replaces "Move-out: the watcher into a plugin.", "Move-out: the server's routes into a plugin." and "Move-out: the dashboard's pages into a plugin." (their texts: `git show 16641e97:WORK.md`, Queue items 13, 14 and 15; spec ~/Workspace/pr-watch-tools/specs/plugin-architecture.md). These are the host itself, so not in parallel: built in 3 parts, one per build, in this order, each part its own READY; the item keeps its title and says under it which parts are built. A part's reviewer runs in the foreground (run_in_background false).
   Confirmed: the maintainer, 2026-10-10: "can't move outs be one queue item with agents working in parallel? ...", then "yes" to turning the remaining move-outs into wave items (wave 3: one after another, they are the host).
   Pinned: right after "Move-outs, wave 2: My PRs (parts 2 to 4) and cards, built in parallel."
6. **The review's lock shows its questions, its broad search and its limits, all in one fold under the heading.** *(L · feature)* On 2026-10-09 the lock's action log was "not neat, not slick, not modern", grew with every review, and showed keystrokes, not thinking. The maintainer: "I want to be able to communicate the AI algorithm and thinking for the author, for transparency, so that they would understand what is happening and why", then on … #92's hand-made version: "something like that". Expected: the line of words and the stepper that "The lock on GitHub opens with one line of words and a stepper of the six steps" makes (built before this; where specs/lockqa.md says the heading, the emoji bar and the italic time, those stand), then one closed fold "What the review checked · 8 questions, 18 files, its limits": Checked on purpose (the review's own questions, each with its source and a one-line answer), Searched broadly (every changed file and line, what it found), Not checked (its limits), and a "How this review works" fold. The pr-review skill writes the questions after the ticket and the diff, answers them as it goes, through a small helper the lock reads. No action log on GitHub: the "What the review did" fold and its per-step tables go. The whole lock as it should look: … #97, review 48146 (hand-written from that review's record; mockups/lockstepper/review-48146-new.md).
   Confirmed: the maintainer, 2026-10-09: "something like that" (specs/lockqa-accepted.png, specs/lockqa-accepted.md).
   Then, 2026-10-12, on that lock on #97: "leave the mockup there".
   Spec: specs/lockqa.md
7. **Move-out: reviews into a plugin, part 2: the sessions.** *(L · feature)* What wave 1 left at the top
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
