---
name: an-update-waits-only-when-it-changes-what-a
date: 2026-10-03
section: product
state: in force
---

# An update waits only when it changes what a running job uses.

Job files are `bin/`, `skills/`, `launchd/`
(`bin/updates/releasefiles.py`, one list, a test holds every tracked file to one group); the rest is the app's. App
files only: it installs at once, also while reviews run. Job files while a job runs are the other case. A job is a
pass, a private review, a conflict pass, a recheck or a review run by hand. In that case the automatic update and
Check for updates wait and say why. **Update** asks first. The choices are finish (the default, where the jobs end on
the old version, kept in `<state_dir>/app-old/<version>/`) or stop (as Stop on the card). Each background session
calls pr-watch's scripts through a link of its own, `<state_dir>/jobs/<session id>/`, which the update points at the
kept copy. That is the simpler of the spec's two ways, because no prompt or list changes after a session starts. A
review run by hand calls the installed files. Its row says it goes on with the new ones.
Why: the maintainer: "if the update is affecting the background job, show update button, if it is desktop app
improvement only, and the app can pick up the jobs again and display their status/progress, then it's ok to restart",
then "unclear what will happen if I press update during that edge case".
