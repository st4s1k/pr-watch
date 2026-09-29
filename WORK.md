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

The queue runner (`~/Workspace/pr-watch-tools/run-queue.sh`) takes the items, one fresh session each; next: the author's name on every card (item 1).

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

Nothing.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
By use: faster builds, reviews that are right, reviews that run by themselves, errors, teams. The README pictures
are retaken at every release (item 2).

1. **Review now answers at once, and a hold's words follow the push.** The maintainer: "I expect pressing review now
   to do something visually, some feedback, otherwise it seems like the app ignored my input". The press turns the
   button into "Queued ✓" and the card says "Review queued · starts after <the running one>" or "Review starting…"
   at once; a refusal says why at once. Also: a stale-main hold kept its old words after the author's rebase; it is
   replaced by one with the current reason within one check. Spec: `~/Workspace/pr-watch-tools/specs/reviewnow.md`.
2. **"Actions", not "steps", and what the review did, folded under the table.** The maintainer: "what do steps
   mean?", then "I want steps (actions) visualized in a spoiler under the table, for transparency, for the author to
   understand what is being checked". "Step" stays for the six stages; the count says "done, 14 actions"; under the
   table a folded "What the review did (38 actions)" lists them per step (files read, searches, tests run, the
   ticket), repo-relative, never a finding or pr-watch's bookkeeping. The latest pass's finished status stays shown (dismissed, not folded, so it no longer blocks); older passes' fold away. Spec: `~/Workspace/pr-watch-tools/specs/actions.md`.
3. **Bring the kept skill edits into the repo.** An update kept two edited skills (pr-review, simple-message) in the
   state folder and installed the new version over them, so the edits stopped working. They go into the repo, made
   neutral, so every install has them. Spec: `~/Workspace/pr-watch-tools/specs/keptedits.md`.
4. **No writes into the app: the App Management pop-ups stop.** macOS said "PR Watch (or tmux) was prevented from
   modifying apps on your Mac": Python tried to save compiled files next to pr-watch's scripts inside the app when
   the watcher or a background review ran them. Every script now tells Python not to, and the watcher and review
   sessions carry the same setting. Spec: `~/Workspace/pr-watch-tools/specs/bytecode.md`.
5. **The author's name on every card.** The maintainer: "need author's name in the UI as well". Each card's title
   line ends with the author's GitHub display name (the login when there is none, the login on hover); Recent and
   the menu-bar panel the same. Spec: `~/Workspace/pr-watch-tools/specs/author.md`.
6. **Jira team and tickets folder in the setup.** The setup's Jira block also asks for the Jira team (your team's value
   in the Team field, e.g. to tell your team's tickets from others') and the tickets folder (where Claude keeps ticket
   notes, default ~/tickets), each with its one-line why; today only Settings or a team preset set them.
   Also: each repo's optional local folder (Settings and the setup) shows its default when empty, in grey: "a copy
   pr-watch keeps in <state folder>/checkouts/<repo>", where background reviews run without one.
7. **Review now on several cards at once.** The maintainer: "I had multiple YOUR TURN and I couldn't press both
   review now until one is reviewing now". A press only puts the PR in line and answers at once; no page-wide lock;
   each card says its place ("2nd in line"). Spec: `~/Workspace/pr-watch-tools/specs/reviewmany.md`.
8. **The reviewing card follows the review live.** The maintainer: "UI was out of date showing your turn, and not
   showing same steps in sync with github lock progress". A started background review is "Reviewing now" at once,
   and its step and detail come from the same local status the GitHub lock is made from, refreshed every 3 s.
   Spec: `~/Workspace/pr-watch-tools/specs/livecard.md`.
9. **A review pass does its bookkeeping in two commands.** The maintainer: "bookkeeping takes a lot of actions, I
   wonder why". About 20 of a pass's actions were pr-watch scaffolding (5 settings lookups, claim, lock, status,
   notes, mark, release, fold). `start-pass` and `end-pass` do each phase in one call: fewer model turns, cheaper and
   faster reviews. Spec: `~/Workspace/pr-watch-tools/specs/passcmds.md`.
10. **Phone-friendly dashboard.** At phone width the header controls, repo tabs and repo switches run off the right
    edge. Wrap them; no sideways scroll.
11. **A new release arrives within 5 minutes.** The maintainer asked for a push from GitHub; a push needs a public
    address or Apple's push service, so instead: a conditional request (ETag / If-None-Match) to the releases API every
    5 minutes and on wake from sleep. An unchanged answer is a 304: tiny, and it does not count against the API limit.
    A new tag then goes through the normal look (notification once, auto-install when on). The full look's 6 h timer
    and the 30-min retry stay. Works for app installs and checkouts, on the Enterprise host too; tests with the fake gh
    answering 304 and a new tag, on the injectable clock. Also: with auto-update on, **Check for updates** installs a
    release it finds right away (the same safe update); when that is not safe now it says why and leaves the Update button.
12. **Spring Boot themes, light and dark.** Two colour themes inspired by the Spring Boot look (its green on a
    light page and on a dark one). Inspiration only, not a copy: take the palette from spring.io when built and tune
    it with the contrast checks. They go under "Colour themes" in the picker and into `docs/themes.png`. Names to
    settle when built: the brand name, or a neutral one as with Ocean Breeze.
13. **Skill edits stay active.** The maintainer: "other sessions can edit skills, pay attention to that in the
    process". The installed skills become a writable copy outside the app (today a link into it, so every edit is
    lost at the next update, or blocked by macOS); an update merges the edits with the new release, and a real
    conflict keeps yours, puts the new one next to it and says so. Spec: `~/Workspace/pr-watch-tools/specs/skillsync.md`.
14. **Events log and Actions log open in a window, not as a file.** Today they open the file in another app. A Logs
    window instead: Events / Actions tabs, a filter, lines grouped by day with the page's date rule, the repo tag and
    the PR number as a link, holds amber and errors red, newest at the bottom, new lines appear live (Follow new
    lines). In the desktop app it is its own app window (the app opens its own 127.0.0.1 pages in a new window
    instead of the browser); in a browser a popup window. "Show the file in Finder" stays as the second way.
15. **Terminal in the dashboard.** An "Open terminal" button on the reviewing card opens that Claude session in the
    page: xterm.js (vendored, MIT) talks to a PTY on the local server running `tmux attach`. Type into it and answer
    permission prompts there. Safety: localhost only, token required, Origin checked on every terminal request.
16. **A panel from the menu-bar icon.** The maintainer asked for "a tray app with a view and some controls". Today
    the icon opens a plain menu. Click it: a small panel in the page's theme with the chip's state and time, Check now,
    Pause / Resume, Manual and 1m to 1h, the switches (Stale-main guard, Automatic review, Notifications), then Your
    turn, Reviewing now (step and progress) and Held by the guard, up to 5 rows each ("and 3 more" opens the
    dashboard), each row with its action (Review, Terminal, Unblock) and the PR as a link; a new release with Update;
    at the foot Dashboard, Logs, Errors (with its count), Settings, Quit. The icon keeps its count, greys when paused
    or Manual, and gets a red dot on a critical error. The panel is a page of the local server in the app's popover,
    so it reuses the themes; the plain menu stays on right-click.
17. **Whose PRs get reviewed: Allow list or Deny list.** One switch in Settings between two modes (the maintainer's
    words: "a whitelist and a blacklist, two switchable modes, for whose PRs to review"): Deny list (default; review
    everyone but these people; empty = everyone, as today) or Allow list (review only these people). A PR left out gets
    no Your turn card, no automatic review, no review notifications, but is not invisible: a collapsed "Not reviewed
    (Deny list): 3" line. The stale-main guard ignores the lists (merge safety, not reviews). Setup page and Settings;
    the watcher, the dashboard and the background sessions read the same rule.
18. **A guided tour after the first setup.** The page dims and lights up one element at a time; a small card next to it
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
19. **Uninstall leaves nothing behind, from the UI.** First rule: nothing of pr-watch keeps running (the maintainer's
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
20. **Errors, part 3.** Every outside call wrapped (gh, git, launchctl, notifications, files, JSON, tracker, network):
    per-repo isolation, retries with backoff for passing errors only, timeouts, atomic writes, broken state backed up
    and rebuilt. Logs folder button + support bundle. Fault tests (timeouts, 401/403/404/422/500, rate limit, bad JSON,
    broken state, read-only folders, launchctl and notification failures).
21. **My PRs: a private review of your own PRs.** A separate My PRs view (the maintainer: "a separate review page for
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
