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

Open channel: the review that found the problems talks to the session that fixes them.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

Nothing.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **Open channel: the review that found the problems talks to the session that fixes them.** *(M · feature)* The
   maintainer: "press open channel and get a line to copy ... the opened channel should contain the problems", "what's the
   point in opening a channel if nobody joins?". On a My PRs card with findings, Open channel writes the channel with the
   findings, copies `/open-channel join <name>` at once, and the review's own session joins (reopened with its memory when
   it had closed) and stays open while the channel is. Spec: `~/Workspace/pr-watch-tools/specs/minechannel.md`.
2. **A conflict with main gets a short pass that suggests the resolution.** *(M · feature)* The maintainer: "how about
   running it but only if there are conflicts, it may comment suggestions and solutions". When main moves, pr-watch
   trial-merges each open PR in code (no tokens); only a conflicting PR gets a short session that posts one comment with
   a suggested resolution per file (your own PRs: on the card, private); once per conflict, no lock. Spec:
   `~/Workspace/pr-watch-tools/specs/conflictpass.md`.
3. **Auto-rebase: Rebase now, per-repo switches, the panel row, the local branch.** *(M · feature)* Part 2 of "My PRs
   rebase themselves when main moves": Rebase now on a card behind main (and for all behind, and as a hover action in the
   panel), the per-repo switches in Repos, the panel's "Auto-rebase my PRs" row, and moving your local branch to the new
   head when its checkout is clean on it. Spec: `~/Workspace/pr-watch-tools/specs/autorebase.md` (part 2).
4. **The status pill: Check now, the interval and the state in one piece.** *(M · feature)* The maintainer: "move check
   now button into the status of the check, button hidden while checking", "how about a complete redesign from scratch?",
   then a long round of picks. Built from scratch to `~/Workspace/pr-watch-tools/specs/statuspill-accepted.png` and the
   open menu `specs/statuspill-menu-accepted.png` (variant 1): one pill of fixed width, Check now / Checking… in the same
   place, the interval picker, the state with its countdown; the menu on one grid with time fields. Spec:
   `~/Workspace/pr-watch-tools/specs/statuspill.md`.
5. **The panel's picker menu gets the dashboard's pieces.** *(S · polish)* The maintainer: "seems like the menu panel is
   missing some stuff we added to the picker popup", then picked the second example. Working hours with its switch and
   time fields on one row, "During hours" / "After hours", the choices on one line each with the duration field after
   them. Look: `~/Workspace/pr-watch-tools/specs/panel-menu2-accepted.png` (right). Spec:
   `~/Workspace/pr-watch-tools/specs/panelmenu2.md`.
6. **Logs: one sheet on the dashboard, Events and Activity.** *(M · polish)* The maintainer: "events log needs a design
   overhaul btw, it shouldn't be a separate window, inconsistent with other logs", then "I like the log events view for
   now". The Logs window goes; one sheet like Errors with tabs Events and Activity (the Actions tab was the same log as
   Activity); Errors stays apart; no focus ring on sheet titles. Look: `~/Workspace/pr-watch-tools/specs/logs-accepted-events.png`.
   Spec: `~/Workspace/pr-watch-tools/specs/logsheet.md`.
7. **Settings: Uninstall at the foot, clear Check and Undo.** *(M · polish)* The maintainer: "last three colored text buttons can
   be on the left bottom where the tabs are, at the most bottom just a big button with background Uninstall ... a
   confirmation dialog explaining what will happen, and a delimiter". The bottom bar keeps status, Check GitHub access (was a bare "Check") and Undo; the
   sidebar ends with Take the tour, Re-run setup, a line, then a red Uninstall button that asks first and says what it
   does; Undo last save lists only what it changes (old → new) and asks with a red button. Spec:
   `~/Workspace/pr-watch-tools/specs/settingsfoot.md`.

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
