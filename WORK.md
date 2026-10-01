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
   the build workflow for one queue item (build, one Sonnet reviewer, fix), `ship.py` (an item's docs at push time),
   `shoot.py` (screenshots), `usage.py` (Claude usage in % of the 5-hour window and of the week), and `specs/` (the
   written-up specs of queued items).
6. **Usage:** a hook runs `usage.py --gate 15` before every build here: a build waits while the week's use is more
   than 15 points ahead of the calendar. Each shipped build says what it cost. Start a new session every 2 or 3 queue
   items (a long session rereads a big context at every reply); before ending one, **In progress** says exactly
   where things are.

## In progress

Next: My PRs: a PR behind main says so, with a prompt to rebase.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

Nothing.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **An update says the app will restart, and restarts at once.** *(S · behaviour)* The maintainer: "the app restarts
   after some time after update to the UI, maybe add a message or something informing the user that it will happen,
   cause it's unexpected" (the new page shows, then up to 30 s later the window closes and comes back). The page says
   "Updating to v1.33.0 · the app restarts by itself to finish"; the app restarts within seconds of the swap; after it,
   one toast "Updated to v1.33.0 · What's new". Spec: `~/Workspace/pr-watch-tools/specs/restartnote.md`.
2. **My PRs: a PR behind main says so, with a prompt to rebase.** *(S · feature)* The maintainer: "no action I can take
   here from UI" (a PR's private review said "rebase and push"; the card had nothing), then "only prompts ...
   or at least a message visible in UI red or something saying to rebase stale main something, invent". A red line on
   the card ("Behind main (a718468): rebase on main and force-push") and Copy as prompt, whose prompt rebases and
   pushes with --force-with-lease; nothing goes to GitHub. Spec: `~/Workspace/pr-watch-tools/specs/minebehind.md`.
3. **My PRs: the prompts push, so the next review sees the fix.** *(S · feature)* The maintainer: "I also need the
   ability to recheck my prs, cause I've already pasted the prompts into the session and fixed them, still shows old
   fixes" (the prompts said "do not push"; the private review reads GitHub only). The prompts end with "commit and
   push"; a card at its reviewed head says "Fixed them? Commit and push: the next review starts by itself." Spec:
   `~/Workspace/pr-watch-tools/specs/minepush.md`.
4. **The tour shows every part of the page.** *(S · docs)* The maintainer: "dont forget to update the tour while
   adding/removing features". Stops for what shipped without one (Power, working hours, My PRs, the logs, team
   presets), stale words fixed; from now on each item changes the tour with its feature. Spec:
   `~/Workspace/pr-watch-tools/specs/tourcatchup.md`.
5. **The menu-bar panel uses the same interval picker as the dashboard.** *(S · polish)* The maintainer: "you didn't add
   the same style picker for the check interval in menu bar view". The panel's preset pills go; its chip ends with the
   same "every 1m ▾" button and plain menu (with the after-hours value and moon), fitting the 380 px popover. Spec:
   `~/Workspace/pr-watch-tools/specs/panelpicker.md`.
6. **Ages read in weeks past 7 days.** *(S · polish)* The maintainer, on "CI red · 126 d": "we should format this as well
   as we did with time, more than 24h 1d, 7d - 1w, max in weeks, months are variable, don't want to mess with
   calendars". s, min, h, d, then w from 7 days ("18 w"); never months; the page and setup.py the same. Spec:
   `~/Workspace/pr-watch-tools/specs/spans.md`.

7. **Every failing check is a pill: red when required, amber when not.** *(M · behaviour)* The maintainer: "CI red
   should ignore PR size labeler, its non blocking", then "we can display all the checks that fail, even those non
   required, but with another color, not red" (auth#210 sat under Author must fix with only the labeler failing). One
   pill per failing check, its click = GitHub's Details; only a red (required) one makes Author must fix. Spec:
   `~/Workspace/pr-watch-tools/specs/checkpills.md`.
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
