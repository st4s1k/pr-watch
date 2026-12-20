---
name: with-auto-update-on-a-new-release-is-never
date: 2026-10-03
section: product
state: in force
---

# With auto-update on, a new release is never announced as "Update available"; one that waits says why.

The
automatic update sends the one notification (updated, or refused and why). One that cannot install now (a review runs,
a download that failed its checks) says why on Update's tooltip and dialog with its next try. It writes one
actions.log line per release and reason. It is tried again at the next check (within 5 min, also in Manual and after
hours). A release whose DMG went after the look is no update until a look finds it whole.
One that waits for jobs names the jobs that run at that moment, never the list kept when it began. It is tried again
the moment one of them ends (a pass's end, Stop, a session gone). With none left, Update says "Nothing runs now:
installing" and installs.
Why: the maintainer noted that manual checks quietly skipped auto-updates (v1.56.1 appeared in Manual then got skipped without notice). Also, after closing both channels, the dialog kept naming them for 5 minutes until the next refresh.
