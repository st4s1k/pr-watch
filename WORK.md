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

Next: A PR's one-line row starts with its number, "#97 ↗", in a column of its own; the repo's name follows the title, whole.
Next bug: After the app restarts (an update, for one) a switch's "?" help shows by itself.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **After the app restarts (an update, for one) a switch's "?" help shows by itself.** *(S · bug)* The maintainer, 2026-10-13: "when app restarts (from an update for example) it always shows a tooltip", a screenshot: Automatic review's help ("On: Claude reviews new PRs and new pushes by itself … On by default.") open over the page right after the relaunch, nobody having pointed at it. dashboard/ui/switchhelp/switchhelp.js opens its one tooltip on a document mouseover and on focusin of a circle: a page loaded under a pointer that does not move gets a mouseover for whatever is under it, and a focus put back by the window (WebKit's, the app's relaunch "shown") reaches the circle without a key. Find which one it is on a relaunch, then: a mouseover opens it only after the pointer has really moved on the page (a pointermove since the page loaded or became visible), and a focusin only when the focus came from the keyboard (:focus-visible); hover, Tab and a tap work as now. Tests (tests/test_pages.py or the component's): a page loaded with the pointer resting on a "?" shows no tooltip until the pointer moves; focus put on a circle by script shows none, Tab onto it shows it; a move onto it after load shows it.

2. **PR Watch's own fixer may run only the pr-watch-ctl.sh words pr-fix answers with.** *(S · bug)* WORK.md "Waiting for the maintainer", 2026-10-12: the rule "PR Watch's own sessions may always run its own command" lets its fixer run any pr-watch-ctl.sh command, so a teammate's comment could talk it into `auto-merge-on`. The maintainer, 2026-10-13: limit it. Expected: the fixer's allowed list names pr-watch-ctl.sh with ack, not-mine, reply, comment, claim, unclaim, post-replies and report only (each as its own rule, the session's don't-ask mode refusing the rest); a refused command is one Errors line as today. Tests: the fixer's list holds exactly those words; `pr-watch-ctl.sh auto-merge-on` and `shutdown` are refused for it; the review sessions' lists are unchanged.
   Confirmed: the maintainer, 2026-10-13: "I think your picks are reasonable" (limit it to pr-fix's words).

3. **Your reply in a PR's conversation answers only the teammate's comment it names, not every comment before it.** *(S · bug)* WORK.md "Waiting for the maintainer", 2026-10-12: a reply in the conversation marks each earlier teammate's comment there answered, so a second drafted reply is never posted. The maintainer, 2026-10-13: a reply answers only the comment it names. Expected: your conversation comment answers the comment it names: its quote (GitHub's "> " of that comment), its link, or an @login of its author (then their latest comment before yours); one that names none answers only the latest teammate's comment before it. The others stay open. Tests: a reply quoting the first of two comments answers that one, the second stays open; an @login reply answers that author's latest; a plain reply answers only the comment just before it.
   Confirmed: the maintainer, 2026-10-13: "I think your picks are reasonable" (only the comment it names).

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **When a review's findings stand and your approval at that commit is gone, the card says so and offers Approve again.** *(S · behaviour)* WORK.md "Waiting for the maintainer", 2026-10-12: a pass that ends with findings that stand puts back no approval you gave at the same commit before it; the maintainer's answer, 2026-10-13: it stays gone (putting an approval back over standing findings would be a false "approved"). Expected: the card's review line says "Your approval of <commit> was dropped by this review: its findings stand" and has Approve again (the same approve the card has today, at that head), which approves only on your press; nothing is approved by itself. Tests: a pass with standing findings at the approved head shows the line and the button; Approve again approves at that head; a pass with nothing outstanding shows neither (its approval is put back as now).
   Confirmed: the maintainer, 2026-10-13: "I think your picks are reasonable" (no approval put back; Approve again on the card).
2. **A claim takes the story's PRs in its own repo only: a story with PRs in several repos has one session per repo.** *(S · behaviour)* The maintainer, 2026-10-13, "I think your picks are reasonable" to one session per repo. Reported by API-4766-trading (Errors 5b079622fc3a, 2026-10-12): API-4766-platform ran `claim platform 362` and PR Watch moved trading #198 and architecture #8 to it too, so the two sessions passed each other's messages back and forth. DECISIONS "One dev session per ticket, the one that claims it" ties the ticket to the session for all its PRs (bin/ticketsession.py). Expected: the tie is per ticket and repo: a claim, a card's Give #N to it, and PR Watch's pick take the story's PRs in that repo only; a PR of the story in another repo keeps its own session (or is picked for one named for it there); the first message's "why it is yours" names the repo ("#198 is API-4672, part of API-4766, the story you are on in trading"). DECISIONS: that entry says per ticket and repo, with this Why. Tests: a claim of platform #362 leaves trading #198 with its trading session; a story's two PRs in one repo still go to one session; a PR in a repo with no session is picked by the repo's rule.
   Confirmed: the maintainer, 2026-10-13: "I think your picks are reasonable" (one session per repo).
3. **A failing check's row on a My PRs card has Re-run: it runs the check's failed jobs again on GitHub.** *(S · feature)* The accepted card picture shows Re-run on a failing check and Solve on a conflict; neither existed (WORK.md "Waiting for the maintainer", 2026-10-12). Expected: on a failing check's row, Re-run runs that run's failed jobs again (`gh run rerun <run> --failed`, on the PR's own head only), the row says "re-running · started 01:20" until the check reports, a second press while it runs does nothing; a check that is not a GitHub Actions run (no run id) has no Re-run. Tests: the press calls the fake gh's rerun with --failed for that run; the row's words; no button without a run id.
   Confirmed: the maintainer, 2026-10-13: "I think your picks are reasonable" (the pick: queue Re-run).
4. **A conflict's row on a My PRs card has Solve: it sends the conflict to your session on the PR's ticket, or to PR Watch's own, to rebase and fix.** *(S · feature)* The accepted card picture shows Solve on a conflict with no set meaning (WORK.md "Waiting for the maintainer", 2026-10-12). Expected: Solve tells the PR's ticket's session (as Send to my session does: bin/devtell.py) "PR <n> conflicts with main after <what merged>: rebase on main, fix the conflicts, run the tests, push with a lease", with the conflict pass's per-file notes when there are; with no session of yours on it, PR Watch's own session does it (as Auto-fix starts it), its push following the PR's Auto-push switch; the row says who has it ("<session> is on it"). Tests: Solve tells the ticket's session once with the files; with none, PR Watch's own session starts; a second press while it is on it does nothing.
   Confirmed: the maintainer, 2026-10-13: "I think your picks are reasonable" (the pick: Solve sends it to your session to rebase and fix).
5. **A PR's one-line row starts with its number, "#97 ↗", in a column of its own; the repo's name follows the title, whole.** *(S · polish)* The maintainer, 2026-10-13: "would be nice PR links to be in a column" (a screenshot of the Author's turn band: "auth #225 ↗", "settlem… #99 ↗", "wager… #122 ↗" in one 96 px cell, so the numbers do not line up and the repo names are cut), then "I like C, easy to scan fast PR numbers, especially if you already know them" (~/Workspace/pr-watch-tools/mockups/pr-number-column/pr-number-column.png, panel C). Today dashboard/ui/prrow/prrow.css .onerow is `18px minmax(0, 1fr) 96px 200px 44px` (caret, title, .onum: the repo in bold then the link, the state, the time). Expected: `18px 62px minmax(0, 1fr) 84px 200px 44px`: the caret; the link "#97 ↗" (tabular figures, left-aligned, the same 62 px in every band so the numbers line up down the page); the title; the repo's name in its own column, whole for the watched repos' names (cut with … only past 84 px); the state; the time. The row stays its own button: a click anywhere on it opens or folds its card, except the link, which opens the PR on GitHub (as since "One caret for every fold, and a click anywhere on a PR's row opens or folds its card"). A narrow band (ui/bandfold/ NARROW: a phone, a two-column window) keeps the number before the title and leaves the repo out, as it does now. Every band that draws .onerow (PR reviews' and My PRs' long bands) the same. Tests (tests/test_pages.py): in a band of PRs from repos of different name lengths, every row's link starts at one x and the title after it; the repo's name is whole for "…" and "…"; a click on the title or the repo opens the card, a click on the link does not; at 390 px the number is first and no repo shows.
   Confirmed: the maintainer, 2026-10-13: "I like C" (the number first in its own column, the title, then the repo).
6. **Settings has a GitHub tab with the host, your login and Check GitHub access; Save and Undo last save keep Settings open.** *(M · behaviour)* The maintainer, 2026-10-13, on Settings' bottom bar ("Check GitHub access", "Undo last save", Save): "these should be on the left or on top … when I save, I don't want to close the settings window", "not sure what check github access has to do with the saving UX-wise", then "github settings should have a separate tab in settings". Today (dashboard/index.html) GitHub host (github_host) and Your login (me) sit in General ("… and your GitHub account"), Check GitHub access (#cfgCheck: sendConfig(true), reads each repo of the form and the login, saves nothing) sits in the bar beside Undo and Save, and Save and Undo last save both end with closeSettings(). Expected: SECTIONS gains "GitHub" after General ("Your GitHub host and login, and whether PR Watch can read each repo."): GitHub host and Your login move there, and Check GitHub access is a button at its end with its answer beside it ("8 repos and your login read: all good", or the repo or login that failed, as the bar's note says it now), the form's unsaved values checked as now; General's line drops "and your GitHub account". The bar keeps only what saves: Undo last save on the left, then "N changes", Discard and Save on the right; on a phone one row, the same order. Save keeps Settings open: the form shows what was saved (it becomes the loaded config, no changes counted), Save and Discard go away, the bar's note says "Saved at HH:MM" with what applied (the toast's words) and stays till the next change; a save that reloads the watcher says so the same way. Undo last save keeps it open too, the form redrawn with what it put back. Closing stays the sheet's ✕ and Esc. The tour's Settings stop, a search for "login", "host" or "access", and an at= link to github_host or me land on the GitHub tab. Docs: docs/configuration (the GitHub tab, the bar). Tests (tests/test_pages.py): the GitHub tab holds the host, the login and the button, and General none of them; Check GitHub access on the tab reads the form's repos and says so beside it, saving nothing; the bar's order on desktop and at 390 px; after Save the sheet is open with no changes counted and "Saved at"; after Undo last save it is open with the form put back.
   Confirmed: the maintainer, 2026-10-13: "github settings should have a separate tab in settings", after the bar's sketch (Undo on the left; changes, Discard, Save on the right; Save never closes Settings).
7. **Move-outs, wave 2: My PRs (parts 2 to 4) and cards, built in parallel.** *(L · feature)* Replaces "Move-out: my PRs into a plugin." (part 1 built 2026-10-09) and "Move-out: cards into a plugin." (their texts: `git show 16641e97:WORK.md`, Queue items 7 and 9; spec ~/Workspace/pr-watch-tools/specs/plugin-architecture.md). How, as wave 1: from origin/main in ../pr-watch-dev, three agents in one message, in the foreground (run_in_background false), each with isolation "worktree": My PRs part 2 (the private review's record), My PRs part 3 (its passes), and cards (the host's card point among it). When all three are back, merge them one by one, each its own commit, resolving what they share (the host's hook points, callers' imports, ARCHITECTURE.md, the README and docs lists, the architecture test's counts). Then one agent builds My PRs part 4 (the My PRs card) on the card point cards gave. Then one reviewer per move-out, in the foreground, all in one message; fix; READY with the last commit. One that fails or conflicts past repair is left out, said in your note, and goes back in the queue as its own item.
   Confirmed: the maintainer, 2026-10-10: "can't move outs be one queue item with agents working in parallel? within a main runner that resolves conflicts? those are different files", then "yes" to turning the remaining move-outs into wave items.

8. **Move-outs, wave 3: the watcher, then the server's routes, then the pages.** *(L · feature)* Replaces "Move-out: the watcher into a plugin.", "Move-out: the server's routes into a plugin." and "Move-out: the dashboard's pages into a plugin." (their texts: `git show 16641e97:WORK.md`, Queue items 13, 14 and 15; spec ~/Workspace/pr-watch-tools/specs/plugin-architecture.md). These are the host itself, so not in parallel: built in 3 parts, one per build, in this order, each part its own READY; the item keeps its title and says under it which parts are built. A part's reviewer runs in the foreground (run_in_background false).
   Confirmed: the maintainer, 2026-10-10: "can't move outs be one queue item with agents working in parallel? ...", then "yes" to turning the remaining move-outs into wave items (wave 3: one after another, they are the host).
   Pinned: right after "Move-outs, wave 2: My PRs (parts 2 to 4) and cards, built in parallel."
9. **The review's lock shows its questions, its broad search and its limits, all in one fold under the heading.** *(L · feature)* On 2026-10-09 the lock's action log was "not neat, not slick, not modern", grew with every review, and showed keystrokes, not thinking. The maintainer: "I want to be able to communicate the AI algorithm and thinking for the author, for transparency, so that they would understand what is happening and why", then on … #92's hand-made version: "something like that". Expected: the line of words and the stepper that "The lock on GitHub opens with one line of words and a stepper of the six steps" makes (built before this; where specs/lockqa.md says the heading, the emoji bar and the italic time, those stand), then one closed fold "What the review checked · 8 questions, 18 files, its limits": Checked on purpose (the review's own questions, each with its source and a one-line answer), Searched broadly (every changed file and line, what it found), Not checked (its limits), and a "How this review works" fold. The pr-review skill writes the questions after the ticket and the diff, answers them as it goes, through a small helper the lock reads. No action log on GitHub: the "What the review did" fold and its per-step tables go. The whole lock as it should look: … #97, review 48146 (hand-written from that review's record; mockups/lockstepper/review-48146-new.md).
   Confirmed: the maintainer, 2026-10-09: "something like that" (specs/lockqa-accepted.png, specs/lockqa-accepted.md).
   Then, 2026-10-12, on that lock on #97: "leave the mockup there".
   Spec: specs/lockqa.md
10. **Settings has a Usage tab: your plan's numbers, PR Watch's own share by kind, and how much of each 5-hour window and of the week PR Watch may use.** *(L · feature)* The maintainer, 2026-10-13: "I want a usage tab, with gate and stuff, useful, to control own usage, especially on lower subscriptions … I want my fellow users to be able to control how much they want to spend on PR Watch of their usage". The spec, settled with the maintainer (a critic and a rival designer first): ~/Workspace/pr-watch-tools/specs/usage-tab.md (draft 3 and its last two sections win over the earlier drafts); the mockup: ~/Workspace/pr-watch-tools/mockups/usage-tab/usage-tab.png (A the read on, B a new install, C a held card). Built in two parts.
    Part 1, the read and what it shows: a Usage tab after Reviews. "Read my plan's usage from Anthropic": off on a new install; PR Watch asks you itself (setup's step and the tab: one plain question, what it reads, that it never stores or sends the login) before the first read; then the numbers /usage shows, read with Claude Code's login on this Mac (the keychain entry "Claude Code-credentials", https://api.anthropic.com/api/oauth/usage, the address Claude Code itself calls; not published), kept 5 min, the token never written, never refreshed; a failed read (401, 429, a changed answer) counts the last reading plus PR Watch's units since for up to 1 h, then "Can't read your plan since 14:20: <why>" and one line in Errors. The tab: "Your whole week: 37 % used · resets Mon 07:59 · 5 h window 52 % · read 01:20"; PR Watch's part in % of the week and of the window ("about … on this Mac"), counted per reply since the plan's reset (Auto-fix and ticket sessions included), the units per % learned from readings of 10 % or more; one row per kind (passes, model, share); "Spend less: Sonnet costs about 0.6 of Opus · Model per review ›". With the read off: PR Watch's passes and units only.
    Part 2, the limits: the grid "PR Watch may use" (5-hour window, week: No limit, 5, 10, 20, 30, 50 %) and "Stop PR Watch when I'm at" (5-hour window, week: Off, 70, 80, 90 %), greyed until the read is on; turning the read on picks week 20 %, window No limit, both stops 90 %. The week's share is spread over the week with one day's head start (a line from 1/7 of it at the week's start to all of it at the reset); the window's is a plain cap; the stops count everything (your sessions, the web, the phone) and hold even in the week's last 12 h, the shares do not hold there. A pass of any kind (reviews, private reviews, Auto-fix, ticket sessions, conflict and failing-check passes, answering your session) starts only if it fits under each limit that applies: its use so far plus what the running passes are still expected to cost plus one average pass of its kind (its last week's average) — no fixed band, so passes come out evenly spaced. Review now and Build it wait too; a held card says which limit holds it and when it goes on ("Waits: week budget · Tue 23:30", "Waits: 5 h window · 03:10") and offers Copy as prompt and Open in my session, so you can carry on in your own session, which is never held. A running pass finishes. The head of the tab: "PR Watch: week 6 % of its 20 % · ahead (by now 4 %) · window 8 % of its 30 %", when it goes on, and a chart of PR Watch's week against its line. At most one notification a day. DECISIONS: a new entry (the read asked first, the grid, the room rule, Review now waits, the maintainer's words), and "Automatic review has no default limits" says the limits start only with the read; Activity's "PR Watch cannot read the plan's window" wording goes. Docs: docs/configuration (the Usage tab), the tour's Settings stop. Tests: the read's consent before any keychain call, a failed read's hour and its Errors line; PR Watch's share since the reset; each limit holds the kinds it should, a pass that fits starts, three that do not wait with their times, the stops hold in the last 12 h and the shares do not; Review now waits with Copy as prompt; at 390 px the grid is two rows of two.
    Confirmed: the maintainer, 2026-10-13: "ask the user" (the read), "yes, a user might want to continue the work manually in their own session" (Review now waits), "how about configuring % of the session and % of the week separately?" then "yes" (the grid), "yes" to room for the next pass instead of a fixed band.
11. **Move-out: reviews into a plugin, part 2: the sessions.** *(L · feature)* What wave 1 left at the top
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
