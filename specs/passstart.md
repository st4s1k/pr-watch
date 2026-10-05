# A pass starts only if its switches still say so at that moment

The maintainer: "why did autoreview start in auth?" (2026-09-30). auth's Auto review was switched off at 14:43:29Z
(settings.log); a watcher check that had read config.json before that logged "auth PR 208 ... new replies or reviews
from riley-scott · review: auto" at 14:43:47Z, and the pass started at 14:44:16Z.

Fix:
- The start step (background.py: before it starts any pass, queued event or Review now) reads config.json again
  and checks, at that moment: automatic review on (global), the repo's Auto review, the working hours, Pause /
  Shut down, and (once it exists) the repo-and-author rules' review level. Any of them off → the pass does not
  start; the PR leaves the line with one actions.log line ("not started: Auto review is off for auth since 17:43").
  Review now pressed by you still starts with the repo's Auto review off (you asked for it), as today.
- The watcher's event line reads the repo's switch when it writes the line (not only at the check's start), so
  "review: auto" is not written for a repo switched off during the check.
- Switching a repo's Auto review off (or the global switch) also drops that repo's PRs from the line at once
  (not a running pass: its card keeps Stop).
- Tests (fake gh, injectable clock): config changed between the check's read and the start → no pass, one line;
  the global switch off → none; Review now with the repo off → starts; turning the switch off empties the line.

## Also: settings.log says who changed a setting
2026-09-30: auth's Auto review and Guard were switched off at 14:43:29/31Z, on again at 14:58:03/06Z (13 s before the
v1.22.0 auto-update's line), a pass ran at 15:02, and off again at 15:06:42/43Z. settings.log only says "config
changed: repos.auth.auto_review", so nobody can tell whether a click, the menu-bar panel, a Settings save, a preset,
pr-watch-ctl or the update wrote it. Each settings.log line now names its source and the old → new value
("repos.auth.auto_review: false → true (dashboard: Repos switch)", "(update v1.22.0: config migration)"), and a test
asserts an update never changes a switch the user set.
