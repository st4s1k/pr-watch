# Work tracking

The one place to pick up pr-watch development in a new session. It holds only the work in progress and the queue.
Why things are the way they are: `DECISIONS.md`. What shipped: `CHANGELOG.md` and `git log`.

## Resume here

1. Work from a Claude session opened in this folder (`cd ~/Workspace/pr-watch && claude`), never from a session in a
   service repo.
2. `git fetch && git log --oneline -5 origin/main` and `git worktree list`: a build in progress lives in the worktree
   `../pr-watch-dev` on a branch named after the item; `../pr-watch-test` is only for test runs.
3. Read `DECISIONS.md`, then **In progress** below, then take the first item of **Queue**.
4. This checkout is the running app. Change it only by pushing to `main` and pressing Update in the dashboard (or
   `bin/update.py`). The one exception: edit this file here and push it at once.

## In progress

Building side by side, each in its own folder: Fast tests (`../pr-watch-fast-tests`), Two header fixes
(`../pr-watch-header-fixes`), and a fix for the header that wraps badly when an update is available
(`../pr-watch-header-compact`). Manual checking comes after the two header builds.

**Live install state:** automatic review is off since Friday 2026-09-25 evening (weekend). The maintainer turns it back
on from the dashboard. The watcher and the stale-main guard keep running.

## Waiting for the maintainer

Nothing.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
By use: faster builds, reviews that are right, reviews that run by themselves, errors, teams. The README pictures
come at the very end: every UI item above changes them.

1. **Fast tests.** `tests/run.sh` runs 162 tests one at a time: about 6.5 minutes. Run the test files side by side across
   the CPU cores (keep one temp HOME per test). Keep `tests/run.sh <module>` for one file.
2. **Two header fixes.** (1) "Watched by session X" stays after that session stopped: show "nobody is watching (last
   seen HH:MM)" once the owner's heartbeat is older than 3 min. (2) "OK · 2 min ago · checking…" is confusing while a
   check runs: show "checking now" alone during a check, and "OK · N s ago" (from the last finished check) otherwise.
3. **Manual checking.** A compact **Manual** button (a small hand icon, tooltip "Manual: checks only when you
   press Check now") as the first button INSIDE the same pill group as 1m 5m 15m 30m 1h, the same size as the others,
   lit when on; it must not push the other header items. The watcher then never checks by itself, only on **Check
   now** (the stale-main guard too: it runs in the same check). `check_interval: 0` means manual; the LaunchAgent
   then has no StartInterval. The chip shows "manual · last check N ago", no countdown. Pause/Resume, Settings and
   the setup page know it. Tests with the fake launchctl.
4. **Reference repos at their latest main.** The review reads the reference repos (`reference_repos`: an
   architecture repo, a platform library) from whatever the local folder holds; one was 3 days behind GitHub when
   checked. Fix, in the pr-review skill and a small helper (`bin/refs.py sync|show|grep|status`):
   - before a pass: `git fetch` each reference repo, then read only from `origin/<default branch>`
     (`git show`, `git grep`, `git ls-tree`), never the working tree;
   - never pull, check out or reset there: the user may have their own work in those folders;
   - a fetch that fails: say so in the review record, and mark findings that rest on that repo "as of <last fetch>";
   - links in comments use the commit that was read.
   Also a generic skill `check-reference` in `skills/` (the neutral form of a personal architecture skill): answer
   questions from the reference repos (decision records, service docs, event schemas, OpenAPI) using the same helper,
   so any session can use it, not only reviews. Linked by the installer like the other skills.
   Dashboard (Settings, reference repos): per repo "fetched N min ago · main at abc1234" and a Fetch now button.
5. **Resolved threads.** A thread of yours that someone else resolved since the last mark is a change that needs a
   pass (GraphQL `reviewThreads`: `isResolved`, `resolvedBy`). Card reason "<author> resolved your comment on
   <path>". Fake-gh GraphQL fixtures.
6. **Releases: the updater follows tags.** The update check looks for the newest release tag (`vX.Y.Z`) on the upstream,
   not the branch head. "Update available" only for a newer tag; Update fast-forwards to that tag (refused as today on
   local changes or divergence). The dialog shows that release's CHANGELOG section (sections become
   `## vX.Y.Z · YYYY-MM-DD`). The badge shows the version, not a commit. `bin/release.sh vX.Y.Z` checks tests pass, the
   changelog has the section and the tree is clean, then tags and runs `gh release create` with the section as notes.
   First release `v1.0.0` = `main` once this item is in.
7. **Company-neutral skills.** The review skill names one company's CI job and uses three examples from its code (a
   Spring Boot bump, a "ledger" client, a `common-core` filter). Make the not-waited check a config key
   (`approval_skip_checks`, list of check/job names, default empty) read by the skill and the dashboard; rewrite the
   examples as neutral ones with the same lesson; add these words to the company-string check in `tests/run.sh`.
8. **Automatic-review working hours.** `auto_review.hours = {from: "08:00", to: "19:00"}` (local time, default
   08:00–19:00, windows across midnight work). Outside: "notify only (outside 08:00–19:00)". The stale-main guard runs
   24/7. Next to the switch on the dashboard: two time pickers and "active now" / "paused until 08:00". Settings +
   setup page; `session-start.sh` prints it. Fake-clock tests.
9. **Background review sessions.** While automatic review is on, the watcher starts Claude by itself for each PR that
   needs a review, one at a time, in that repo's folder, with the pr-review skill and the claim/release steps. It is an
   interactive `claude "<review prompt>"` inside tmux (session `pr-watch-<repo>-<pr>`), so it survives a dashboard
   restart and `tmux attach` also works. It stays open 30 min after the pass for questions, then closes. Respects the
   on/off switch and the working hours. Needs: a fixed allowed-tools list (gh, git, reading files), a time limit per
   pass, tmux as a dependency (setup check + Fix button). "Reviewing now" card shows it with Stop and Close. Tested
   with a fake `claude` in the sandbox. Replaces the hand-opened session with the Monitor and the per-repo session
   hook.
10. **Terminal in the dashboard.** An "Open terminal" button on the reviewing card opens that Claude session in the
    page: xterm.js (vendored, MIT) talks to a PTY on the local server running `tmux attach`. Type into it and answer
    permission prompts there. Safety: localhost only, token required, Origin checked on every terminal request.
11. **Errors, part 1.** One error model (`report(source, severity, message, detail, fix_hint, link)`), `errors.log`
    (JSON lines, rotated, deduplicated with count + first/last seen); dashboard Errors panel (severity, count, times,
    fix hint, link, filters, acknowledge, copy details).
12. **Errors, part 2.** Error notifications, OS + UI: first time, "still failing" after N min, "recovered"; critical
    always notifies. Health self-check (watcher alive, last good cycle per repo, gh login per host, disk writable,
    config valid, update state). Activity panel: everything done under the user's name (posted, dismissed, updated,
    config changed, unblocked), linked.
13. **Errors, part 3.** Every outside call wrapped (gh, git, launchctl, notifications, files, JSON, tracker, network):
    per-repo isolation, retries with backoff for passing errors only, timeouts, atomic writes, broken state backed up
    and rebuilt. Logs folder button + support bundle. Fault tests (timeouts, 401/403/404/422/500, rate limit, bad JSON,
    broken state, read-only folders, launchctl and notification failures).
14. **Team presets, part 1.** A preset = title + repos (guard / automatic-review flags) + optional hours and interval.
    Built-ins in `presets/default-presets.json` (exempt from the company-string check), one per team of the
    maintainer's org, each repo with its ownership evidence (CODEOWNERS, the ticket tracker's team field). Setup step
    "Choose your team"; Apply shows a diff first.
15. **Team presets, part 2.** Manager in Settings: edit, duplicate, delete (built-ins too, hidden locally), create
    (blank or from the current config), restore built-ins.
16. **Phone-friendly dashboard.** At phone width the header controls, repo tabs and repo switches run off the right
    edge. Wrap them; no sideways scroll.
17. **Desktop app (DMG).** A small native macOS app in Swift (`swiftc`, no Xcode project): a window with the
    dashboard (WKWebView) and a menu-bar icon with the "your turn" count; native notifications; open at login. It
    replaces the AppleScript Desktop app; the Python server and the LaunchAgent stay (the app starts the server; the
    LaunchAgent runs the scripts inside the app). Settings and state move to `~/Library/Application Support/PR Watch`
    for app installs; git checkouts work as today. First launch opens the setup page, later ones the dashboard.
    - Shipped as a DMG (drag to Applications), built by a GitHub Actions workflow on each release tag: tests, build,
      DMG, SHA-256, attached to the release. Signed and notarized when Developer ID secrets are set; unsigned otherwise
      (macOS then asks once: Open Anyway).
    - Update for app installs: Update downloads the release's app, checks the SHA-256 (and the signature when
      signed), swaps it in Applications, restarts the app and the watcher. Git checkouts keep the fast-forward. Both
      follow tags (needs the Releases item first).
    - The setup page checks what a DMG cannot hold, each with a Fix button: gh and its login, Python 3 (Apple's
      Command Line Tools), Claude Code (optional, for automatic reviews).
18. **README pictures.** Every README picture but `themes.png` in the Dark theme: `dashboard-all`, `setup-wizard`,
    `dashboard-settings`, `dashboard-tab`, `dashboard-update` (`?theme=dark`). Today they are taken by hand; add
    `docs/make-screenshots.sh` (same sandbox and Chrome flags as `make-theme-preview.sh`) that takes all five, so they
    can be redone after any UI change. `themes.png` keeps all the themes.
19. **Spring Boot themes, light and dark.** Two colour themes inspired by the Spring Boot look (its green on a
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
  several commits. When a few features are on `main`, cut a release (tag + notes from CHANGELOG). Keep each job to
  minutes, not hours.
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
