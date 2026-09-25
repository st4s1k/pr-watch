# Work tracking

The one place to pick up work on pr-watch in any session. Update it when an item starts, ships or changes.

## Resume here

1. `git fetch && git log --oneline -5 origin/main` — what shipped last (also `CHANGELOG.md`).
2. `git worktree list` and `git branch -a` — a round in progress lives in a worktree `../pr-watch-dev`
   on a branch named after the round.
3. Read **Now** below, then continue with the first item of **Queue** that is not done.
4. The running app is this checkout: change it only by pushing to `main` and pressing Update in the
   dashboard (or `bin/update.py`). Never edit files here by hand while it runs.

## Now

- **UX round 1 — shipped** (`f56e4f5`, 2026-09-25): safety fixes, dashboard UX, setup page, "Stale-main guard"
  rename, automatic updates, test harness. One rule added during the round waits for the maintainer's yes: the
  guard never holds a PR on top of the reviewer's own open finding and never releases a hold from under it.
- **One session per review pass — shipped** (branch `one-session`, 2026-09-25): claim file before the lock,
  one watch owner with a heartbeat, claimer and owner on the dashboard, fake-clock tests.
- **Next:** queue item 2 (check presets + coffee + Recent).
- **Added to the queue:** the dashboard fits phone screens (header controls, repo tabs and repo switches run off
  the right edge at phone width today) — a small round after item 2.

## Queue (fastest first, one small round each)

Each round: build in a worktree → independent testers → fix → ship (rebase, push, update the live copy via the
updater) → short report. ~5 items max, well under an hour.

1. **One session per review pass — shipped 2026-09-25.** Two sessions once reviewed the same PR 20 s apart. Fix all four causes:
   - claim file: `watch-prs.py claim|release <repo> <pr> <head> <session>` — atomic, TTL 2 h, taken before the
     lock is posted; others skip the event; stale claims are taken over;
   - one watch owner: `session-start.sh` tells a session to arm the Monitor (`watch-events.sh`) only when nobody
     watches; an open session waits in the background (`watch-events.sh --wait`) and takes over 3 min after
     the owner's heartbeat stops; the dashboard shows the owner;
   - keep the skill's "live lock or finished record?" check as a second guard;
   - tests with two simulated sessions: exactly one claims and locks; handover; expired claim taken over.
2. **Check presets + coffee + Recent + themes.**
   - header buttons 1m · 5m · 15m · 30m · 1h (current highlighted); rewrite + reload the LaunchAgent; toast;
   - "☕ Buy me a coffee" in the header, the wizard's last step and the README footer; dialog with the
     maintainer's payment details and a Copy button, read only from the tracked `support.json` (hidden if the
     file is missing); `support.json` is the one exception to the personal-string check;
   - Recent: 5 entries per page with pagination (newest first, Previous / Next + page numbers, keeps the page on
     refresh);
   - themes: **Light, Dark, Cosmic Purple**, plus **Auto** (follows the OS between Light and Dark; the default). A theme
     picker in the header and in Settings, remembered in the browser (storage wrapped in try/catch). Cosmic Purple: deep
     space background with a soft violet/indigo gradient and a faint CSS-only starfield, violet and magenta accents, a
     cyan highlight, light lavender text; status colours tuned for it (green, amber, rose) with enough contrast. All three
     themes readable everywhere (cards, pills, dialogs, setup page, focus rings).
   - README hero image `docs/themes.png`: one picture of the same dashboard view cut into **three diagonal slices** —
     Light | Dark | Cosmic Purple — each slice labelled, clean diagonal seams (the classic theme-preview style). Built by a
     committed script (`docs/make-theme-preview.sh`: three headless-Chrome shots of the fixture dashboard, composed with
     an HTML page using CSS `clip-path` polygons and shot again — no image libraries), so it can be regenerated.
2a. **Releases: the updater follows tags.** The update check looks for the newest release tag (semver `vX.Y.Z`) on the
   upstream instead of the branch head; "Update available" appears only for a newer tag; Update fast-forwards to that
   tag (refused as today on local changes or divergence); the dialog shows that release's CHANGELOG section (sections
   become `## vX.Y.Z · YYYY-MM-DD`); the dashboard badge shows the version, not a commit. Releasing = tag the commit +
   `gh release create vX.Y.Z` with the section as notes (a `bin/release.sh` helper that checks tests pass, the
   changelog has the section, and the tree is clean). First release `v1.0.0` = main once item 2 is in.
2b. **Company-neutral skills.** The review skill still names one company's CI job ("do not wait for `CI / Deploy`, the
   `test` job") and uses three examples from that company's code (a Spring Boot bump, a "ledger" client, a
   `common-core` filter). Make the non-waited check a config key (`approval_skip_checks`, a list of check/job names,
   default empty) read by the skill and the dashboard, and rewrite the examples as neutral ones with the same lesson.
   Add these words to the personal/company-string check.
   Also two header fixes seen live: (1) "Watched by session X" stays after that session stopped — show "nobody is
   watching (last seen HH:MM)" once the owner's heartbeat is older than 3 min; (2) "OK · 2 min ago · checking…" is
   confusing while a ~45 s check runs — show "checking now" alone during a check and "OK · N s ago" (from the last
   finished check) otherwise.
3. **Resolved threads.** A reviewer thread that someone else resolved since the last mark is a change that
   needs a pass (GraphQL `reviewThreads`: `isResolved`, `resolvedBy`); card reason "<author> resolved your
   comment on <path>". Fake-gh GraphQL fixtures.
4. **Automatic-review working hours.** `auto_review.hours = {from: "08:00", to: "19:00"}` (local time,
   default 08:00–19:00; windows across midnight work). Outside: "notify only (outside 08:00–19:00)"; the
   stale-main guard keeps running 24/7. Top of the dashboard next to the switch: two time pickers and
   "active now" / "paused until 08:00". Settings + wizard; `session-start.sh` prints it. Fake-clock tests.
5. **Team presets, part 1.** A preset = title + repos (guard / automatic-review flags) + optional hours and
   interval. Built-ins ship in the tracked data file `presets/default-presets.json` (exempt from the
   company-string check), one per team of the maintainer's org, each repo with its ownership evidence
   (CODEOWNERS, the ticket tracker's team field). Wizard step "Choose your team"; Apply shows a diff first.
6. **Team presets, part 2.** Manager in Settings: edit, duplicate, delete (built-ins too, hidden locally),
   create (blank or from the current config), restore built-ins.
7. **Observability, part 1.** One error model (`report(source, severity, message, detail, fix_hint, link)`),
   `errors.log` (JSON lines, rotated, deduplicated with count + first/last seen); dashboard Errors panel
   (severity, count, times, fix hint, link, filters, acknowledge, copy details).
8. **Observability, part 2.** Error notifications, OS + UI: first occurrence, "still failing" after N min,
   "recovered"; critical always notifies. Health self-check (watcher alive, last good cycle per repo, gh auth
   per host, disk writable, config valid, update state). Activity panel: everything done under the user's
   name (posted, dismissed, updated, config changed, unblocked), linked.
9. **Observability, part 3.** Every external call wrapped (gh, git, launchctl, notifications, files, JSON,
   tracker, network): per-repo isolation, retries with backoff for transient errors only, timeouts, atomic
   writes, corrupt state backed up and rebuilt. Logs folder button + support bundle. Fault-injection tests
   (timeouts, 401/403/404/422/500, rate limit, malformed JSON, broken state, read-only dirs, launchctl and
   notification failures).

## Later (parked, not in the queue)

- **Public copy on the maintainer's public GitHub.** A separate public repository with no mention of internal
  projects, hosts, orgs or teams. Not now. When it is done: publish from a filtered export (never this repo's
  history), check it with the company-string check, and ask the maintainer what the public copy ships in place of
  `presets/default-presets.json`. The presets in this repo stay exactly as they are — do not change them for this.

## Rules for build rounds

- Work in a worktree on a branch; tests only with the fake gh (`tests/fake-gh`) in temporary HOMEs; nothing
  may reach real GitHub or the real LaunchAgent.
- Time-based features are tested with an injectable clock — no long sleeps.
- Headless Chrome runs with `--use-mock-keychain --password-store=basic` and its own `--user-data-dir`
  (otherwise macOS asks for a keychain on the user's screen).
- **One feature per commit, delivered incrementally; releases are tags.** Build, test and push each feature to
  `main` on its own (a short job, minutes not hours); a queue item with several features becomes several commits.
  When a few features are on `main`, cut a release (tag + release notes from the CHANGELOG); installs update per
  release, not per commit. Why: a batch holds every finished feature back until the slowest passes, and long
  workflows block everything ("one feature per commit, deliver the commits incrementally and then make a tag/release").
- One fixer per area when areas touch different files; one fixer when they share files.
- No personal or company strings in tracked files, except `support.json` and `presets/default-presets.json`.
- Commit messages plain; no tool attribution.
- An orchestrated build agent must not be messaged directly (that starts a second copy that edits the same
  files); add scope by appending to the round's spec instead.

## Decisions (short log)

- The review advises; only the stale-main guard and the short "reviewing" lock may block a merge.
- Authors can overrule any finding by resolving its thread; a resolved thread is never raised again.
- Approval does not wait for the deploy/test job (a red one blocks the merge anyway), but does wait for the
  other checks; never approve over a standing stale-main hold.
- Squashing is never an ask.
- Ship in small rounds (a 20-item round took over 3 hours).
