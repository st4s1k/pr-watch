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

Next: stale guard messages fold away (item 1). The queue runner (`~/Workspace/pr-watch-tools`) takes the
items one fresh session at a time. One build and one full test suite at a time (`TEST_JOBS=4`).

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

Nothing.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
By use: faster builds, reviews that are right, reviews that run by themselves, errors, teams. The README pictures
are retaken at every release (item 2).

1. **Stale guard messages fold away, one hold at a time.** The maintainer: "stale messages, like the progress in
   lock, or stale main, are not hidden", and "stale main lock should've released after rebase and if a new stale
   main appeared, another lock should've been placed, but can't have old locks hanging around". Seen: released holds
   and locks left shown in full; one hold posted twice in the same second; a conflict hold not released after the
   rebase that fixed it. Now a hold whose words no longer hold is released and folded away at once, and if the PR
   still has to wait ONE new hold with the current reason replaces it; posting a hold is done once; the guard's
   plain "rebase" comment folds away once it no longer holds; an update sweeps the open PRs once
   (`watch-prs.py tidy <repo>` from a terminal). Spec: `~/Workspace/pr-watch-tools/specs/stale.md`.
2. **Your edits to a skill survive an update.** The installed skills are links into the app (or the checkout), so
   an edit made through `~/.claude/skills/<name>` changes pr-watch's own copy, and the next update replaced it
   without a word (the maintainer's jira-ticket edit was nearly lost). Now: an update compares the skills with what
   the installed version shipped; edited files are kept in `<state_dir>/skill-edits/<time>/` first, and a note in
   Errors (and one notification) says which, and where. Each SKILL.md says in its first lines that it comes from PR
   Watch and where to change it for good.
3. **Reviews that use less: wait for a quiet PR, choose model and effort.** The maintainer: "is there a way to be
   more conservative on the token usage?" One PR got 3 passes in 10 minutes (a push, a resolved comment, a push).
   Debounce: a background pass starts only once the PR has been quiet for a few minutes (Settings, default 5 min),
   so a burst of events is one pass over all of it; the card says "review in 3 min, after the PR is quiet". And a
   Settings choice of the model and effort background reviews run with (default: as today), with a line on what
   each costs. The daily and size limits stay as they are.
4. **Nothing written into your repos, and a simpler Extras step.** The maintainer: "I noticed the app generates
   .claude folder in each repo, I don't want that ... I don't want the user to accidentally commit .claude", and on
   the setup's Extras: "a lot of text, a lot of options, a lot of responsibility for a first time user". Today "Also
   tell Claude sessions you open here which PRs wait for you" writes a SessionStart hook into each repo's
   `.claude/settings.local.json`, with `.bak-…` copies next to it (5 repos on the maintainer's Mac). Instead: one
   switch, "Show waiting PRs when you start Claude in one of these repos": one hook in `~/.claude/settings.json`
   that finds the repo by its GitHub address and writes nothing in the repo. Extras keeps three switches (review
   skills, that one, Jira); the local folders move to ⚙ Settings (reviews run in pr-watch's own copies), the
   permission rules too. An update removes pr-watch's old hooks and backups from the repos (only its own). Backups go
   to the state folder; pr-watch's own copies exclude `.claude/` from git. Approved mockup: Extras with three switches.
5. **Settings → Repos, one line per repo.** The maintainer: "UX is weird, a lot of fields, toggles don't line up
   with labels, kinda needs an upgrade". Today each repo is four text fields (owner/name cut off, short name, host)
   plus a local folder line, with switches under column headers they do not line up with. Instead: one line per repo,
   its short name in bold and the full owner/name under it (never cut), then "Guard" and "Auto review", each switch
   with its label next to it; a one-line legend says what each does. Short name, host, local folder and "Stop
   watching" sit behind ⋯ on the row. Adding searches your repos like the setup does. Approved mockup: the list.
6. **Settings: the technical fields under Advanced.** The maintainer, on "LaunchAgent name": "why does this say
   <the first repo's name>?" (a name carried over from pr-watch's first, one-repo days). Fields nobody needs day to day
   (LaunchAgent name, State folder, Update from branch) move to a collapsed "Advanced" part at the end of ⚙ Settings,
   each with its one-line why; a name that is not the default says what the default is. Also: "Approval does not
   wait for" goes from ⚙ Settings (the review waits for no check now).
7. **Your team inside the repos step.** The maintainer: "it's weird that I choose repos and then I choose presets,
   after I've already chosen repos". The setup's separate "Your team" step goes; step 2 (You & repos) gets a "Your
   team (optional)" box between the login and the repo list: pick a team, "Use it" ticks its repos (each tagged with
   the team's name) with their switches and fills its hours and interval, with Undo; then you change the list below.
   Every change is still shown before anything is saved (DECISIONS: a preset adds, never removes). ⚙ Settings keeps
   "Apply a team preset…". Approved mockup: the box above "Repos · 3 chosen".
8. **Times in minutes and hours, with presets.** The maintainer: "not very user friendly to make the user calculate
   minutes/hours to seconds in their head". Every time field (Settings' Check every and Update check every, the
   setup's interval, the preset editor's) shows presets like the header's (Manual, 1m, 5m, 15m, 30m, 1h; for updates
   Off, 5m, 30m, 1h, 6h, 1 day) and "or" a number with a min / h unit. A value under its minimum says so in minutes
   ("At least 5 min"). config.json keeps seconds, as today. The setup's "Check every" is named "Check PRs every" and
   moves to the top of Options, away from "Install updates automatically" (the maintainer read it as the update
   check).
9. **Events log and Actions log open in a window, not as a file.** Today they open the file in another app. A Logs
   window instead: Events / Actions tabs, a filter, lines grouped by day with the page's date rule, the repo tag and
   the PR number as a link, holds amber and errors red, newest at the bottom, new lines appear live (Follow new
   lines). In the desktop app it is its own app window (the app opens its own 127.0.0.1 pages in a new window
   instead of the browser); in a browser a popup window. "Show the file in Finder" stays as the second way.
10. **A panel from the menu-bar icon.** The maintainer asked for "a tray app with a view and some controls". Today
    the icon opens a plain menu. Click it: a small panel in the page's theme with the chip's state and time, Check now,
    Pause / Resume, Manual and 1m to 1h, the switches (Stale-main guard, Automatic review, Notifications), then Your
    turn, Reviewing now (step and progress) and Held by the guard, up to 5 rows each ("and 3 more" opens the
    dashboard), each row with its action (Review, Terminal, Unblock) and the PR as a link; a new release with Update;
    at the foot Dashboard, Logs, Errors (with its count), Settings, Quit. The icon keeps its count, greys when paused
    or Manual, and gets a red dot on a critical error. The panel is a page of the local server in the app's popover,
    so it reuses the themes; the plain menu stays on right-click.
11. **A new release arrives within 5 minutes.** The maintainer asked for a push from GitHub; a push needs a public
    address or Apple's push service, so instead: a conditional request (ETag / If-None-Match) to the releases API every
    5 minutes and on wake from sleep. An unchanged answer is a 304: tiny, and it does not count against the API limit.
    A new tag then goes through the normal look (notification once, auto-install when on). The full look's 6 h timer
    and the 30-min retry stay. Works for app installs and checkouts, on the Enterprise host too; tests with the fake gh
    answering 304 and a new tag, on the injectable clock. Also: with auto-update on, **Check for updates** installs a
    release it finds right away (the same safe update); when that is not safe now it says why and leaves the Update button.
12. **Jira team and tickets folder in the setup.** The setup's Jira block also asks for the Jira team (your team's value
    in the Team field, e.g. to tell your team's tickets from others') and the tickets folder (where Claude keeps ticket
    notes, default ~/tickets), each with its one-line why; today only Settings or a team preset set them.
    Also: each repo's optional local folder (Settings and the setup) shows its default when empty, in grey: "a copy
    pr-watch keeps in <state folder>/checkouts/<repo>", where background reviews run without one.
13. **Whose PRs get reviewed: Allow list or Deny list.** One switch in Settings between two modes (the maintainer's
    words: "a whitelist and a blacklist, two switchable modes, for whose PRs to review"): Deny list (default; review
    everyone but these people; empty = everyone, as today) or Allow list (review only these people). A PR left out gets
    no Your turn card, no automatic review, no review notifications, but is not invisible: a collapsed "Not reviewed
    (Deny list): 3" line. The stale-main guard ignores the lists (merge safety, not reviews). Setup page and Settings;
    the watcher, the dashboard and the background sessions read the same rule.
14. **My PRs: a private review of your own PRs.** A separate My PRs view (the maintainer: "a separate review page for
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
15. **A guided tour after the first setup.** The page dims and lights up one element at a time; a small card next to it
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
16. **Uninstall leaves nothing behind, from the UI.** First rule: nothing of pr-watch keeps running (the maintainer's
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
17. **Terminal in the dashboard.** An "Open terminal" button on the reviewing card opens that Claude session in the
    page: xterm.js (vendored, MIT) talks to a PTY on the local server running `tmux attach`. Type into it and answer
    permission prompts there. Safety: localhost only, token required, Origin checked on every terminal request.
18. **Errors, part 3.** Every outside call wrapped (gh, git, launchctl, notifications, files, JSON, tracker, network):
    per-repo isolation, retries with backoff for passing errors only, timeouts, atomic writes, broken state backed up
    and rebuilt. Logs folder button + support bundle. Fault tests (timeouts, 401/403/404/422/500, rate limit, bad JSON,
    broken state, read-only folders, launchctl and notification failures).
19. **Phone-friendly dashboard.** At phone width the header controls, repo tabs and repo switches run off the right
    edge. Wrap them; no sideways scroll.
20. **Spring Boot themes, light and dark.** Two colour themes inspired by the Spring Boot look (its green on a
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
