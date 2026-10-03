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
   than 15 points ahead of the calendar. Each shipped build says what it cost. Start a new session every 2 or 3 queue
   items (a long session rereads a big context at every reply); before ending one, **In progress** says exactly
   where things are.

## In progress

The panel's picker menu gets the dashboard's pieces.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

Nothing.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **A dashboard that cannot start says so, and an update never leaves an old one running.** *(S · bug)* The maintainer,
   on a grey dashboard with "…" in the chip and nothing saying why: "wtf is happening", then "there should be something
   informing the user (me) of a problem, cause this is not fine". What happened: a dashboard server started at 04:08
   (v1.57.0) lived through seven updates (phone access kept it from stopping when idle; the app reused it after each
   relaunch; only a page's read makes it restart on new code). v1.62.0's page needs native.js, which only the new server
   puts in, so the page died at its first line ("whileShown is not defined"), never read again, and nothing restarted
   it; the app has no Reload since v1.62.0, so the window stayed grey. Fix, all three: (1) the page says it: an error
   before the page has its first data, or no data 10 s after opening, shows the line over the grey cards ("The page
   could not start: <error>", with Reload) and one record in Errors; (2) the app says it: the page tells the app when
   it has its first data; none in 15 s, the app reloads the window once from the server's current address, and if
   that fails too, shows in the window what is wrong with Reload and Open Errors; (3) the cause: a server whose code
   on disk changed restarts by itself (its own loop, not a page's read; phone access does not stop that), and an app
   start or relaunch never reuses a dashboard on older code. Tests: a page with a script error says so and reports
   it; a server on old code with phone access on restarts within a turn of the code changing, with no page open.
2. **What's new shows every release since you last saw it, and older ones on request.** *(S · bug)* The maintainer,
   after nine releases overnight: "so many updates and the app looks the same, I don't remember what was updated ...
   I can see only the last release changelog". What's new opened with v1.62.1 alone: the version the page last showed
   is kept in the browser's storage, which belongs to the port, and the dashboard came back on another port (as the
   theme did before it moved to ui.json). Keep it in `<state_dir>/ui.json` (`whatsNewSeen`), written by Close, read by
   every page and the panel; a missing value is the version before the running one. What's new lists each release
   since then, newest first, and ends with "Earlier releases" that loads the ones before, a page at a time; the one
   opened by hand (the version button) has Earlier releases too, not the running version alone. The maintainer: "I
   can't even click on recent update and see the changelog": each "auto-updated vX -> vY" row in Recent is clickable
   the way a repo's row there is (no button of its own: "repo items in RECENT are clickable, just make update
   clickable as well, no need for a button") and opens What's new at vY. Tests: a page on a new port opens What's new with
   every release since the one seen; Close writes ui.json; Earlier releases loads older ones; a Recent update row opens
   its release.
3. **The panel's picker menu gets the dashboard's pieces.** *(S · polish)* The maintainer: "seems like the menu panel is
   missing some stuff we added to the picker popup", then picked the second example. Working hours with its switch and
   time fields on one row, "During hours" / "After hours", the choices on one line each with the duration field after
   them. Look: `~/Workspace/pr-watch-tools/specs/panel-menu2-accepted.png` (right). Spec:
   `~/Workspace/pr-watch-tools/specs/panelmenu2.md`.
4. **Move-out: the page shell (header row, columns, tabs) becomes a component.** *(S · polish)* No visible change. ui/shell/; mounts the other parts by id until they move. Parent of the dashboard's other move-outs, so first. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (1).
5. **Move-out: the health chip and the interval menu become a component.** *(S · polish)* No visible change. ui/chip/, out of index.html's "header" and "the interval". Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (2).
6. **Move-out: Recent becomes a component.** *(S · polish)* No visible change. ui/recent/: the timeline and its pages. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (6).
7. **Move-out: the grey cover becomes a component.** *(S · polish)* No visible change. ui/cover/: why the cards are grey. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (7).
8. **Move-out: toasts and dialogs become components.** *(S · polish)* No visible change. ui/toast/ and ui/dialog/; ask() keeps its name. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (8).
9. **Move-out: the terminal sheet becomes a component.** *(S · polish)* No visible change. ui/terminal/; xterm.js still loads only when a terminal opens. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (9).
10. **Move-out: the Settings sheet's frame becomes a component.** *(S · polish)* No visible change. ui/settings/: the sheet, sidebar, search and Save bar. Parent of the Settings sections. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (11).
11. **Move-out: Updates and What's new become a component.** *(S · polish)* No visible change. ui/updates/. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (13).
12. **Move-out: the Errors sheet becomes a component.** *(S · polish)* No visible change. ui/errors/, with the Health lines. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (14).
13. **Move-out: the tour becomes a component.** *(S · polish)* No visible change. ui/tour/: TOUR and its walker. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (15).
14. **Move-out: bin/clock.py, the one place that reads the time.** *(S · polish)* No visible change. Out of prwatch.py: now, parse_stamp, clock, the day and span words; the ages in server.py go through it. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (17).
15. **Move-out: bin/health.py.** *(S · polish)* No visible change. Out of prwatch.py's and server.py's health sections. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (20).
16. **Conditional GitHub reads: an unchanged answer is a 304.** *(M · behaviour)* The rest of "Push, not poll" (the maintainer: "performance is important, quick updates, callbacks, no heavy libraries and bloat"): the watcher's and the dashboard's REST reads of GitHub (a PR's reviews, the repo, main's head) send If-None-Match with the ETag of the last answer, through prwatch.gh (the one place that starts gh), kept per address in the state folder; a 304 reuses the kept answer and is not counted against the API limit. GraphQL has no ETag: unchanged. The fake gh learns ETags. Spec: `~/Workspace/pr-watch-tools/specs/pushnotpoll.md` (the ETag bullet).
17. **Move-out: dashboard/setup_api.py.** *(S · polish)* No visible change. Out of server.py's "setup wizard". Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (24).
18. **Move-out: bin/reopen.py.** *(S · polish)* No visible change. Out of background.py: a closed session, opened again. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (27).
19. **Logs: one sheet on the dashboard, Events and Activity.** *(M · polish)* The maintainer: "events log needs a design
    overhaul btw, it shouldn't be a separate window, inconsistent with other logs", then "I like the log events view for
    now". The Logs window goes; one sheet like Errors with tabs Events and Activity (the Actions tab was the same log as
    Activity); Errors stays apart; no focus ring on sheet titles. Look: `~/Workspace/pr-watch-tools/specs/logs-accepted-events.png`.
    Spec: `~/Workspace/pr-watch-tools/specs/logsheet.md`.
20. **Settings: Uninstall at the foot, clear Check and Undo.** *(M · polish)* The maintainer: "last three colored text buttons can
    be on the left bottom where the tabs are, at the most bottom just a big button with background Uninstall ... a
    confirmation dialog explaining what will happen, and a delimiter". The bottom bar keeps status, Check GitHub access (was a bare "Check") and Undo; the
    sidebar ends with Take the tour, Re-run setup, a line, then a red Uninstall button that asks first and says what it
    does; Undo last save lists only what it changes (old → new) and asks with a red button. Spec:
    `~/Workspace/pr-watch-tools/specs/settingsfoot.md`.

21. **Notifications in the header, Automatic review on the Repos heading, the picker in the control bar.** *(M · polish)* The maintainer: "move
    notifications to the button in the header, and move auto review to the repos title aligned with other autoreview
    buttons". Notifications becomes a bell button next to ⚙ (slashed when off); the Automatic review switch sits on the
    Repos heading in the same column and words as each repo's Auto review. The interval picker moves into the control bar (with delimiters); the status stays in the header. Also the seven pieces from the dropped status pill (after hours, Manual, shut down, the picker's menu, the area names).
    Look:
    `~/Workspace/pr-watch-tools/specs/switches-accepted.png`. Spec: `~/Workspace/pr-watch-tools/specs/switchesmove.md`.

22. **Move-out: the PR cards become a component.** *(M · polish)* No visible change. ui/card/, out of index.html's "cards" (~210 lines), with the lock box and the checks' pills. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (3).
23. **Move-out: the My PRs cards become a component.** *(M · polish)* No visible change. ui/mycard/, out of index.html's "My PRs" (~300 lines). Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (4).
24. **Move-out: the review queue becomes a component.** *(M · polish)* No visible change. ui/queue/: the queue, your own order (drag, Move up / down) and the workers ring. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (5).
25. **Move-out: the menu-bar panel becomes a component.** *(M · polish)* No visible change. ui/panel/: /panel's tiles, rows and questions. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (10).
26. **Move-out: the Settings sections become components.** *(M · polish)* No visible change. ui/settings-<section>/, after the Settings frame: fields from RULES, repos and rules, team presets, phone. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (12).
27. **Move-out: bin/github.py, the one place that starts gh.** *(M · polish)* No visible change. Out of prwatch.py: gh_env, gh_run, gh, gh_text, gh_login, gh_path and what a review of ours is; review-status.py and update.py call it. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (16).
28. **Move-out: bin/errors.py.** *(M · polish)* No visible change. Out of prwatch.py: report(), the records, and announcing them. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (18).
29. **Move-out: bin/schedule.py.** *(M · polish)* No visible change. Out of prwatch.py: the watcher's schedule, the old Pause, shut down, the working hours. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (19).
30. **Move-out: dashboard/cards.py.** *(M · polish)* No visible change. Out of server.py's "what each card says" (~640 lines), in two modules. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (21).
31. **Move-out: dashboard/presets.py.** *(M · polish)* No visible change. Out of server.py's two team-preset sections. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (22).
32. **Move-out: dashboard/settings_api.py.** *(M · polish)* No visible change. Out of server.py: Settings' validate, save and undo, and the interval presets. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (23).
33. **Move-out: bin/queue.py.** *(M · polish)* No visible change. Out of background.py: the queue and Review now (order, Go first, your own order). Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (25).
34. **Move-out: bin/session.py and bin/tmux.py.** *(M · polish)* No visible change. Out of background.py: one session, Stop and Close; the tmux calls apart. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (26).

## Later (parked, not in the queue)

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
- The full `tests/run.sh` runs the tests side by side (about 2 min; `TEST_JOBS=1` for one at a time). Each test class
  may be split into parts that each set up again: a test never relies on what an earlier test changed.
- Full `tests/run.sh` once before each push, in `../pr-watch-test`, never in the build folder: commit in
  `../pr-watch-dev`, `git -C ../pr-watch-test checkout --detach <commit>`, run the suite there and keep building
  meanwhile; push that commit when it passes. Between commits run only the files you touched (`tests/run.sh test_x`).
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
