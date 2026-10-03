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

Auto-rebase: Rebase now, per-repo switches, the panel row, the local branch.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

Nothing.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **An automatic update that does not install says why, and tries again at the next look.** *(S · bug)* The maintainer: "I
   didn't know manual repo check stops the autoupdates". Manual does not stop updates; v1.56.1 was found at 03:04 in Manual
   and announced, but the automatic install skipped it without a word (likely its DMG not there yet). Now every skip is
   written and shown on the Update button, a release that cannot install yet is not announced, and each 5-min look retries.
   Spec: `~/Workspace/pr-watch-tools/specs/autoupdatewhy.md`.
2. **The tests that fail only when the Mac is busy pass every time.** *(S · bug)* 39 suite runs since 2026-10-01 needed a rerun (~10 min each): test_pages.Pages 29, test_update.ReleaseNotes 11, test_phone.Phone 11, and others. Each waits for its condition instead of a time, proven by 10 runs under load. Spec: `~/Workspace/pr-watch-tools/specs/flakes.md`.
3. **The foundation: components, CSS per component, and guard tests for clean code.** *(L · feature)* The maintainer: "it
   should have a solid foundation of a well written code base, robust, modular, easy to read", "I wish we used a framework,
   it would allow us to use components", then the framework debate (Preact + htm won) and "it would be your responsibility
   to keep everything modular and clean, and SOLID". Preact + htm vendored and inlined (no build), ui/<part>/ JS + CSS per
   component, one store and one api module, tokens.css; the Repos list as the first component; ratchet tests so the big
   files only shrink; the rules in DECISIONS.md; an audit that queues the move-out items. No visible change. Ahead of its size on purpose: the UI items after it are built as components, not into index.html. Spec:
   `~/Workspace/pr-watch-tools/specs/foundation.md`.
4. **Push, not poll: the page, the panel and the app hear changes the moment they happen.** *(M · behaviour)* The
   maintainer: "performance is important, quick updates, callbacks, no heavy libraries and bloat". One Server-Sent Events
   stream from the dashboard server (stdlib only) sends each change as a small event; the page patches only that slice
   and the app's icon follows it, in place of the 3/5/10/30 s polls (a 60 s safety read stays). Builds on the foundation.
   Spec: `~/Workspace/pr-watch-tools/specs/pushnotpoll.md`.
5. **A finished review's session: "End session", not "Close".** *(S · polish)* "Close" on a card whose review is done read like closing the PR; it becomes End session, with the hover "The review is done; this ends its session early. Nothing changes on GitHub." Spec: `~/Workspace/pr-watch-tools/specs/endsession.md`.
6. **Feels like a Mac app, not a web page in a window.** *(M · polish)* The maintainer: "people often hate on electron
   apps, this is very much like it, I want to avoid that hate". Already 1.4 MB to download and ~140 MB in memory with the
   system's WebKit; now budgets as tests (size, memory, idle CPU, first paint), no white flash or empty page on open,
   native behaviour in the web view (no selectable chrome, no web context menu, arrow cursor), a real app menu with
   shortcuts, and VoiceOver labels. Builds on the foundation. Spec: `~/Workspace/pr-watch-tools/specs/nativefeel.md`.
7. **Red buttons look like Power.** *(S · polish)* The maintainer, on the Shut down dialog's button: "this shut down should
   have the same style as the power off button". Every destructive button (button.danger: Shut down, Stop, Uninstall,
   Undo these changes, Quit, Delete…) gets Power's look: red text, the soft red fill (--red-bg) and a red border
   (--red), the same hover; the panel's red question rows stay rows. Today it is red text on a faint red border only.
   Test (pages): button.danger and button.power share colour, background and border in every theme.
8. **An update waits only when it changes what a running job uses.** *(M · behaviour)* The maintainer: "if the update is
   affecting the background job, show update button, if it is desktop app improvement only, and the app can pick up the
   jobs again and display their status/progress, then it's ok to restart". The updater compares the release's job files
   (bin/, skills/, hooks) with the installed ones: app-only changes install at once also while reviews run; job changes
   wait while a job runs and show Update, which installs without breaking the running review. Spec:
   `~/Workspace/pr-watch-tools/specs/updatejobs.md`.
9. **Auto-rebase: Rebase now, per-repo switches, the panel row, the local branch.** *(M · feature)* Part 2 of "My PRs
   rebase themselves when main moves": Rebase now on a card behind main (and for all behind, and as a hover action in the
   panel), the per-repo switches in Repos, the panel's "Auto-rebase my PRs" row, and moving your local branch to the new
   head when its checkout is clean on it. Spec: `~/Workspace/pr-watch-tools/specs/autorebase.md` (part 2).
10. **The panel's picker menu gets the dashboard's pieces.** *(S · polish)* The maintainer: "seems like the menu panel is
    missing some stuff we added to the picker popup", then picked the second example. Working hours with its switch and
    time fields on one row, "During hours" / "After hours", the choices on one line each with the duration field after
    them. Look: `~/Workspace/pr-watch-tools/specs/panel-menu2-accepted.png` (right). Spec:
    `~/Workspace/pr-watch-tools/specs/panelmenu2.md`.
11. **Logs: one sheet on the dashboard, Events and Activity.** *(M · polish)* The maintainer: "events log needs a design
    overhaul btw, it shouldn't be a separate window, inconsistent with other logs", then "I like the log events view for
    now". The Logs window goes; one sheet like Errors with tabs Events and Activity (the Actions tab was the same log as
    Activity); Errors stays apart; no focus ring on sheet titles. Look: `~/Workspace/pr-watch-tools/specs/logs-accepted-events.png`.
    Spec: `~/Workspace/pr-watch-tools/specs/logsheet.md`.
12. **Settings: Uninstall at the foot, clear Check and Undo.** *(M · polish)* The maintainer: "last three colored text buttons can
    be on the left bottom where the tabs are, at the most bottom just a big button with background Uninstall ... a
    confirmation dialog explaining what will happen, and a delimiter". The bottom bar keeps status, Check GitHub access (was a bare "Check") and Undo; the
    sidebar ends with Take the tour, Re-run setup, a line, then a red Uninstall button that asks first and says what it
    does; Undo last save lists only what it changes (old → new) and asks with a red button. Spec:
    `~/Workspace/pr-watch-tools/specs/settingsfoot.md`.

13. **Notifications in the header, Automatic review on the Repos heading, the picker in the control bar.** *(M · polish)* The maintainer: "move
    notifications to the button in the header, and move auto review to the repos title aligned with other autoreview
    buttons". Notifications becomes a bell button next to ⚙ (slashed when off); the Automatic review switch sits on the
    Repos heading in the same column and words as each repo's Auto review. The interval picker moves into the control bar (with delimiters); the status stays in the header. Also the seven pieces from the dropped status pill (after hours, Manual, shut down, the picker's menu, the area names).
    Look:
    `~/Workspace/pr-watch-tools/specs/switches-accepted.png`. Spec: `~/Workspace/pr-watch-tools/specs/switchesmove.md`.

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
