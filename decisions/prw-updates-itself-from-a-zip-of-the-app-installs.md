---
name: prw-updates-itself-from-a-zip-of-the-app-installs
date: 2026-10-31
section: how-we-build
state: in force
---

# prw updates itself from a zip of the app, installs at once also while sessions work, and merges the skills with git (2026-10-31).

The release check reads `gh api repos/<owner>/<name>/releases` with gh's login (the repos are private). A release is
an update once a `*.zip` of the app and its `<name>.zip.sha256` are attached. The old app's DMG is not read. It needs
`hdiutil`, which only the Mac has. A zip unpacks the same everywhere, and a test can build one. Update downloads both
with `gh release download`, checks the SHA-256, and unpacks the zip beside the app. It verifies the signature on macOS
(`codesign --verify --deep --strict`, by the same team when this app has a Developer ID) and compares the VERSION
inside. Then it swaps the two folders between two checks (it waits up to 5 minutes for a running check, else changes
nothing). After that the skills merge, the old app goes and one line is written in actions.log. A git checkout
fast-forwards to the newest wanted tag; local changes or local commits that are not in the tag refuse it. A failed
step changes nothing and goes to Errors with what to do. Was: every release changes the `prw` that sessions call, so
a session that starts or works is a job an update waits for. Update asks first (`ask`). The automatic update waits
(`wait`, said in `autoWait`). Or Update installs while the sessions go on with the new prw (`finish`) or ends them
first (`stop`) (replaced on 2026-11-05, see Then). This replaces "An update waits only when it changes what a
running job uses" at the switch (no job files, no kept copy of the old one).
The automatic update tries a release once. A try that may pass by itself (a download, a check of the archive) comes
again after 30 minutes. `prw serve` takes a turn every minute (the look when `update_check_interval` is due and at
its start, then the automatic update between checks). The notification stays quiet outside the working hours. The
installed skills merge with `git merge-file` against `skills-base/`. A file you did not touch takes the release's
text. One both changed on different lines is merged. One both changed on the same lines keeps yours active, with the
release's next to it as `<file>.new`. It is said once per file and release in Errors. Not ported: the 5-minute quick
look with the release list's ETag and the kept copy of the old files for running jobs. Also not ported: a checkout's
edited skill files.
Open: the release tooling must attach the zip and its `.sha256` (a tools item at the switch).
Why: item rust-first-run-settings-and-install, part 7 ("the app must bring its own next release"; spec "What differs
per system", the updater), with the maintainer's "No releases, bigger items" and "One end-to-end test each".
Then (2026-11-05): the automatic update and Update now both install at once, as `finish` did, also while sessions
start or work. The sessions go on and call the new `prw`. The ask, the wait for sessions, `autoWait`'s job list,
`stop` and the `--jobs` flag go. Kept: the wait of up to 5 minutes for a running check, and the refusals for local
changes and own commits. A session keeps its commands because the new version still understands them. A test
(`crates/prw/tests/testsuite/sessions.rs`, block `session_surface`, its fixture `shapes/session_surface.txt`) holds
every word and flag `prw guard words <kind>` lists. It also holds every `prw` form the shipped prompts and skills
name. It fails a release that removes or renames one. Taking one away is a conscious edit of the fixture. Why: the
maintainer, 2026-11-05: "why do running sessions prevent app update? can't the app pick up sessions after update?
don't sessions run in another process?", then the quiz pick "A: update anyway (Recommended)".
Then (2026-11-05): the skill merge never skips a skill silently. A skill the release renamed (the table `RENAMED` in
`skills.rs`, now ticket-workflow to prw-ticket-workflow) carries its base along. `skills-base/<old>` becomes
`skills-base/<new>` when the release ships the new name and not the old, then the usual three-way merge runs. A skill
with an installed copy and no base is kept as yours, counted in "kept as yours" and named in actions.log. Why:
v1.293.0 renamed the folder; the base stayed under the old name, so two updates merged nothing and said
"0 kept as yours". `prw update skills` runs the same step on its own (the update that carries a fix still merges with
the old code). A `~/.claude/skills/ticket-workflow` of your own is never touched.
