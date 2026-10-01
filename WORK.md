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

Next: Quit stops everything; opening the app starts it again.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

Nothing.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **Quit stops everything; opening the app starts it again.** *(S · behaviour)* The maintainer: "quit is dangerous, it
   should shut down everything on quit". Quit = Shut down, then quit (asks first while a review runs); opening the app
   powers it on again unless you had shut it down yourself; an update's relaunch is untouched. Spec:
   `~/Workspace/pr-watch-tools/specs/quitstops.md`.
2. **Your new PRs get a private review by themselves.** *(S · behaviour)* The maintainer: "why are my PRs not being
   reviewed?" (three never had a private review: only a PR reviewed once was reviewed again after a push). With automatic
   review on, every PR of yours gets one, behind the others' and after you stop pushing. Spec:
   `~/Workspace/pr-watch-tools/specs/mineauto.md`.
3. **The review timer never dies silently.** *(S · behaviour)* From the error audit: one hung tmux call killed the timer, and
   in Manual, Pause or after hours nothing started it again, so a hung pass ran past its limit. Each beat reports and goes
   on; the health check restarts a missing timer. Spec: `~/Workspace/pr-watch-tools/specs/keeptime.md`.
4. **Error records close when the problem is fixed; a failed watcher reload is critical.** *(S · behaviour)* From the error
   audit: a record closed only on its exact last message (a red dot that never went), and a refused reload after an
   update counted as success. Spec: `~/Workspace/pr-watch-tools/specs/records.md`.
5. **The menu-bar icon says paused and shut down.** *(S · feature)* The maintainer: "when it is powered off or paused I want an
   appropriate icon in the menu bar, with an indicator in the corner of the main icon". Paused: dimmed glyph, an amber
   pause badge bottom right; shut down: dimmed, a red power badge; a critical error keeps its red dot. Look:
   specs/panel-accepted.png row 7. Spec: `~/Workspace/pr-watch-tools/specs/menubaricon.md`.
6. **My PRs: room to breathe, a colour per state, every card folds.** *(S · feature)* The maintainer: "myprs are too
   crammed, it's blending everything together color-wise as well", then on the mockup: "Queued and I want all of them
   to be collapsible". A colour and a state word per card, the ones that need you first and open, the rest folded to one
   line, more space. Look picked: `~/Workspace/pr-watch-tools/specs/mineairy-accepted.png` (columns 2 and 3). Spec:
   `~/Workspace/pr-watch-tools/specs/mineairy.md`.
7. **open-channel ships with pr-watch.** *(S · feature)* The maintainer: "if it will be a part of this app it should be a
   part of the repo". The skill moves into `skills/` and installs like the others (your edits kept), with no company
   names; its registry and the channels without a ticket live in pr-watch's folder. Spec:
   `~/Workspace/pr-watch-tools/specs/channels.md`.
8. **The working hours move into the check menu.** *(S · feature)* The maintainer: "all those toggles in one row is a bit
   confusing and when I toggle off working hours it just says "always"", "not immediately clear which toggle is which",
   then picked C. The hours' switch and times leave the controls row for the chip's "every 1m ▾" menu, with the inside
   and outside intervals; the row keeps two named switches with a line between them. Look picked:
   `~/Workspace/pr-watch-tools/specs/hours-accepted.png` (C). Spec: `~/Workspace/pr-watch-tools/specs/hourschip.md`.
9. **The tour walks through Settings too.** *(S · docs)* The maintainer: "the walkthrough guide needs to do the same" (cover
   the settings). From the ⚙ stop the tour opens Settings and stops at each section, its key field lit, then Search and
   the Save bar; it saves nothing. Spec: `~/Workspace/pr-watch-tools/specs/toursettings.md`.
10. **Power and Pause are icon buttons; Quit is red.** *(S · polish)* The maintainer: "red to shut down, green to power on, and it
    should be a button not just an icon", "quit should be red", "in the app itself, no need for the text on the shutdown
    button". The header's power button loses its words; red while running, green while shut down; Pause shows pause / play icons ("you can use play/pause icons on check pause"); the
    panel's Quit is red. Spec: `~/Workspace/pr-watch-tools/specs/powericon.md`.
11. **The support bundle has the app's dashboard log; the app says why it could not start.** *(S · polish)* From the error
    audit: the bundle missed the app's dashboard log, a crashing page request died in its thread, Open at Login and the
    release step failed silently. Spec: `~/Workspace/pr-watch-tools/specs/bundle.md`.
12. **"Queued", not "in line".** *(S · polish)* The maintainer: "in line should be queued". Every user-facing "in line" for a
    waiting review says "queued" ("Queued · 2nd", "Nothing queued", the panel tile), and the Review line panel becomes
    "Review queue". Spec: `~/Workspace/pr-watch-tools/specs/queuedword.md`.
13. **The menu-bar panel, compact.** *(M · feature)* The maintainer: "this is too big for a tray app and layout is not smartly
    utilized", then picked a mockup: "we like the status cards from C I want them in A", "I also like native menu stuff".
    300 px, 12 px text: power at the left and a green "Check now" at the right,
    four count tiles (your turn, reviewing, queued, my PRs) that pick the list, one-line PR rows with their actions on hover, errors inside
    the panel, then native-menu rows
    (Pause checks, Automatic review, Notifications switches; Dashboard, Logs, Errors, Settings, a red Quit). Look: specs/panel-accepted.png (all states).
    Spec: `~/Workspace/pr-watch-tools/specs/panelcompact.md`.
14. **Drag the review queue into any order.** *(M · feature)* The maintainer: "I want to be able to drag items in the review
    line and reorder them as I wish". Queued rows drag (and Move up / down for the keyboard); your order decides which
    pass starts next; new PRs go after the ones you placed; Reset to automatic order. Spec:
    `~/Workspace/pr-watch-tools/specs/reorder.md`.
15. **Docs: every Settings section explained, with its picture.** *(M · docs)* The maintainer: "docs need to cover settings
    as well ... configuration can have subdirectories for each tab in configuration with a screenshot and explanation".
    docs/configuration/<section>/README.md per Settings section: its picture, every field (what it gives first, then key,
    default, rule from RULES); pictures retaken at each release. Spec: `~/Workspace/pr-watch-tools/specs/configdocs.md`.
16. **Docs: every part of the dashboard explained, with its picture.** *(M · docs)* The maintainer: "everything needs to be
    documented and explained with screenshots, well structured docs ... walkthrough is one thing, good documentation is
    another". docs/using/<part>/README.md per part (header, cards, My PRs, review line, Errors, logs, panel, phone,
    themes, updates, tour), each with its pictures, retaken at each release. Spec: `~/Workspace/pr-watch-tools/specs/usingdocs.md`.
17. **Reviews at once: choose how many run side by side, per line.** *(L · feature)* The maintainer: "I want to manage
    queues as well, just like horizontal scaling with pods, I want to choose how many agents work at the same time for
    given jobs, like PR reviews and My PRs". Two lines, PR reviews and My PRs, each 1 to 4 sessions at once (default 1),
    set on the Review line panel and in Settings; each pass in its own worktree. Spec:
    `~/Workspace/pr-watch-tools/specs/pools.md`.

18. **My PRs rebase themselves when main moves.** *(L · feature)* The maintainer (from another session): "need a job that will
    monitor main changes, fetch periodically, and if main moved, rebase open PRs", "I think it should be a part of that
    app instead". A switch in the controls row and the panel, and per repo, off by default, and Rebase now per PR or for all behind: a PR of mine behind main is rebased in its own worktree, checked, pushed with
    lease and commented; conflicts, a failed check, foreign or unpushed commits skip in red with the prompt. Changes the
    "prompts only" decision. Spec: `~/Workspace/pr-watch-tools/specs/autorebase.md`.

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
