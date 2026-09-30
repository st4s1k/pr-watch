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

The queue runner (`~/Workspace/pr-watch-tools/run-queue.sh`) takes the items, one fresh session each; next: working hours are optional, off means always working (item 1).

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

Nothing.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.

1. **Review now: never held by the working hours, and says at once when there is nothing to review.** *(S · bug)* The
   maintainer: "that's weird" (orders#142: Review now queued a pass "at 08:00" for a head already approved; the card also
   said "notify only (outside 08:00–23:00)"), then "so I'm a hostage of working hours". Review now starts at any hour;
   it checks "nothing new" first and answers at once; a card in the line shows only its queue line; the pressed button
   reads "In line". Spec: `~/Workspace/pr-watch-tools/specs/reviewnowfirst.md`.
2. **Release notes: a tag on every line, wrapped lines joined.** *(S · bug)* The maintainer, on What's new for v1.24.3:
   "a little bland isn't it? earlier I saw added, changed, and so on tags". The v1.24.3 section gets its Added / Changed
   / Fixed tags back; What's new joins a bullet's wrapped lines; a test fails any untagged bullet. Spec:
   `~/Workspace/pr-watch-tools/specs/releasenotes.md`.
3. **Working hours are optional: off means always working.** *(S · behaviour)* The maintainer: "working hours is quite
   limiting, I want it to be optional, if off then always working". A Working hours switch (off for a new install; an
   existing config with hours keeps them on): off = every check at the interval, notifications and automatic review at
   any hour. The header shows "always" in place of the times. Spec: `~/Workspace/pr-watch-tools/specs/hoursoptional.md`.
4. **Settings: Save within reach, also from "Discard changes?".** *(S · polish)* The maintainer: "when I click outside
   the settings popup I want to see a save button as well, cause it's a long settings popup ... to scroll down to the
   bottom and save". Leaving with changes asks Save / Discard / Keep editing; while there are changes a Save bar stays
   pinned to the bottom of the sheet. Spec: `~/Workspace/pr-watch-tools/specs/settingssave.md`.
5. **Rules and groups in Settings: clear approval box, members as a list.** *(S · polish)* The maintainer: "what does you
   approve mean" (on a Comments only row) and "I don't like comma separated ... some nice add button with a list and X
   next to the name to remove". The approval box offers "auto approve / manual approve / as above" and hides
   where it does nothing; a group's members become a list with × on each row and an input with a "+" button. Spec:
   `~/Workspace/pr-watch-tools/specs/rulelabels.md`.
6. **Settings in sections, a sidebar on the left.** *(M · polish)* The maintainer: "anything about improving the layout
   of the settings to be more intuitive?", picked the sidebar, "don't want pills everywhere, getting annoying". General,
   Checking, Reviews, Repos & rules, Jira & references, Updates, Claude Code, Phone, then Advanced; search; one line of
   help per field with More; the Save bar pinned; no pill rows (compact dropdowns; a select for sections on a phone).
   Mockup: `~/Workspace/pr-watch-tools/mockups/settings-layout-A.png`. Spec: `~/Workspace/pr-watch-tools/specs/settingslayout.md`.
7. **A guided tour after the first setup.** *(L · polish)* The page dims and lights up one element at a time; a small card next to it
   explains it in one or two plain sentences, so the user understands it at once (the maintainer: not literal
   "What / How / Why" labels; eloquent and straightforward, e.g. "The watcher's pulse. Green means it checked GitHub a
   moment ago and the list below is current; the ring counts down to the next check."). First run: the 8 essentials
   (chip, the interval pill, Check now, the guard, Automatic review, the bands, a card, Settings); the rest an optional
   "More" part at the end. Next / Back / Skip tour, arrow keys and Escape,
   "4 of 12". Stops: the health chip, the interval pill in the chip (every 1m ▾, manual), Check now and Pause, the Stale-main guard,
   Notifications, Automatic review and its hours, the repo tabs, the bands (Your turn, Reviewing now, Author's turn),
   a card and its pills, Unblock, Repos, Recent, Errors, Activity, Update, the theme menu, Settings; steps whose element
   is not shown are skipped. Starts once after the first setup; again from Settings → Take the tour and the app's menu.
   Readable in every theme and at phone width. A test checks every step points at an element that exists.
8. **Errors, part 3.** *(XL · behaviour)* Every outside call wrapped (gh, git, launchctl, notifications, files, JSON, tracker, network):
   per-repo isolation, retries with backoff for passing errors only, timeouts, atomic writes, broken state backed up
   and rebuilt. Logs folder button + support bundle. Fault tests (timeouts, 401/403/404/422/500, rate limit, bad JSON,
   broken state, read-only folders, launchctl and notification failures).
9. **My PRs: a private review of your own PRs.** *(XL · feature)* A separate My PRs view (the maintainer: "a separate review page for
   the user itself, that won't display comments or status in the GitHub PR, all will happen in that separate view,
   otherwise it would look like the user is leaving themselves comments"). It lists your open PRs with Review now;
   with automatic review on, a new push is reviewed again (in the working hours). Nothing goes to GitHub: no lock, no
   comments, no approval, no status; the Claude session gets read-only GitHub commands only (gh pr view/diff/checks,
   git, reading files) and writes only its findings into <state_dir>/self-review/. The page shows the findings per
   file (what is wrong, a small fix snippet, a link to the line on GitHub), each marked done or not relevant; after a
   push it says which are fixed and which are new. The pr-review skill gets a private mode (same method, local record).
   Each finding has **Copy as prompt** on the right of its row, and the panel **Copy all as prompt**, each with a small
   robot icon (AI) after the text: a prompt ready
   to paste into a coding assistant session already open in that repo, so no repo, PR or branch line: it starts with
   "Fix this review finding:", then file and line, the problem in plain words, the fix snippet; change only what this
   needs, add or fix the test, run the tests, do not push.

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
