# Work tracking

The one place to pick up pr-watch development in a new session. It holds only the work in progress and the queue.
Why things are the way they are: `DECISIONS.md`. What shipped: `CHANGELOG.md` and `git log`.

## Resume here

1. Work from a Claude session opened in this folder (`claude` in the clone), never from a session in a
   service repo.
2. `git fetch && git log --oneline -5 origin/main` and `git worktree list`: a build in progress lives in the worktree
   `../pr-watch-work/dev` on a branch named after the item; `../pr-watch-work/test` is only for test runs.
3. Read `DECISIONS.md`, then **In progress** below, then take the first item of **Queue**.
4. The running app is `/Applications/PR Watch.app`, installed from the DMG and updated by its **Update** from
   releases. This checkout is for development only: never run `install.sh` here and never start its dashboard (its
   `config.json` is unused); the tests run in sandboxes. To deliver: push to `main`, cut a release
   (`bin/release.sh vX.Y.Z`), and the app offers it.
5. **Tools**, in `dev/` (the maintainer, 2026-10-13: "I want to be able to continue development from any github host
   or machine, so pr-watch-tools has to become part of the repo"), each one in `dev/README.md`: the queue runner
   (`dev/run-queue.sh`), the dev board, the build workflow for one queue item (build, one reviewer (Opus), fix),
   `ship.py` (an item's docs at push time), `shoot.py` (screenshots), `usage.py` (Claude usage in % of the 5-hour
   window and of the week), `specs/` (the written-up specs of queued items) and Claude's memory notes (`dev/memory/`).
   On another Mac: clone, `./install.sh`, `dev/setup.sh`. The app never ships `dev/`.
6. **Usage:** a hook runs `usage.py --gate 15` before every build here: a build waits while the week's use is more
   than 15 % ahead of the calendar. Each shipped build says what it cost. Start a new session every 2 or 3 queue
   items (a long session rereads a big context at every reply); before ending one, **In progress** says exactly
   where things are.

## In progress

Next: next item of the queue
Next bug: none

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

- **test_implementready.OpensReady.test_the_skill_creates_its_pr_without_draft_and_never_marks_one_ready fails on v1.236.1.** Parked by the queue runner on 2026-10-24 23:37: test_implementready.OpensReady.test_the_skill_creates_its_pr_without_draft_and_never_marks_one_ready fails on v1.236.1.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/test-implementready-opensready-test-the-skill-cr` (fd6af22). Its text: `dev/parked/test-implementready-opensready-test-the-skill-cr.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_mytickets fails on v1.244.0: 4 tests.** Parked by the queue runner on 2026-10-25 01:44: a page test: page tests are parked as a whole until the app is in maintenance (DECISIONS, 2026-10-23); nothing was built. Its text: `dev/parked/test-mytickets-fails-on-v1-244-0-4-tests.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_searchrules.EverySession.test_a_full_review_has_its_record_folder_as_one_of_its_folders fails on v1.236.4.** Parked by the queue runner on 2026-10-25 03:40: check.temp-folders fails on v1.236.4.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/test-searchrules-everysession-test-a-full-review` (973e910). Its text: `dev/parked/test-searchrules-everysession-test-a-full-review.item` (into `dev/inbox/tests/` with a position puts it back).
- **tickets.test_api.Contract.test_pyright_finds_no_fault_in_its_modules fails on v1.236.4.** Parked by the queue runner on 2026-10-25 03:41: check.temp-folders fails on v1.236.4.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/tickets-test-api-contract-test-pyright-finds-no` (6ec9618). Its text: `dev/parked/tickets-test-api-contract-test-pyright-finds-no.item` (into `dev/inbox/tests/` with a position puts it back).
- **check.temp-folders fails on v1.236.4.** Parked by the queue runner on 2026-10-25 03:41: check.temp-folders fails on v1.236.4.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/check-temp-folders-fails-on-v1-236-4` (4eeb351). Its text: `dev/parked/check-temp-folders-fails-on-v1-236-4.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_architecture fails on v1.237.2: 2 tests.** Parked by the queue runner on 2026-10-25 03:42: check.temp-folders fails on v1.236.4.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/test-architecture-fails-on-v1-237-2-2-tests` (73d9158). Its text: `dev/parked/test-architecture-fails-on-v1-237-2-2-tests.item` (into `dev/inbox/tests/` with a position puts it back).
- **updates.test_releasefiles.Groups.test_every_tracked_file_is_in_exactly_one_group fails on v1.237.2.** Parked by the queue runner on 2026-10-25 04:59: updates.test_releasefiles.Groups.test_every_tracked_file_is_in_exactly_one_group fails on v1.237.2.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/updates-test-releasefiles-groups-test-every-trac` (9a2b29b). Its text: `dev/parked/updates-test-releasefiles-groups-test-every-trac.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_devtree.DevTree.test_install_the_release_and_the_update_name_neither_folder fails on v1.239.6.** Parked by the queue runner on 2026-10-25 04:59: updates.test_releasefiles.Groups.test_every_tracked_file_is_in_exactly_one_group fails on v1.237.2.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/test-devtree-devtree-test-install-the-release-an` (c9754f5). Its text: `dev/parked/test-devtree-devtree-test-install-the-release-an.item` (into `dev/inbox/tests/` with a position puts it back).
- **rebase.test_api.Contract.test_it_gives_these_functions_each_typed fails on v1.240.1.** Parked by the queue runner on 2026-10-25 07:23: tickets.test_states.Page.test_the_committed_page_and_picture_are_the_ones_the_tables_draw fails on v1.240.1.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/rebase-test-api-contract-test-it-gives-these-fun` (ce818b8). Its text: `dev/parked/rebase-test-api-contract-test-it-gives-these-fun.item` (into `dev/inbox/tests/` with a position puts it back).
- **tickets.test_states.Page.test_the_committed_page_and_picture_are_the_ones_the_tables_draw fails on v1.240.1.** Parked by the queue runner on 2026-10-25 07:23: tickets.test_states.Page.test_the_committed_page_and_picture_are_the_ones_the_tables_draw fails on v1.240.1.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/tickets-test-states-page-test-the-committed-page` (dbc15d4). Its text: `dev/parked/tickets-test-states-page-test-the-committed-page.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_layers.Layers.test_the_code_keeps_the_layers fails on v1.241.6.** Parked by the queue runner on 2026-10-25 07:23: tickets.test_states.Page.test_the_committed_page_and_picture_are_the_ones_the_tables_draw fails on v1.240.1.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/test-layers-layers-test-the-code-keeps-the-layer` (3ee9e56). Its text: `dev/parked/test-layers-layers-test-the-code-keeps-the-layer.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_update.AutoUpdate.test_any_request_restarts_the_dashboard_on_new_code_once_the_running_update_ends fails on v1.241.6.** Parked by the queue runner on 2026-10-25 07:24: tickets.test_states.Page.test_the_committed_page_and_picture_are_the_ones_the_tables_draw fails on v1.240.1.: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/test-update-autoupdate-test-any-request-restarts` (ead8797). Its text: `dev/parked/test-update-autoupdate-test-any-request-restarts.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_pages fails on v1.243.1: 3 tests.** Parked by the queue runner on 2026-10-25 08:31: its batch build made no commit for it; nothing was built. Its text: `dev/parked/test-pages-fails-on-v1-243-1-3-tests.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_ticketrows fails on v1.246.0: 9 tests.** Parked by the queue runner on 2026-10-25 08:55: a page test: page tests are parked as a whole until the app is in maintenance (DECISIONS, 2026-10-23); nothing was built. Its text: `dev/parked/test-ticketrows-fails-on-v1-246-0-9-tests.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_pages fails on v1.244.0: 3 tests.** Parked by the queue runner on 2026-10-25 09:40: its batch build made no commit for it; nothing was built. Its text: `dev/parked/test-pages-fails-on-v1-244-0-3-tests.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_chatpart.ChatPart.test_each_state_draws_what_its_kind_says fails on v1.246.0.** Parked by the queue runner on 2026-10-25 09:41: its batch build made no commit for it; nothing was built. Its text: `dev/parked/test-chatpart-chatpart-test-each-state-draws-wha.item` (into `dev/inbox/tests/` with a position puts it back).
- **tickets.test_flow.Follow.test_an_old_config_with_ready_on_marks_no_draft_ready_at_the_pr_step fails on v1.248.2.** Parked by the queue runner on 2026-10-25 11:23: its batch build made no commit for it; nothing was built. Its text: `dev/parked/tickets-test-flow-follow-test-an-old-config-with.item` (into `dev/inbox/tests/` with a position puts it back).
- **tickets.test_states.Page.test_every_state_has_its_place_and_nothing_crosses_a_box fails on v1.248.2.** Parked by the queue runner on 2026-10-25 11:23: its batch build made no commit for it; nothing was built. Its text: `dev/parked/tickets-test-states-page-test-every-state-has-it.item` (into `dev/inbox/tests/` with a position puts it back).
- **settings.test_switchhelp fails on v1.248.5: 2 tests.** Parked by the queue runner on 2026-10-25 11:23: its batch build made no commit for it; nothing was built. Its text: `dev/parked/settings-test-switchhelp-fails-on-v1-248-5-2-tes.item` (into `dev/inbox/tests/` with a position puts it back).
- **tickets.test_statemap.Map.test_a_running_state_is_running_and_the_pushing_switch_names_auto_push fails on v1.251.4.** Parked by the queue runner on 2026-10-25 11:24: its batch build made no commit for it; nothing was built. Its text: `dev/parked/tickets-test-statemap-map-test-a-running-state-i.item` (into `dev/inbox/tests/` with a position puts it back).
- **reviews.test_api.Contract.test_it_gives_these_names_each_function_typed fails on v1.252.0.** Parked by the queue runner on 2026-10-25 11:24: its batch build made no commit for it; nothing was built. Its text: `dev/parked/reviews-test-api-contract-test-it-gives-these-na.item` (into `dev/inbox/tests/` with a position puts it back).
- **shortpasses.test_api.Contract.test_it_gives_these_functions_each_typed fails on v1.255.3.** Parked by the queue runner on 2026-10-25 11:54: its batch build made no commit for it; nothing was built. Its text: `dev/parked/shortpasses-test-api-contract-test-it-gives-thes.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_chatpart.ChatPart.test_attach_text_names_it_and_sends_it_apart_from_the_message fails on v1.255.11.** Parked by the queue runner on 2026-10-25 12:54: its batch build made no commit for it; nothing was built. Its text: `dev/parked/test-chatpart-chatpart-test-attach-text-names-it.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_chatpart.ChatPart.test_an_answer_past_twelve_lines_folds fails on v1.259.0.** Parked by the queue runner on 2026-10-25 15:45: its batch build made no commit for it; nothing was built. Its text: `dev/parked/test-chatpart-chatpart-test-an-answer-past-twelv.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_ticketrows.TicketRows.test_a_subtask_with_a_jira_move_asked_shows_it_open_with_move_and_not_now fails on v1.259.0.** Parked by the queue runner on 2026-10-25 16:31: its batch build made no commit for it; nothing was built. Its text: `dev/parked/test-ticketrows-ticketrows-test-a-subtask-with-a.item` (into `dev/inbox/tests/` with a position puts it back).
- **tickets.tests.test_flow.Follow.test_an_old_config_with_ready_on_marks_no_draft_ready_at_the_pr_step fails on v1.259.4.** Parked by the queue runner on 2026-10-25 17:14: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/tickets-tests-test-flow-follow-test-an-old-confi` (fdd2735). Its text: `dev/parked/tickets-tests-test-flow-follow-test-an-old-confi.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_ticketrows.TicketRows.test_a_subtask_with_a_jira_move_asked_shows_it_open_with_move_and_not_now fails on v1.259.0.** Parked by the queue runner on 2026-10-25 17:45: its tests still fail and the commit could not be dropped from the batch; its build is `refs/parked/test-ticketrows-ticketrows-test-a-subtask-with-a` (c900c81). Its text: `dev/parked/test-ticketrows-ticketrows-test-a-subtask-with-a.item` (into `dev/inbox/tests/` with a position puts it back).
- **test_ticketrows.TicketRows.test_the_row_and_card_share_one_surface fails on v1.259.5.** Parked by the queue runner on 2026-10-25 18:13: its batch build made no commit for it; nothing was built. Its text: `dev/parked/test-ticketrows-ticketrows-test-the-row-and-card.item` (into `dev/inbox/tests/` with a position puts it back).

## Bugs (in order)

Worked by the bug runner (tmux pr-watch-bugs) beside the Queue's runner: the tests job's failures and the maintainer's bug
reports. Order: size ascending; a new item goes after the ones of its size.

1. **Stages lines up at one right edge in a band, also on rows with a "…" menu.** *(S · bug)*
   The maintainer, 2026-10-25, a screenshot of All › Author's turn: "there's something wrong with the alignment of the stages when ... is present". Rows with the "…" menu (api-4864 auth #268, API-4100 team-repo #134, "your comment is open") draw Stages mid-row, at a different x on each (about 1090 and 1080 px of 1500), with "…" far at the right; rows without "…" have Stages at the right edge. DECISIONS and the shipped item (363cae195, "A teammate's PR row has Stages on its title line…") say one right edge for every row in the band.
   Where: dashboard/ui/prrow/prrow.css (`.gl1 .stages { margin-left: auto; … }`), prrow.js (where the "…" menu sits beside the title line), dashboard/index.html's row markup.
   Fix:
   1. Stages' right edge is the same on every row of a band. A row with "…" puts "…" right after Stages, at the row's right end; Stages ends one gap before it.
   2. In a band where any row has "…", every row keeps that "…" slot (empty where it has none), so all Stages line up; a band with no "…" has none and Stages ends at the right edge as now.
   3. A long title is cut with … before Stages, as today.
   Tests first, seen failing: in the component tests' way, a band with a row that has "…" and one that has not: both Stages buttons have the same right x.
   Docs: none (docs/using/cards/README.md says Stages is at the right end: still true).
   Confirmed: the maintainer, 2026-10-25.
   Queued: 2026-10-25 20:40

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order (the maintainer, 2026-10-15: "behavior feature and polish first, ordered by size S first, then everything
else"): behaviour, feature and polish first, then every other kind (bug, docs), then the move-outs; in each, size
ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) > behaviour (what
runs by itself) > feature > docs > polish. Each item says its size and kind after its title; a new item goes in by
the same rule (runner/groom.py).



## Later (parked, not in the queue)

- **The move-outs (26 items, no visible change).** Parked 2026-10-06 until builders run tests again: restructuring
  code with no test run is the likeliest way to break things silently (the maintainer: "yes"). Their texts:
  `dev/parked/move-outs/`; moving them into `inbox/` with their numbers puts them back, in their
  order (parents first). The map (ARCHITECTURE.md, "The parked move-outs", 2026-10-13) found each one built or
  covered by a queued item: none went back, all stay here.

- **Public copy on the maintainer's public GitHub.** A separate public repository with no mention of internal
  projects, hosts, orgs or teams. Not now. When done: publish from a filtered export (never this repo's history),
  check it with the company-string check, and ask the maintainer what the public copy ships in place of
  `presets/default-presets.json`. The presets in this repo stay exactly as they are.
  Donations (the maintainer, 2026-10-15: "make buy me a coffee a commonly used way to donate, instead of writing my
  personal phone number"): the public copy asks for support through a Buy Me a Coffee link, never a phone number.
  A private copy with the full history is on github.com/st4s1k/pr-watch since 2026-10-15, kept in step by a second
  push address on origin; the public one is still made from a filtered export.
  Then also: the tests job runs there on GitHub (free for a public repo, Mac machines too), and this Mac only reads
  each run's failures and queues them as bugs (the maintainer, 2026-10-13: not possible on the company GitHub, where
  Actions is off and no machine is free).
  Pictures (the maintainer, 2026-10-13: "yes"): the export drops every picture from the history and adds today's in
  its last commit; old commits show none. Old versions do show real names (ticket keys, a service name, a ticket
  session's name, found in 5 files by a scan of 1,517 of 4,534 versions, stopped there), so neither scanning them
  all nor drawing them again. Today's 90 app pictures read clean (mock repos "web" and "api"); the tools' spec
  pictures show real names and stay out, or are drawn again with mock data.
  And Windows (the maintainer's own machine, 2026-10-13: "a compatibility patch ... a release workflow for windows
  as well"): PR Watch runs there and each release has a Windows build from its own GitHub job. To settle at unpark:
  inside WSL (Linux, tmux and Claude Code as on the Mac; the page in the Windows browser; smaller) or native (a tray
  app, Task Scheduler for launchd, no tmux, the bash scripts rewritten; much bigger). About 26 files use Mac-only parts
  (launchctl, osascript, the Swift app).

- **PR Watch in Rust, someday.** The maintainer, 2026-10-13: "how about migrating the app to rust someday?", then
  WASM. Not for speed: the slow parts are GitHub, Claude sessions and the test suite, and the page does little work.
  The gain would be one program for the Mac and Windows (the item above). Once the plugins exist, one plugin at a
  time. It reopens "PR Watch stays Python" (DECISIONS, the plugin architecture): only on the maintainer's word.
  The stack (the maintainer, 2026-10-13: "y"): the core in Rust; Tauri for the app (the system's own web view, the
  menu bar on the Mac and the tray on Windows); the page stays Preact, its components in TypeScript (.tsx), built by
  Vite and type-checked by tsgo (TypeScript 7). That ends "no build step ships" for the page. Not WASM: it draws
  nothing and the page does little computing. Not Blitz or Sciter: each covers only part of the page's HTML and CSS.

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
  on each release tag in `../pr-watch-work/test` by the runner's tests job, beside the builds, never in the build folder;
  what fails comes back as an S · bug item. Builders write each test first, run only it, see it fail, then pass (2026-10-13, "TDD"); never a full suite or a
  whole module, except a move-out, which runs the test modules of the code it moves.
  Two runs at once slow each other down: a server test can drop a connection under load; rerun that module before
  calling it a failure.
- Do not push this file while a build is running in `../pr-watch-work/dev`: it forces the build to rebase.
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
