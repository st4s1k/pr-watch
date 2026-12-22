---
name: releases-follow-the-lanes-a-bug-fix-bumps-the
date: 2026-10-26
section: how-we-build
state: in force
---

# Releases follow the lanes: a bug fix bumps the patch number, a feature the minor; test fixes and dev tools get no release of their own.

The bugs queue is the patch version, the features queue the minor. Test fixes and dev tools
(`dev/`, `tests/`) get no CHANGELOG line, never cut a release by themselves, and go out with the next real release.
The tests queue just fixes tests until then, and nothing of it shows in the update card. The hourly cut skips when no
file the app ships has changed since the last tag (`bin/updates/releasefiles.py` has the app's paths).
Why: What's new for v1.259.14 showed only internal queue changes. The maintainer noted not everything belongs in user release notes. They asked for bugs to bump patch, features to bump minor, and tests to keep fixing quietly. On 2026-10-26, they chose the lane rule and cut check option.
Then (2026-11-09 19:41) a release waits for the bugs queued at the last release, not for newer ones. At each
release PR Watch notes the bugs queued then. The next release waits until those are done, and then the note moves
to everything queued at that moment. A release mark sits on the first Bugs row that is not in the release. That row
and all under it wait, as the pause mark marks the row where the pause starts. When the usage gate holds the
builds, a release goes out anyway 3 hours after the last one. Why: the maintainer, 19:15, wanted releases to wait
for the bugs already queued, but not for new bugs. At 19:41 the maintainer said yes to all three questions. The mark
moves by itself, a release goes out after 3 hours, and features wait as below. Both marks mark a row, not a line.
Then (2026-11-13 03:42) a release waits for the refactor items queued at the last release too, with their own
mark. Why: the maintainer, 03:42, wanted the release to wait for the refactor queue the same as for bugs.
Then (2026-11-09 19:45) when the usage gate holds the builds for more than 3 hours, the release goes out at once.
Why: the maintainer noted waiting longer than 3 hours for usage limits made no sense.
The 3 hours after the last release stays too, for short holds one after another, as the maintainer approved at 20:01.
Then (2026-11-15 15:03). A feature on main starts the release, and bugs, docs and refactor changes ride with it. With
no feature, one patch release goes out once the oldest unreleased fix is 24 h old, with one suite run for the batch.
`prw-dev run release` by hand still starts it at once. Why: the maintainer noted releases happen on features with waiting bugs, docs, and refactorings batched into one test sweep and one release. Batching by time since the first fix is bors-ng's and GitHub's merge queue
pattern with nobody pressing. Topic cron-settings, picked at 15:03.
Then (2026-11-16 13:17). A feature is on main when its last part is. A part before the last starts no release. It
waits like a fix and goes out with the next release, which may be another change's. Parts still reach main one by
one, each with its own check. Why: the maintainer, 12:59, asked to build all parts, test them and release them
together. One branch per item would hold every part on one late clash, so the last part starts the release. "ok" at
13:16 to both picks. Topic fold-one-release. Built by part 2 of tools item "Cron settings".
Then (2026-11-30 12:43). A release no longer waits for the refactor items. Why: on 2026-11-30, the maintainer decided refactoring should not block releases.
A bug held by a pause you made does not hold the release either. That is the whole Bugs lane when it is paused, or the bugs from its pause mark down. The usage gate's wait is no such pause, and its 3-hour rules stay. Why: on 2026-11-30, the maintainer noted a manual pause on a queue should not block releases, treating the release as cut up to the pause.
Then (2026-12-22): a release waits for the listed bugs for 12 hours after the last release at most. Under the usage gate the 3 hours stay. Why: small releases at a steady pace are wanted, and a night that queues many bugs would hold the next release for days. Each listed bug was in the last release already, so going out with it takes nothing from anyone. The price, accepted: a known bug may stay one release longer. A red suite still holds a release, however old the last one is.
