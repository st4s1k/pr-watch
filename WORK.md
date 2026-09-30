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

The queue runner (`~/Workspace/pr-watch-tools/run-queue.sh`) takes the items, one fresh session each; next: the menu-bar panel over a full-screen app (item 1).

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

Nothing.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.

1. **The menu-bar panel opens over a full-screen app.** *(S · polish)* The maintainer: "it opens the tray on desktop instead of on top
   of that fullscreen app". The panel no longer activates the app (which made macOS jump to the desktop Space where the
   dashboard window is): a non-activating panel on every Space, also over full-screen apps; Dashboard and Settings from
   it still bring the window. Spec: `~/Workspace/pr-watch-tools/specs/trayspace.md`.
2. **The author on its own line, as GitHub does.** *(S · polish)* The maintainer: "I don't like how names are displayed ... github
   handles this better". Under the title a small line "#215 by Lena Kim" (the name no longer after the title,
   where it wrapped alone); Recent puts it in its time line. Mockup A: `~/Workspace/pr-watch-tools/mockups/author-A.png`.
   Also the reviewing card's two session lines become one: "by session 35fba710 · Open terminal · Stop" (the maintainer:
   "seems redundant now that we have open terminal button"). Spec: `~/Workspace/pr-watch-tools/specs/authorline.md`.
3. **Wait only while the author is working through your comments.** *(M · behaviour)* The maintainer: "need a smarter debounce, I set it
   to 0 now cause it kept PRs waiting, debounce only when there are unaddressed comments". A new PR, or a push with
   none of your comments open, starts at once; a pass waits only while some of your comments are open and unanswered
   and the author is still active, ends the wait when all are answered, and never waits more than 3 × quiet_minutes.
   Spec: `~/Workspace/pr-watch-tools/specs/smartquiet.md`.
4. **A short README, the details in docs/.** *(M · docs)* The maintainer: "can we move some of the text from readme to docs/ seems
   very verbose and unformatted". README under ~120 lines (pitch, pictures, install in steps, the most used actions,
   links); the rest moved, reformatted, into docs/install.md, using.md, configuration.md, reviews.md,
   how-it-works.md, troubleshooting.md, development.md. Nothing dropped. Also a picture of the menu-bar panel
   (the maintainer: "there's no tray view preview in the readme"), taken with the others at each release. Spec: `~/Workspace/pr-watch-tools/specs/readme.md`.
5. **Open on your phone over the same Wi-Fi, instead of Tailscale.** *(M · polish)* The maintainer: "is it possible to avoid all that
   and use local network access only?" (the Mac's tailnet is the company's VPN, the phone's another), then "undo
   tailscale integration". The Tailscale code goes; Settings → Open on your phone: the dashboard listens on the Mac's
   Wi-Fi address only while on, answers only the local network, token still required, stops by itself on another
   network; the terminal and setup stay Mac-only. Spec: `~/Workspace/pr-watch-tools/specs/wifi.md`.
6. **Whose PRs get reviewed: Allow list or Deny list.** *(L · feature)* One switch in Settings between two modes (the maintainer's
   words: "a whitelist and a blacklist, two switchable modes, for whose PRs to review"): Deny list (default; review
   everyone but these people; empty = everyone, as today) or Allow list (review only these people). A PR left out gets
   no Your turn card, no automatic review, no review notifications, but is not invisible: a collapsed "Not reviewed
   (Deny list): 3" line. The stale-main guard ignores the lists (merge safety, not reviews). Setup page and Settings;
   the watcher, the dashboard and the background sessions read the same rule.
7. **Uninstall leaves nothing behind, from the UI.** *(L · feature)* First rule: nothing of pr-watch keeps running (the maintainer's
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
8. **A guided tour after the first setup.** *(L · polish)* The page dims and lights up one element at a time; a small card next to it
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
9. **Errors, part 3.** *(XL · behaviour)* Every outside call wrapped (gh, git, launchctl, notifications, files, JSON, tracker, network):
   per-repo isolation, retries with backoff for passing errors only, timeouts, atomic writes, broken state backed up
   and rebuilt. Logs folder button + support bundle. Fault tests (timeouts, 401/403/404/422/500, rate limit, bad JSON,
   broken state, read-only folders, launchctl and notification failures).
10. **My PRs: a private review of your own PRs.** *(XL · feature)* A separate My PRs view (the maintainer: "a separate review page for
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
