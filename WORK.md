# Work tracking

The one place to pick up pr-watch development in a new session. It holds only the work in progress and the queue.
Why things are the way they are: `DECISIONS.md`. What shipped: `CHANGELOG.md` and `git log`.

## Resume here

1. Work from a Claude session opened in this folder (`cd ~/Workspace/pr-watch && claude`), never from a session in a
   service repo.
2. `git fetch && git log --oneline -5 origin/main` and `git worktree list`: a build in progress lives in the worktree
   `../pr-watch-dev` on a branch named after the item; `../pr-watch-test` is only for test runs.
3. Read `DECISIONS.md`, then **In progress** below, then take the first item of **Queue**.
4. This checkout is the running app. It moves only by release: push to `main`, cut a release
   (`bin/release.sh vX.Y.Z`), then press Update in the dashboard (or `bin/update.py`). The one exception: edit this
   file here and push it at once.

## In progress

Next: Errors part 2 (built, being fitted onto main in `../pr-watch-dev`), then the terminal in the dashboard. One
build and one full test suite at a time (`TEST_JOBS=4`), to keep the machine cool.

**Live install state:** automatic review is off since Friday 2026-09-25 evening (weekend). The maintainer turns it back
on from the dashboard. The watcher and the stale-main guard keep running.

## Waiting for the maintainer

Nothing.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
By use: faster builds, reviews that are right, reviews that run by themselves, errors, teams. The README pictures
come at the very end: every UI item above changes them.

1. **Terminal in the dashboard.** An "Open terminal" button on the reviewing card opens that Claude session in the
   page: xterm.js (vendored, MIT) talks to a PTY on the local server running `tmux attach`. Type into it and answer
   permission prompts there. Safety: localhost only, token required, Origin checked on every terminal request.
2. **Errors, part 2.** Error notifications, OS + UI: first time, "still failing" after N min, "recovered"; critical
   always notifies. Health self-check (watcher alive, last good cycle per repo, gh login per host, disk writable,
   config valid, update state). Activity panel: everything done under the user's name (posted, dismissed, updated,
   config changed, unblocked), linked.
3. **Errors, part 3.** Every outside call wrapped (gh, git, launchctl, notifications, files, JSON, tracker, network):
   per-repo isolation, retries with backoff for passing errors only, timeouts, atomic writes, broken state backed up
   and rebuilt. Logs folder button + support bundle. Fault tests (timeouts, 401/403/404/422/500, rate limit, bad JSON,
   broken state, read-only folders, launchctl and notification failures).
4. **Phone-friendly dashboard.** At phone width the header controls, repo tabs and repo switches run off the right
   edge. Wrap them; no sideways scroll.
5. **README pictures.** Every README picture but `themes.png` in the Dark theme: `dashboard-all`, `setup-wizard`,
   `dashboard-settings`, `dashboard-tab`, `dashboard-update` (`?theme=dark`). Today they are taken by hand; add
   `docs/make-screenshots.sh` (same sandbox and Chrome flags as `make-theme-preview.sh`) that takes all five, so they
   can be redone after any UI change. `themes.png` keeps all the themes.
6. **Spring Boot themes, light and dark.** Two colour themes inspired by the Spring Boot look (its green on a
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
