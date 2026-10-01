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

Next: The review writes its whys.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

Nothing.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **The review writes its whys.** *(S · bug)* The maintainer: "there's no why here" (#66's table after v1.36.0: the skill
   has the rule, the session ignored it in all 30 descriptions). The rule moves into the session's prompt, a hook in
   pr-watch's own sessions refuses a description without " — to <why>", and a table with no whys drops the column. Spec:
   `~/Workspace/pr-watch-tools/specs/whyprompt.md`.
2. **No PR waits forever behind smaller ones.** *(S · behaviour)* The maintainer, on a PR (#66) waiting 28 min: "this
   is waiting very long time" (smallest first let a 15-line PR and three private reviews go ahead of its 516 lines). A PR
   waiting longer than 15 min (a setting) goes first, oldest first; the card says so. Spec:
   `~/Workspace/pr-watch-tools/specs/nostarve.md`.
3. **A private review waits until you stop pushing.** *(S · behaviour)* Behind #66's wait: four private reviews
   of auth #211 in 15 minutes, one per push. A private review from a push starts once 5 min pass with no new push (at most
   15 min after the first); a running one is not stopped; Review now does not wait. Spec:
   `~/Workspace/pr-watch-tools/specs/minequiet.md`.
4. **A PR in line can be sent to the front.** *(S · feature)* The maintainer, on a PR (#66) waiting 28 min: "do you
   see a button there saying review now?" (a PR in line has none, and the command refuses it: "in line already"). A card
   in line keeps a **Go first** button; the command moves it too. Spec: `~/Workspace/pr-watch-tools/specs/gofirst.md`.
5. **The review line, in one place.** *(S · feature)* The maintainer: "I want to have a watch queue visible somewhere,
   cause I assume it is sequential not in parallel". A "Review line" panel above Repos: the pass running now, then the
   PRs in the order they start, each with why it is there or what it waits for; a click goes to its card. Spec:
   `~/Workspace/pr-watch-tools/specs/reviewline.md`.
6. **The tour shows an example where the page has nothing to show.** *(S · feature)* The maintainer: "if there's nothing
   in YOUR TURN the tour should provide an example during the tour and other stuff like that" (a stop with nothing to
   point at is dropped today). An empty band, card, finding or line gets a sample tagged "Example" for that stop only,
   gone after it. Spec: `~/Workspace/pr-watch-tools/specs/tourexample.md`.
7. **Docs: one folder per doc, shown when opened.** *(S · docs)* The maintainer: "organize docs better a dir with a readme
   and required images if any, so that it's displayed already when opened", "dir per doc I mean". docs/install/README.md
   with its pictures, and so on per doc; docs/README.md lists them; the picture scripts go to docs/development/; every
   link follows. Spec: `~/Workspace/pr-watch-tools/specs/docsdirs.md`.
8. **The menu-bar panel uses the same interval picker as the dashboard.** *(S · polish)* The maintainer: "you didn't add
   the same style picker for the check interval in menu bar view". The panel's preset pills go; its chip ends with the
   same "every 1m ▾" button and plain menu (with the after-hours value and moon), fitting the 380 px popover. Spec:
   `~/Workspace/pr-watch-tools/specs/panelpicker.md`.
9. **Ages read in weeks past 7 days.** *(S · polish)* The maintainer, on "CI red · 126 d": "we should format this as well
   as we did with time, more than 24h 1d, 7d - 1w, max in weeks, months are variable, don't want to mess with
   calendars". s, min, h, d, then w from 7 days ("18 w"); never months; the page and setup.py the same. Spec:
   `~/Workspace/pr-watch-tools/specs/spans.md`.

10. **Show all has Show less.** *(S · polish)* The maintainer: "having show all needs show less as well in my PRs". An
    opened code box on My PRs folds again with Show less (kept across re-renders); other openers on the pages get their
    way back too. Spec: `~/Workspace/pr-watch-tools/specs/showless.md`.
11. **Every failing check is a pill: red when required, amber when not.** *(M · behaviour)* The maintainer: "CI red
    should ignore PR size labeler, its non blocking", then "we can display all the checks that fail, even those non
    required, but with another color, not red" (auth#210 sat under Author must fix with only the labeler failing). One
    pill per failing check, its click = GitHub's Details; only a red (required) one makes Author must fix. Spec:
    `~/Workspace/pr-watch-tools/specs/checkpills.md`.

12. **Reviews at once: choose how many run side by side, per line.** *(L · feature)* The maintainer: "I want to manage
    queues as well, just like horizontal scaling with pods, I want to choose how many agents work at the same time for
    given jobs, like PR reviews and My PRs". Two lines, PR reviews and My PRs, each 1 to 4 sessions at once (default 1),
    set on the Review line panel and in Settings; each pass in its own worktree. Spec:
    `~/Workspace/pr-watch-tools/specs/pools.md`.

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
