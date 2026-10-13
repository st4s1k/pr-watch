# An update waits only when it changes what a running job uses

The maintainer (2026-10-03): "if the update is affecting the background job, show update button, if it is desktop
app improvement only, and the app can pick up the jobs again and display their status/progress, then it's ok to
restart". Today `update.py auto` defers every automatic install while any review status loop runs (review_running()),
whatever the release changes; a running review calls the scripts inside the app bundle
(`/Applications/PR Watch.app/Contents/Resources/pr-watch/bin/watch-prs.py` start-pass / end-pass, review-status.py,
the skills), so swapping those under it is the real risk; the app and the dashboard pages are not.

Build:
- Before the swap, compare the downloaded release's tree with the installed one (file hashes, after the SHA-256 and
  signature checks): **job files** are what a running job executes or reads: bin/ (watch-prs.py, review-status.py,
  background.py, pr-watchd.py, prwatch.py, the helpers they import), skills/, the hooks passed to sessions, the
  LaunchAgent plist; **app files** are the rest (the app binary, dashboard/, docs/, presets of the look). Keep the list
  as one constant with a test that every tracked file is in exactly one group.
- **App files only changed:** install at once (as today), also while reviews run: the app restarts, the dashboard
  reads the running sessions again from their own files (status, steps.json, tmux on pr-watch's server, the claim)
  and shows each card's step, progress and timer as before; nothing running is stopped. The restart note stays
  ("Updating to vX · the app restarts by itself to finish").
- **Job files changed and a job runs** (a review pass, a private review, a conflict pass, an auto-rebase, an open
  channel's session): no automatic install; the header's **Update** button shows, its hover: "Changes the review
  machinery; installs by itself when <api #212> ends, or press Update to install now (the running review finishes on
  the old version's files)". Pressing it installs at once without touching the running jobs: the old version's job
  files stay in a kept copy until those jobs end (`<state_dir>/app-old/<version>/`), and the running sessions keep
  calling that copy (their prompts and hook name the bundle path: a link the update repoints to the kept copy while
  they run, or the sessions get the kept path when they start: pick the simpler, say which).
- **Job files changed, nothing runs:** install at once, as today.
- When the jobs end, a waiting automatic update installs at the next 5-min look (with item "An automatic update that
  does not install says why").
- Tests: app-only change with a review running → installs, the review untouched, the card shows its step after the
  restart; job change with a review running → not installed, Update shown with the PR named; Update pressed → installs,
  the running review finishes on the kept copy and its end-pass succeeds; nothing running → installs.

**Check for updates follows the same rule** (the maintainer: "check for updates should not auto update in that case,
if it stops running jobs, it should inform the user why"). The decision "With auto-update on, Check for updates installs
what it finds at once" gets this exception: when the release changes job files and a job runs, Check for updates does
not install. It answers in its own result line, at once: "v1.57.0 found · not installed now: it changes the review
machinery and api #212 is being reviewed · it installs when that ends, or press Update" (each running job named), and
the Update button shows with the same hover. App-only releases still install at once from Check for updates. DECISIONS.md:
that decision gets the exception, with the maintainer's words. Test: Check for updates with a job-file release and a
running review → no install, the result line names the review and why; with an app-only release → installs.

**What Update does in that case is said before it does it** (the maintainer: "unclear what will happen if I press update
during that edge case"). Update pressed while a job runs and the release changes job files opens a confirmation in the
Shut down dialog's technical layout (labels muted in one column, no prose):
```
Update to v1.57.0?
Changes:  review machinery (bin/, skills/) · app          (the groups the release changes)
Running:  api #212 · step 4/6 Find                        (one line per running job)
◉ finish on v1.56.1   the update installs now; the review ends on the old files, kept until then
○ stop                the review stops, its lock comes off; Review now starts it again on v1.57.0
[Cancel] [Update]
```
"finish" is checked; Cancel focused; Update the primary button. No job running, or an app-only release: no dialog,
Update installs as today. The panel's Update asks the same in its own rows. Tests: the dialog's rows; "finish" keeps the
review on the kept copy to its end-pass; "stop" stops it as Stop on the card, then installs.
