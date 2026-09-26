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

## In progress

Building: updates keep running while the watcher is paused or in Manual (`../pr-watch-updates`). Errors part 2 is
built and waits for its merge (`../pr-watch-dev`). One build and one full test suite at a time (`TEST_JOBS=4`).

**Live install state:** automatic review is off since Friday 2026-09-25 evening (weekend). The maintainer turns it back
on from the dashboard. The watcher and the stale-main guard keep running.

## Waiting for the maintainer

Nothing.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
By use: faster builds, reviews that are right, reviews that run by themselves, errors, teams. The README pictures
come at the very end: every UI item above changes them.

1. **The controls row on one line.** The working-hours fields pushed Events log, Actions log and Check for updates onto
   a second line with a big gap. Move those three to the tabs row, next to Errors (mockup approved: one line at 1000 px).
2. **Setup Extras says why.** Each option says what it gives and when it is needed: the review skills (what Claude
   follows to review a PR; needed for automatic reviews and "review PR N"), the session hook (only if you open Claude
   yourself in that repo; not needed with background reviews). One local-folder field per repo, used by the hook and by
   background reviews (the background change added its own).
3. **Cancel a re-run setup.** When the setup is re-run (a config exists), an X / Cancel in its header leaves without
   saving: with changes it asks "Discard your changes? Nothing is saved." (Keep editing / Discard), without changes it
   goes straight back to the dashboard. Escape and closing the app's window ask the same. A first setup has no Cancel.
   The old "Back to the dashboard" link becomes this button.
4. **A guided tour after the first setup.** The page dims and lights up one element at a time; a small card next to it
   explains it in one or two plain sentences, so the user understands it at once (the maintainer: not literal
   "What / How / Why" labels; eloquent and straightforward, e.g. "The watcher's pulse. Green means it checked GitHub a
   moment ago and the list below is current; the ring counts down to the next check."). First run: the 8 essentials
   (chip, interval and Manual, Check now, the guard, Automatic review, the bands, a card, Settings); the rest an optional
   "More" part at the end. Next / Back / Skip tour, arrow keys and Escape,
   "4 of 12". Stops: the health chip, Manual and the interval presets, Check now and Pause, the Stale-main guard,
   Notifications, Automatic review and its hours, the repo tabs, the bands (Your turn, Reviewing now, Author's turn),
   a card and its pills, Unblock, Repos, Recent, Errors, Activity, Update, the theme menu, Settings; steps whose element
   is not shown are skipped. Starts once after the first setup; again from Settings → Take the tour and the app's menu.
   Readable in every theme and at phone width. A test checks every step points at an element that exists.
5. **Uninstall leaves nothing behind, from the UI.** First rule: nothing of pr-watch keeps running (the maintainer's
   words: "all I care is that those agents and other apps and processes are stopped"): the watcher's launchd job
   (booted out, plist deleted), the tmux review sessions (a running pass stopped, its lock off the PR), every dashboard
   server of this install, the login item, and the app itself; at the end it checks and shows "Nothing of PR Watch is
   running any more" or what is left and why; tests assert no pr-watch process remains. "Uninstall PR Watch…" in the app's menu-bar menu and in ⚙ Settings
   (not only on the setup page). One dialog: the guard's holds listed with Release them; a checkbox **Keep my settings**,
   on by default (settings, your own presets and review marks stay, so a reinstall picks up where it left off); unticked,
   everything pr-watch wrote goes (Application Support, the state folder, the app's logs). Either way it removes the
   watcher, background sessions, skill links, the session hooks it added (from its backups) and the login item; it never
   touches the user's own files (ticket notes, review records in the tickets folder). The app then moves itself to the
   Trash and quits; a checkout removes its Desktop app instead. Dragging the app to the Trash without Uninstall: the
   watcher notices its scripts are gone and says so once (Errors), instead of failing every minute.
6. **Terminal in the dashboard.** An "Open terminal" button on the reviewing card opens that Claude session in the
   page: xterm.js (vendored, MIT) talks to a PTY on the local server running `tmux attach`. Type into it and answer
   permission prompts there. Safety: localhost only, token required, Origin checked on every terminal request.
7. **Errors, part 2.** Error notifications, OS + UI: first time, "still failing" after N min, "recovered"; critical
   always notifies. Health self-check (watcher alive, last good cycle per repo, gh login per host, disk writable,
   config valid, update state). Activity panel: everything done under the user's name (posted, dismissed, updated,
   config changed, unblocked), linked.
8. **Errors, part 3.** Every outside call wrapped (gh, git, launchctl, notifications, files, JSON, tracker, network):
   per-repo isolation, retries with backoff for passing errors only, timeouts, atomic writes, broken state backed up
   and rebuilt. Logs folder button + support bundle. Fault tests (timeouts, 401/403/404/422/500, rate limit, bad JSON,
   broken state, read-only folders, launchctl and notification failures).
9. **Phone-friendly dashboard.** At phone width the header controls, repo tabs and repo switches run off the right
   edge. Wrap them; no sideways scroll.
10. **README pictures.** Every README picture but `themes.png` in the Dark theme: `dashboard-all`, `setup-wizard`,
    `dashboard-settings`, `dashboard-tab`, `dashboard-update` (`?theme=dark`). Today they are taken by hand; add
    `docs/make-screenshots.sh` (same sandbox and Chrome flags as `make-theme-preview.sh`) that takes all five, so they
    can be redone after any UI change. `themes.png` keeps all the themes.
11. **Spring Boot themes, light and dark.** Two colour themes inspired by the Spring Boot look (its green on a
    light page and on a dark one). Inspiration only, not a copy: take the palette from spring.io when built and tune
    it with the contrast checks. They go under "Colour themes" in the picker and into `docs/themes.png`. Names to
    settle when built: the brand name, or a neutral one as with Ocean Breeze.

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
