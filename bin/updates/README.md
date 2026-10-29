# updates

A look for a new release, and its install: the Update button, Check for updates and the automatic update, for a git
checkout (a fast-forward to the release's tag) and for the desktop app (its DMG, checked, swapped in). Also what a
release changes and the running jobs it waits for, and this copy's version and release notes, and What's new. Moved
in from the top (the items "Move-out: updates into a plugin" and "Move-out: updates, the rest"). One job per module:

- `checkout.py`: a checkout's upstream branch, its release tags, the version of a commit, its changelog, the release
  cut (`bin/release.sh`), its own changes.
- `notes.py`: the text of CHANGELOG.md: its sections, and the cut of "## Unreleased" into a release.
- `releases.py`: the release list on GitHub, the quick look whether it changed, and Beta updates (which releases an
  update may take).
- `appreleases.py`: the desktop app's version, where its releases are, and its look on the release list.
- `state.py`: `update.json`, when the next look is due, an update's line in `actions.log`.
- `look.py`: what is known here, the full look and the quick one, their records in the Errors panel, the status a
  page reads.
- `releasefiles.py`: what a release changes, job files or the app's.
- `prwbinary.py`: `bin/prw` (rust/prw) in a checkout: built with cargo, else the release's prebuilt, its SHA-256 checked.
- `jobwords.py`: the running jobs in words, and a wait with the jobs that run now.
- `hold.py`: whether a release may install now (ask, wait, finish, stop), the automatic update's wait, Check for
  updates with auto-update on.
- `apply.py`: Update's one safe path; `appinstall.py`: the desktop app's download, checks and swap; `swap.py`: the
  swap between two watcher checks and the re-apply after it; `editedskills.py`: a checkout's edited skill files kept.
- `auto.py`: the automatic update, and its next try when a job it waited for ends.
- `whatsnew.py`: What's new, `GET /api/whatsnew`: every release since the one it last showed, one release, Earlier
  releases a page at a time; and the release it last showed.
- `top.py`: `Top`, what an update needs of the rest of PR Watch that the host does not give.

DECISIONS.md: "An update waits only when it changes what a running job uses", "An update swaps the code only between
two watcher checks", "With auto-update on, a new release is never announced as "Update available"; one that waits
says why", "Beta updates: …", "The update check runs when the dashboard starts and then every 6 hours", "Manual stops
the PR checks, never updates", "After an update, What's new opens by itself, once, with every release since the one it
last showed".

## What it takes

- From the host (`core/host.py`): the `routes` point (What's new's address), `report` and `recovered` (the Errors
  panel: a failed look, a refused or unfinished update, a checkout's skill edits replaced, a broken `update.json`),
  `notify` by the rule every part keeps (a checkout's skill edits replaced).
- From core: `core.installed` (this copy's folder and the app it sits in), `core.runlocks` (an update's lock, and the
  check's while it swaps), `core.files` (`update.json` written whole; a broken one kept aside, `read_own`; the retry's
  lock), `core.github` (the release list, the quick look's head, a remote's address, a release's download),
  `core.commands` (codesign), `core.clock`, `core.log`.
- From the top, as an argument: `Top` (`top.py`; the app's is `bin/updatetop.py`, a test gives its own), each part
  the top's until its owner moves out:

| Part | What it gives | Whose today |
|---|---|---|
| `off(config)` | shut down: nothing tries an update | prwatch |
| `after_hours(config)` | the automatic update sends no notification at night | prwatch (settings) |
| `next_look(config)` | seconds to the watcher's next try of a waiting update | prwatch (the watcher) |
| `running_jobs(config)`, `stop_jobs`, `keep_for_jobs` | the jobs that run now, Update's stop, the version kept for them | `bin/jobfiles.py` (the reviews) |
| `job_ended(config)` | a wait just written: a job it names that ended meanwhile tries again now | `bin/jobwait.py` |
| `network_failure`, `network_recovered` | a look that cannot reach its host: the network's one record | prwatch |
| `steps_may_work(state_dir)` | an update installed: the sessions' refused steps may be on the lists now | `bin/refusals.py` |
| `after_update(state_dir, result, running)` | swapped: the dashboard restarts on the new code | `bin/updaterestart.py` |
| `notify(config, text, …)` | the automatic update's one notification, also with Notifications off | prwatch |
| `whats_new_seen(state_dir)` | the release What's new last showed, as the page kept it (`ui.json`) | `dashboard/looks.py` (the host's: it stays) |

## What it gives

It hooks one point, `routes`: `GET /api/whatsnew` (`?since=`, `?at=` or `?before=`: `{ok, entries, more}`, What's
new's sections). The top calls the rest of its api. Each name is typed. A function that needs the host takes it
first; one that needs the top's parts takes `Top` second.

| Name | What it gives | Who calls it |
|---|---|---|
| `status(host, top, config)` | what is known now: the version, the newest release an update may take, the wait, the mark of an update that installs | `dashboard/server.py`, `bin/update.py status`/`summary`, `bin/updatestep.py` |
| `check(host, top, config, write, seen)` | the full look: fetch, `update.json`, its records | `bin/update.py check`, `bin/updatestep.py`, the dashboard's look at its start |
| `quick_check(host, top, config, write)` | the quick look: one conditional request; changed: the full look | `bin/update.py quick-check`, `bin/updatestep.py` |
| `due(host, config)`, `read_state`, `remember` | the full look due; `update.json` as last written, fields of it changed | `bin/updatestep.py`, `bin/setup.py` (Health), `bin/jobwait.py` |
| `look_now(host, top, config, broken)` | Check for updates: a look now, and with auto-update on whether it installs at once | `dashboard/server.py` |
| `apply(host, top, config, how, jobs)` | Update: the newest release installed on the one safe path | `dashboard/server.py`, `bin/update.py apply` |
| `auto(host, top, config)`, `retry` | the automatic update, and its next try when a job ends | `bin/update.py auto`, `bin/jobwait.py retry` |
| `installing_now(config)` | an update holds its lock | `dashboard/server.py` (no restart mid-update) |
| `running()` | what this copy runs: the commit, or the app's version | `bin/codeswap.py`, `dashboard/server.py` |
| `job_named(job)` | a running job in a sentence | `bin/jobwait.py` |
| `unfinished(steps)`, `RELOAD_FAILED` | the watcher not loaded again after a re-apply, and its step | `bin/update.py`, `bin/reapply.py` |
| `version(commit)`, `changelog(commit)`, `release_key`, `RELEASE` | a checkout's version and changelog, a release's numbers | `bin/build-app.sh`, `bin/update.py changelog` |
| `cut_release(release, write)` | the release cut, and why not | `bin/update.py cut` (`bin/release.sh`) |
| `skill_names(commit)`, `differs(old, new, *paths)` | the skills of a commit; whether paths changed between two | `bin/reapply.py`, `bin/update.py reapply` |
| `fetched_ref(config)` | the upstream ref (`origin/main`) once fetched; RuntimeError when there is none | `bin/setup.py` (Update from branch) |
| `app_version()`, `app_upstream()`, `own_changelog()` | the desktop app's version, where its releases are, its CHANGELOG.md | `bin/setup.py` |
| `upstream_of(url)` | a git remote's host and owner/repo | `bin/update.py place` (`bin/release.sh`, `bin/build-app.sh`) |
| `get_prw(repo_dir)` | `bin/prw` made current (a line saying what was done; RuntimeError with why) | `bin/update.py prw` (`install.sh`) |
| `last_seen(top, state_dir)` | the release What's new last showed: the page's, else the one the last update in `actions.log` came from | `dashboard/server.py` (`/api/status`'s `whatsNewSeen`) |
| `register(host)` | its address on the `routes` point | `bin/prwatch.py` (`FEATURES`) |
| `Top` | what the top's parts must be | `bin/updatetop.py`, `tests/test_updatetop.py` |

## The files it owns

- `<state_dir>/update.json`: the last look (the version, the newest release, the releases or a checkout's marks,
  `checkedAt`, `error`), the automatic update's `autoTried`, `autoRetry`, `autoResult`, `autoWait`, `notified`, what
  the app's download changes (`touches`) and the mark of an update that swaps the code now (`installing`: written
  right before the swap, never while it downloads, checks or waits for running jobs; the page's "Updating to vX").
- `<state_dir>/.release-etag`: the release list's ETag at the last quick look.
- `<state_dir>/.update.lock` (an update installs), `.fetch.lock` (one fetch at a time), `.jobwait.lock` (one next try
  at a time); `.pr-watchd.lock` is the watcher's, held while the code swaps.
- `<state_dir>/skill-edits/<time>/`: a checkout's own skill files you edited, kept before an update replaced them.
- `<state_dir>/.update-*/`: an app update's download, while it installs; one an update left (stopped half way) goes at the next update.

It writes one line per update, wait and refusal in `<state_dir>/actions.log` ("<time> pr-watch updated v1.0.0 ->
v1.1.0 …": `whatsnew.py` finds the release an update came from in it, when the page kept none).

## Its tests

`tests/` in this folder, on the test kit with a test's `Top` (`tests/fixtures.py`), plain functions or a temporary
git repo: seconds, no install, no Chrome; What's new on given sections: `test_whatsnew.py`. `test_api.py` checks the
contract: the names above, each typed, and pyright finds no fault in the modules (`tests/typecheck.py`, on this Mac
only). The top's parts keep their tests:
`tests/test_updatetop.py` (the app's `Top`), `tests/test_jobfiles.py`, `tests/test_jobwait.py`; a real update against
a local remote, the app's DMG, the watcher's step, What's new in a real checkout and the dashboard:
`tests/test_update.py`, `tests/test_app.py`.

## Still at the top, and why

- `bin/update.py`: the command line, run by its path (`bin/release.sh`, `bin/build-app.sh`, `bin/pr-watch-ctl.sh`,
  the watcher, an older install's update in flight): its path and its command line stay.
- `bin/reapply.py`: what install.sh would change, applied again by the new code (the LaunchAgent, the Desktop app of
  a checkout, the installed skills, the repos' folders): the app shell's, on launchd and the setup.
- `bin/skillsync.py`: the installed skills' sync, called by Install (`bin/setup.py`) and the re-apply alike, on four
  more modules of the skills (`skillfiles`, `skilltaken`, `skillclash`, `channelsgone`); it moves with them.
- `bin/jobfiles.py` (the jobs that run, Update's stop, the sessions' links) and `bin/jobwait.py` (a job's end tries the
  waiting update; its `retry` command line): the review sessions call them, and they read the sessions; they reach
  the feature as `Top`'s parts until the reviews' move-out.
- `bin/updatestep.py`: the watcher's step 3, wired with the watcher's notify, log, marks and code-swap guard; it
  moves with the watcher.
