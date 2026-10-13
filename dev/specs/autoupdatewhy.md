# An automatic update that does not install says why, and tries again at the next look

The maintainer (2026-10-03, 03:08): in Manual, an Update button and "Update available: v1.56.1" came, he pressed Check
for updates to install it: "manual should only stop checks, aren't update checks a separate job? ... I didn't know
manual repo check stops the autoupdates". Facts: by design Manual does not stop updates (decision "Pause and Manual
stop the PR checks, never updates"; pr-watchd runs step 3 alone every 5 min in Manual). The watcher found v1.56.1 at
00:04:06Z and announced it (events.log), but its `update.py auto` did not install and left nothing behind: autoTried
stayed v1.56.0, no actions.log line, no Errors record; no review ran then. `auto()` returns "none" (local_state
error, "not behind" while the release's DMG is not there yet, …) or "deferred" without writing anything, and
check_for_update then announces "Update available" as if auto-update were off.

Build:
- Every outcome of `update.py auto` other than "updated" is written: one actions.log line ("auto-update of v1.56.1 not
  now: <why>") the first time per release and reason, and update.json `autoWait: {release, why, at}`; the dashboard's
  Update button hover and the What's new / update dialog say it ("Not installed by itself: <why> · next try 03:09").
- A release that is listed but not installable yet (its DMG and .sha256 missing or being replaced) is not announced as
  "Update available" at all: the look waits for both files (the decision "An app install sees a release only once both
  files are there"), so no Update button appears for it until it can install.
- With auto-update on, "Update available" is never notified for a release the auto path will try again; only a
  refusal (local changes, diverged) or auto-update off announces it.
- Each 5-min look (also in Manual and after hours) retries a waiting automatic update; a running review defers it to
  the next look, as today.
- Docs and settings help: "Manual stops the PR checks only: updates still look every 5 min and install by themselves
  when auto-update is on."
- Tests: auto with a release whose DMG is missing → no announcement, no Update button, a waiting line; the same once
  the files are there → installs at the next look; a deferred (review running) → written once, retried; in Manual the
  5-min start installs.
