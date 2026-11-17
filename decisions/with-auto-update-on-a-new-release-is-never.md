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
Why: the maintainer: "I didn't know manual repo check stops the autoupdates" (v1.56.1 was announced in Manual, then
skipped by the automatic update without a word). Then, after closing both channels: "closed channels, still get this
message" (the dialog named them until the next look, 5 min later).
