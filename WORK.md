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
   the build workflow for one queue item (build, one reviewer (Opus), fix), `ship.py` (an item's docs at push time),
   `shoot.py` (screenshots), `usage.py` (Claude usage in % of the 5-hour window and of the week), and `specs/` (the
   written-up specs of queued items).
6. **Usage:** a hook runs `usage.py --gate 15` before every build here: a build waits while the week's use is more
   than 15 points ahead of the calendar. Each shipped build says what it cost. Start a new session every 2 or 3 queue
   items (a long session rereads a big context at every reply); before ending one, **In progress** says exactly
   where things are.

## In progress

Move-out: the health chip and the interval menu become a component.

**Live install state:** automatic review is on, in the background (08:00–23:00); the watcher runs as
`local.pr-watch` (renamed 2026-09-28 from a name left from its first days); the app installs releases by itself.

## Waiting for the maintainer

Nothing.

## Queue (in order)

One feature per commit, pushed to `main` as soon as its tests pass.
Order: size ascending (S, M, L, XL), then importance descending: bug (wrong things done on GitHub or to PRs) >
behaviour (what runs by itself) > feature > docs > polish (and what the maintainer called not important). Each
item says its size and kind after its title; a new item goes in by the same rule.



1. **A new PR of yours is queued the moment the dashboard sees it, never shown as waiting for Review now.** *(S · bug)*
   The maintainer, on billing #72: "the app saw my review, and there was a review now button, so why didn't it
   autoreview? why do I have to do it manually?". It did review it by itself, 2.5 min after the PR opened: the page
   reads GitHub every 20 s and showed the card "not reviewed" with Review now, while the watcher's check (every
   1 min, from the end of the last one, each taking about 1 min) had not seen it yet; nothing said a review would
   come. Fix: the dashboard's read hands a PR of yours that needs a private review (new, pushed, edited) to the same
   decision the watcher uses (background.pushed_mine, once per head, the same switches, limits and wait), so it is
   queued at once and starts when a slot is free; the watcher's later sight of it is a no-op. A card the decision
   will queue but has not yet says "Private review starts by itself" (no Review now while that is true). Tests: a
   new own PR read by the dashboard is queued before any watcher check, exactly once when the watcher then sees it;
   with automatic review off the card keeps Review now.
2. **A channel never leaves a side waiting on nobody: leaving and closing are said in it and acknowledged.** *(S · bug)*
   The maintainer: "I opened a session from UI and it exit for some reason, now my billing session is waiting for
   an answer and I'm not sure anyone on the other end listens", "and without an answer as well", then "I think it
   might be an open channel skill problem, when closing a channel a notification should be written into the
   channel, and acknowledge by the listeners". billing #72: the review's session joined channel billing-72 at
   15:50; at 16:10 your push of afeac1b started a new private review, and background.start() kills "an older window
   of this PR, still open for questions" (`if server_of(name): kill(name)`) without asking channel.holds(), so the
   joined session ended without a word (its last message 16:09); the card still said the review had joined; the billing session's 16:23 message
   got no answer. Fix, three parts.
   (1) The open-channel skill: a session that leaves (its user ends it, or says "leave the channel") appends
   `<this> → all: leave` first; "close the channel" appends `<this> → all: close`, as now. Every listener that reads
   a leave or a close appends one line `<this> → <from>: ack` before it stops its watch; the closer waits up to 30 s
   for an ack from each participant, then deletes the file and tells its user who did not ack.
   (2) pr-watch's review side: while a channel is open, a new private review of that PR runs in a window of its own
   and leaves the joined session alone; when it ends, its open findings go into the channel as one review → <side>
   message. If the joined session ends anyway (killed, crashed, its window closed), pr-watch appends the leave line
   for it ("review → all: leave · its session ended; Open channel on the card brings it back") and the card says so,
   never "joined".
   (3) No answer: a message to the review side with no answer after 5 min gets one line in the channel, "No answer
   from review since 16:23: <why>", and the card shows it.
   Tests: the skill's close and leave steps write the lines and the ack (text checks on SKILL.md as the other skill
   tests do); a pass on a PR with an open channel keeps the joined session and posts its findings into the channel;
   a joined session that dies gets the leave line and the card shows it; an unanswered message gets the line after
   5 min (injectable clock).
3. **My PRs gets its own Auto review switch, next to Auto-rebase.** *(S · feature)* The maintainer: "need an autoreview
   toggle near auto rebase for my prs". A switch "Auto review" next to the My PRs title, beside Auto-rebase, and a row
   "Auto-review my PRs" in the menu-bar panel next to "Auto-rebase my PRs" (`auto_review.mine.on`, on unless off, so
   today's behaviour stays). Off: no private review starts by itself (a new PR, a push, an edit of the title or
   description); the ones queued leave the queue at once, a running one goes on; Review now on a My PRs card still
   runs. The global Automatic review switch still stops all automatic review, yours too. The start step reads it
   just before a private review starts, as it does the repo switches; each flip is a settings.log line. Settings →
   Reviews shows it; DECISIONS: "Your own PRs get a private review" says "with automatic review on and My PRs' Auto
   review on"; the tour and docs (My PRs, the panel) follow. Tests: off, a new own PR and a push queue nothing and
   the queued one leaves; Review now still runs; on again, the next push is reviewed.
4. **Move-out: the health chip and the interval menu become a component.** *(S · polish)* No visible change. ui/chip/, out of index.html's "header" and "the interval". Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (2).
5. **Move-out: Recent becomes a component.** *(S · polish)* No visible change. ui/recent/: the timeline and its pages. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (6).
6. **Move-out: the grey cover becomes a component.** *(S · polish)* No visible change. ui/cover/: why the cards are grey. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (7).
7. **Move-out: toasts and dialogs become components.** *(S · polish)* No visible change. ui/toast/ and ui/dialog/; ask() keeps its name. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (8).
8. **Move-out: the terminal sheet becomes a component.** *(S · polish)* No visible change. ui/terminal/; xterm.js still loads only when a terminal opens. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (9).
9. **Move-out: the Settings sheet's frame becomes a component.** *(S · polish)* No visible change. ui/settings/: the sheet, sidebar, search and Save bar. Parent of the Settings sections. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (11).
10. **Move-out: Updates and What's new become a component.** *(S · polish)* No visible change. ui/updates/. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (13).
11. **Move-out: the Errors sheet becomes a component.** *(S · polish)* No visible change. ui/errors/, with the Health lines. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (14).
12. **Move-out: the tour becomes a component.** *(S · polish)* No visible change. ui/tour/: TOUR and its walker. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (15).
13. **Move-out: bin/clock.py, the one place that reads the time.** *(S · polish)* No visible change. Out of prwatch.py: now, parse_stamp, clock, the day and span words; the ages in server.py go through it. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (17).
14. **Move-out: bin/health.py.** *(S · polish)* No visible change. Out of prwatch.py's and server.py's health sections. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (20).
15. **Conditional GitHub reads: an unchanged answer is a 304.** *(M · behaviour)* The rest of "Push, not poll" (the maintainer: "performance is important, quick updates, callbacks, no heavy libraries and bloat"): the watcher's and the dashboard's REST reads of GitHub (a PR's reviews, the repo, main's head) send If-None-Match with the ETag of the last answer, through prwatch.gh (the one place that starts gh), kept per address in the state folder; a 304 reuses the kept answer and is not counted against the API limit. GraphQL has no ETag: unchanged. The fake gh learns ETags. Spec: `~/Workspace/pr-watch-tools/specs/pushnotpoll.md` (the ETag bullet).
16. **Move-out: dashboard/setup_api.py.** *(S · polish)* No visible change. Out of server.py's "setup wizard". Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (24).
17. **Auto-rebase has one switch, not one per repo.** *(S · polish)* The maintainer, after v1.64.0: "no need for
    autorebase per repo", "just my prs autorebase that's it, cause I can rebase only my prs, at least I have the right
    only for that" (it never touched others' PRs; a switch per repo read as if it might). Take out each repo's Auto-rebase switch (Repos next to Auto review, Settings → Repos & rules,
    `repos[].auto_rebase`): the switch next to the My PRs title (and the panel's "Auto-rebase my PRs" row) alone turns
    it on or off for every repo; a `repos[].auto_rebase` an earlier version wrote is ignored and dropped on Save, and
    bin/switches.py keeps only what the other switches still need. Rebase now and Rebase all behind stay. DECISIONS:
    replace "Each repo has its own Auto-rebase switch" with this rule and the maintainer's words; the tour, the docs
    (Repos, Settings → Repos & rules, My PRs) and their pictures follow. Tests: no Auto-rebase switch in Repos or in
    Settings; a config with `repos[].auto_rebase.on: false` is rebased when the global switch is on, and the key is
    gone after a Save.
18. **Move-out: bin/reopen.py.** *(S · polish)* No visible change. Out of background.py: a closed session, opened again. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (27).
19. **Logs: one sheet on the dashboard, Events and Activity.** *(M · polish)* The maintainer: "events log needs a design
    overhaul btw, it shouldn't be a separate window, inconsistent with other logs", then "I like the log events view for
    now". The Logs window goes; one sheet like Errors with tabs Events and Activity (the Actions tab was the same log as
    Activity); Errors stays apart; no focus ring on sheet titles. Look: `~/Workspace/pr-watch-tools/specs/logs-accepted-events.png`.
    Spec: `~/Workspace/pr-watch-tools/specs/logsheet.md`.
20. **Settings: Uninstall at the foot, clear Check and Undo.** *(M · polish)* The maintainer: "last three colored text buttons can
    be on the left bottom where the tabs are, at the most bottom just a big button with background Uninstall ... a
    confirmation dialog explaining what will happen, and a delimiter". The bottom bar keeps status, Check GitHub access (was a bare "Check") and Undo; the
    sidebar ends with Take the tour, Re-run setup, a line, then a red Uninstall button that asks first and says what it
    does; Undo last save lists only what it changes (old → new) and asks with a red button. Spec:
    `~/Workspace/pr-watch-tools/specs/settingsfoot.md`.

21. **Notifications in the header, Automatic review on the Repos heading, the picker in the control bar.** *(M · polish)* The maintainer: "move
    notifications to the button in the header, and move auto review to the repos title aligned with other autoreview
    buttons". Notifications becomes a bell button next to ⚙ (slashed when off); the Automatic review switch sits on the
    Repos heading in the same column and words as each repo's Auto review. The interval picker moves into the control bar (with delimiters); the status stays in the header. Also the seven pieces from the dropped status pill (after hours, Manual, shut down, the picker's menu, the area names).
    Look:
    `~/Workspace/pr-watch-tools/specs/switches-accepted.png`. Spec: `~/Workspace/pr-watch-tools/specs/switchesmove.md`.

22. **Move-out: the PR cards become a component.** *(M · polish)* No visible change. ui/card/, out of index.html's "cards" (~210 lines), with the lock box and the checks' pills. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (3).
23. **Move-out: the My PRs cards become a component.** *(M · polish)* No visible change. ui/mycard/, out of index.html's "My PRs" (~300 lines). Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (4).
24. **Move-out: the review queue becomes a component.** *(M · polish)* No visible change. ui/queue/: the queue, your own order (drag, Move up / down) and the workers ring. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (5).
25. **Move-out: the menu-bar panel becomes a component.** *(M · polish)* No visible change. ui/panel/: /panel's tiles, rows and questions. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (10).
26. **Move-out: the Settings sections become components.** *(M · polish)* No visible change. ui/settings-<section>/, after the Settings frame: fields from RULES, repos and rules, team presets, phone. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (12).
27. **Move-out: bin/github.py, the one place that starts gh.** *(M · polish)* No visible change. Out of prwatch.py: gh_env, gh_run, gh, gh_text, gh_login, gh_path and what a review of ours is; review-status.py and update.py call it. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (16).
28. **Move-out: bin/errors.py.** *(M · polish)* No visible change. Out of prwatch.py: report(), the records, and announcing them. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (18).
29. **Move-out: bin/schedule.py.** *(M · polish)* No visible change. Out of prwatch.py: the watcher's schedule, the old Pause, shut down, the working hours. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (19).
30. **Move-out: dashboard/cards.py.** *(M · polish)* No visible change. Out of server.py's "what each card says" (~640 lines), in two modules. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (21).
31. **Move-out: dashboard/presets.py.** *(M · polish)* No visible change. Out of server.py's two team-preset sections. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (22).
32. **Move-out: dashboard/settings_api.py.** *(M · polish)* No visible change. Out of server.py: Settings' validate, save and undo, and the interval presets. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (23).
33. **Move-out: bin/queue.py.** *(M · polish)* No visible change. Out of background.py: the queue and Review now (order, Go first, your own order). Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (25).
34. **Move-out: bin/session.py and bin/tmux.py.** *(M · polish)* No visible change. Out of background.py: one session, Stop and Close; the tmux calls apart. Spec: `~/Workspace/pr-watch-tools/specs/moveout.md` (26).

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
