---
name: bugs-have-their-own-queue-and-their-own-runner-and
date: 2026-10-06
section: how-we-build
state: in force
---

# Bugs have their own queue and their own runner, and run before features.

WORK.md's "Bugs (in order)" holds every
item tagged bug. These are the maintainer's bug reports and the errors triage's defects. The tests job's failures no
longer are, because they have their own queue, below. A second runner works it beside the feature runner, in its own
folders, and the two take turns to push and release. An empty Bugs list waits for the next bug.
Was: Bugs have their own list and their own runner.
Why: on 2026-10-06, the maintainer wanted a separate queue for bugs matching the separate runner. They picked a second runner over one runner taking bugs first. Features never wait for bug
fixes. Builders run no tests, so two builds at once are light on the Mac. Usage burns faster, and the gate still holds
both.
Then (2026-10-26) bugs come before features. While the Bugs queue (origin/queue `bugs/`) has an item, the feature
runner starts no item and no build session, and ships and releases nothing. It waits and says why once ("waits: 8
bugs queued"), and goes on by itself when Bugs is empty. The bug, tests and tools runners go on as before; bug fixes
still release. This reverses "features never wait for bug fixes". Why: on 2026-10-26, the maintainer stated bugs outrank new features and stopped features and releases until the bug queue is empty. Asked whether the tinted Stages button (a8e95ff) in its last tests could still ship, they let it finish. The rule applied from then on.
Then (2026-11-09 19:41) the feature runner waits only for the bugs above the release mark, not for bugs queued
after it. Why: the maintainer said yes at 19:41, since new bugs kept the feature lane shut (topic bug-freeze-line).
