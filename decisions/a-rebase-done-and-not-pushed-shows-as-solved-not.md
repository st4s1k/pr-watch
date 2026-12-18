---
name: a-rebase-done-and-not-pushed-shows-as-solved-not
date: 2026-10-28
section: how-we-build
state: in force
---

# A rebase done and not pushed shows as "solved, not pushed yet", the fix session's (2026-10-28).

When the fix
session runs `settled … fixed` on a change that asked for a rebase, PR Watch keeps the sha of its folder's head
(`done.rebased`, `bin/handed/rebased.py`). While the PR's head on GitHub is still the one it was done on, these hold.
The checklist's conflict row reads "Conflict solved, not pushed yet" with the fix session as owner. Its kind is
`rebased` and its state is Staged or Pushing, never "Conflicts with main". The Push step also reads "rebased <sha> ·
push waits for the build, ≈ <time>". The time is when it was done plus the last wait from a change done to its push
(`done.pushed_at`; none known, no time). A push moves the head and both go back to normal.
Why: the maintainer, 2026-10-27, storage #201 (the fix session rebased at 16:40 and held the push for its build, about
80 min). The card kept "Conflicts with main · You" the whole time, asking him to fix a conflict already fixed. Flow
watch flagged it at 11 min (limit 3).
Then (2026-12-18, the dev chat added this) the card no longer says "Conflict solved, not pushed yet" or "rebased <sha> · push
waits for the build". The conflict session finishes the rebase and pushes in one call, with no wait for a build.
