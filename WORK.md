# Work tracking

The one place to pick up pr-watch development in a new session. It holds only the work in progress and the queue.
Why things are the way they are: `DECISIONS.md`. What shipped: `CHANGELOG.md` and `git log`.

## Resume here

1. Work from a Claude session opened in this folder (`cd ~/Workspace/pr-watch && claude`), never from a session in a
   service repo.
2. `git fetch && git log --oneline -5 origin/main` and `git worktree list`: a build in progress lives in the worktree
   `../pr-watch-dev` on a branch named after the item.
3. Read `DECISIONS.md`, then **In progress** below, then take the first item of **Queue**.
4. This checkout is the running app. Change it only by pushing to `main` and pressing Update in the dashboard (or
   `bin/update.py`). The one exception: edit this file here and push it at once.

## In progress

Nothing. Take the first item of the queue.

**Live install state:** automatic review is off since Friday 2026-09-25 evening (weekend). The maintainer turns it back
on from the dashboard. The watcher and the stale-main guard keep running.

## Waiting for the maintainer

- The stale-main guard never holds a PR on top of the reviewer's own open change request and never releases a hold
  from under it. Built and shipped; needs his yes, or it comes out.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
The two themes first (the maintainer's call), then by use: faster builds, reviews that are right, reviews that
run by themselves, errors, teams. The README pictures come at the very end: every UI item above changes them.

1. **Ocean Breeze theme.** A fourth theme, light and blue (the maintainer's words: "ocean breeze, or docker blue, or
   nextcloud blue"), next to Cosmic Purple, which is dark. Starting palette, tune it with the contrast checks:
   - header band: a blue gradient `#0082C9` → `#1D63ED`, white text on it;
   - page: very light blue `#EEF6FB` fading to sea foam `#E6F4F1`; cards white with a `#D3E6F2` border;
   - text navy `#0B2540`, muted `#4A6379`; buttons and links blue `#0082C9` / `#0369A1`; highlight teal `#0EA5A4`;
   - status colours green, amber, red tuned to pass contrast on white and on the light blue.
   Picker order: Auto, Light, Dark, Ocean Breeze, Cosmic Purple (Auto still follows the OS between Light and Dark).
   Page tests cover it like the other themes. Readable everywhere: cards, pills, dialogs, setup page, focus rings.
2. **Vintage theme.** A fifth theme: cozy, warm, "like gruvbox, rusted" (the maintainer's words). Neither dark nor
   light: a mid tone, like an old paper notebook under a lamp. Palette from the gruvbox family (MIT): page tan
   `#d5c4a1`, cards parchment `#ebdbb2`, borders `#bdae93`, text dark brown `#3c3836`, muted `#665c54`; accents rust
   `#af3a03` / `#d65d0e` (buttons, highlights), links `#076678`; status olive green `#79740e`, mustard `#b57614`,
   brick red `#9d0006`. Soft, low-glare, no bright white anywhere. Tune with the contrast checks. Picker order: Auto,
   Light, Dark, Ocean Breeze, Cosmic Purple, Vintage. Page tests cover it. Readable everywhere.
3. **Fast tests.** `tests/run.sh` runs 155 tests one at a time: about 6.5 minutes. Run the test files side by side across
   the CPU cores (keep one temp HOME per test). Keep `tests/run.sh <module>` for one file.
4. **Two header fixes.** (1) "Watched by session X" stays after that session stopped: show "nobody is watching (last
   seen HH:MM)" once the owner's heartbeat is older than 3 min. (2) "OK · 2 min ago · checking…" is confusing while a
   check runs: show "checking now" alone during a check, and "OK · N s ago" (from the last finished check) otherwise.
5. **Reference repos at their latest main.** The review reads the reference repos (`reference_repos`: an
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
6. **Resolved threads.** A thread of yours that someone else resolved since the last mark is a change that needs a
   pass (GraphQL `reviewThreads`: `isResolved`, `resolvedBy`). Card reason "<author> resolved your comment on
   <path>". Fake-gh GraphQL fixtures.
7. **Releases: the updater follows tags.** The update check looks for the newest release tag (`vX.Y.Z`) on the upstream,
   not the branch head. "Update available" only for a newer tag; Update fast-forwards to that tag (refused as today on
   local changes or divergence). The dialog shows that release's CHANGELOG section (sections become
   `## vX.Y.Z · YYYY-MM-DD`). The badge shows the version, not a commit. `bin/release.sh vX.Y.Z` checks tests pass, the
   changelog has the section and the tree is clean, then tags and runs `gh release create` with the section as notes.
   First release `v1.0.0` = `main` once this item is in.
8. **Company-neutral skills.** The review skill names one company's CI job and uses three examples from its code (a
   Spring Boot bump, a "ledger" client, a `common-core` filter). Make the not-waited check a config key
   (`approval_skip_checks`, list of check/job names, default empty) read by the skill and the dashboard; rewrite the
   examples as neutral ones with the same lesson; add these words to the company-string check in `tests/run.sh`.
9. **Automatic-review working hours.** `auto_review.hours = {from: "08:00", to: "19:00"}` (local time, default
   08:00–19:00, windows across midnight work). Outside: "notify only (outside 08:00–19:00)". The stale-main guard runs
   24/7. Next to the switch on the dashboard: two time pickers and "active now" / "paused until 08:00". Settings +
   setup page; `session-start.sh` prints it. Fake-clock tests.
10. **Background review sessions.** While automatic review is on, the watcher starts Claude by itself for each PR that
    needs a review, one at a time, in that repo's folder, with the pr-review skill and the claim/release steps. It is an
    interactive `claude "<review prompt>"` inside tmux (session `pr-watch-<repo>-<pr>`), so it survives a dashboard
    restart and `tmux attach` also works. It stays open 30 min after the pass for questions, then closes. Respects the
    on/off switch and the working hours. Needs: a fixed allowed-tools list (gh, git, reading files), a time limit per
    pass, tmux as a dependency (setup check + Fix button). "Reviewing now" card shows it with Stop and Close. Tested
    with a fake `claude` in the sandbox. Replaces the hand-opened session with the Monitor and the per-repo session
    hook.
11. **Terminal in the dashboard.** An "Open terminal" button on the reviewing card opens that Claude session in the
    page: xterm.js (vendored, MIT) talks to a PTY on the local server running `tmux attach`. Type into it and answer
    permission prompts there. Safety: localhost only, token required, Origin checked on every terminal request.
12. **Errors, part 1.** One error model (`report(source, severity, message, detail, fix_hint, link)`), `errors.log`
    (JSON lines, rotated, deduplicated with count + first/last seen); dashboard Errors panel (severity, count, times,
    fix hint, link, filters, acknowledge, copy details).
13. **Errors, part 2.** Error notifications, OS + UI: first time, "still failing" after N min, "recovered"; critical
    always notifies. Health self-check (watcher alive, last good cycle per repo, gh login per host, disk writable,
    config valid, update state). Activity panel: everything done under the user's name (posted, dismissed, updated,
    config changed, unblocked), linked.
14. **Errors, part 3.** Every outside call wrapped (gh, git, launchctl, notifications, files, JSON, tracker, network):
    per-repo isolation, retries with backoff for passing errors only, timeouts, atomic writes, broken state backed up
    and rebuilt. Logs folder button + support bundle. Fault tests (timeouts, 401/403/404/422/500, rate limit, bad JSON,
    broken state, read-only folders, launchctl and notification failures).
15. **Team presets, part 1.** A preset = title + repos (guard / automatic-review flags) + optional hours and interval.
    Built-ins in `presets/default-presets.json` (exempt from the company-string check), one per team of the
    maintainer's org, each repo with its ownership evidence (CODEOWNERS, the ticket tracker's team field). Setup step
    "Choose your team"; Apply shows a diff first.
16. **Team presets, part 2.** Manager in Settings: edit, duplicate, delete (built-ins too, hidden locally), create
    (blank or from the current config), restore built-ins.
17. **Phone-friendly dashboard.** At phone width the header controls, repo tabs and repo switches run off the right
    edge. Wrap them; no sideways scroll.
18. **README pictures.** Two commits:
    - `docs/themes.png`: five diagonal slices (Light, Ocean Breeze, Dark, Cosmic Purple, Vintage), each labelled, no
      lines between them (already true for the three slices today: Light is the whole back picture, the others are cut
      over it). Make the picture wider if the slices get too thin to read. Rebuild it.
    - Every other README picture in the Dark theme: `dashboard-all`, `setup-wizard`, `dashboard-settings`,
      `dashboard-tab`, `dashboard-update` (`?theme=dark`). Today they are taken by hand; add `docs/make-screenshots.sh`
      (same sandbox and Chrome flags as `make-theme-preview.sh`) that takes all five, so they can be redone after any
      UI change. `themes.png` keeps all the themes.

## Later (parked, not in the queue)

- **Public copy on the maintainer's public GitHub.** A separate public repository with no mention of internal
  projects, hosts, orgs or teams. Not now. When done: publish from a filtered export (never this repo's history),
  check it with the company-string check, and ask the maintainer what the public copy ships in place of
  `presets/default-presets.json`. The presets in this repo stay exactly as they are.

## Rules for building

- Build in a worktree on a branch, directly in a session opened here. No build workflow from a service-repo session.
- One feature per commit, pushed to `main` as soon as its tests pass; a queue item with several features becomes
  several commits. When a few features are on `main`, cut a release (tag + notes from CHANGELOG). Keep each job to
  minutes, not hours.
- Full `tests/run.sh` once before each push; between commits run only the files you touched (`tests/run.sh test_x`).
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
