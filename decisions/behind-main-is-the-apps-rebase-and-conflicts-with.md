---
name: behind-main-is-the-apps-rebase-and-conflicts-with
date: 2026-10-29
section: how-we-build
state: in force
---

# Behind main is the app's rebase and Conflicts with main is the conflict session's, or your session's when it holds the PR (prw, 2026-10-30).

A PR in Behind main is rebased by `prw-rebase` on its base's head. This happens only when
the global `auto_rebase.on` (off until set) and the card's own switch (`prw switch <repo#pr> auto_rebase on|off`) are
on. It runs in the PR's worktree with `git rerere` on, and is pushed with a lease on the head its owner read. Clean
gives done(rebased). A lease lost means nothing pushed and back to In review. A conflict `rerere` cannot replay gives
done(conflict), and the rebase stays stopped for the conflict session. A PR built on another of yours waits while that
one is behind, in conflict or being pushed, and then moves only its own commits. Staged fixes and a push come first.
The priority picks Pushing before Behind main, and Rebase now refuses a PR with staged fixes. Rebase now (`POST
/api/action rebase-now`) ignores the switches; with `ask` it only lists what it would do. The conflict session starts
when `solve_conflicts.on` (on by default) and the card's switch are on. Its words are `prw conflicts-solved <repo>
<pr>` (the app continues the rebase, pushes with a lease). The other word is `prw conflicts-call <repo> <pr> <why>`
(the stopped rebase is given up, your call). Each check trial-merges your open PRs in prw's own clone (`git
merge-tree`), and "behind" and "conflicts with main" are facts of the picture. A repo with no clone yet keeps GitHub's
facts. Every push of PR Watch is `lease::push`. A push moves the kept picture's head to what was pushed, so the next
job's lease is the head just pushed.
Why: the item "What prw does to a PR" part 3 (the maintainer, 2026-10-30, "No releases, bigger items"). On 2026-10-29
PR Watch rebased orders #170 under a running fix session. The old rebase was 2,356 lines in `bin/rebase/`.
Then (2026-11-07, 01:47). On your PR, a conflict found at PR Watch's first look starts a conflict session at once, as
`prw` does. The old app only noted it at the first look. This is the one place where the Rust way wins in the parity
run. Why: the maintainer, asked which way, "that's the point of auto, auto push, auto fix, auto merge, fully auto,
etc., isn't it?". The parked item rust-parity-git-conflict is removed with no change.
Then (2026-11-11 16:46): a "Rebase now" press that meets a clash starts the conflict session at once, with the "Solve
conflicts" switch on or off. That session finishes the rebase. A rebase stopped in the PR's folder is never read as
leftover files. The press aborts it and runs it again. Real leftover files refuse the press in red, with where to act.
The check's own rebase keeps the switch. Why: on orders #195 a rebase stopped on two files at 13:04, the card said
"Behind main" and "Leftover files", and each press went in a circle. The maintainer, 14:13: "when I press rebase, if
there are conflicts, a conflict session should start and rebase", then "orders - ok" on [rebase-now-1] to
[rebase-now-3].
Then (2026-11-11 19:50): after a push of PR Watch, a picture with the head that push replaced is not kept and moves
nothing. This holds for 5 minutes (`crates/features/pr/src/replaced.rs`). The PR waits for a picture with another
head. Why: on orders #196 a check that read GitHub before the push sent the solved PR back to Conflicts with main ten
seconds after it. The rebase ran again from the old commits (error a5c4947bd5c6). After 5 minutes the old head is news
again, so a branch someone put back never waits for ever.
Then (2026-11-11 17:12): PR Watch's own fix session never stops its rebase or its conflict session. The rebase gives
its own stopped rebase up and runs again, unless the conflict session or a session of yours works in the folder. It
also does not when the fix session has a file of its own staged or unsaved there. Its work is never lost. On a clash
the conflict session closes the fix session, whose conversation Auto-fix takes up again. A rebase of the PR's head
stopped in its folder is Conflicts with main, whatever a merge of the two tips says. Its row has no "Rebase now". A
press refused there names who holds the PR. A rebase or a conflict start refused at two checks in a row is in Health
(`refused`). Why: on orders #195 the fix session waited for the rebase and the rebase waited for the fix session, and
nothing listed it. The maintainer, 17:12: "I'm away so you're gonna figure out how to fix this".
Then (2026-11-11 19:40): a conflict session and a failing-check session never hear the PR's findings, comments or
failing checks. Send finds no session in them. While one lives no fix session starts. The fix session starts, or takes
its conversation up again, at the first check after it ended. Why: on orders #195 the conflict session was told a
finding about the PR description after it had solved the conflict. Its `prw pr-edit` was refused, and it lived on and
held the review off. The item's "Expected", queued 19:03.
Then (2026-11-12 18:10, held-pr-rebase): on a ticket a session of yours holds, a conflict is that session's. PR Watch
tells it once, like a finding, and starts no rebase and no conflict session. The session rebases onto the PR's base
and stages. `prw fixes-staged` then takes a branch rebased from origin's head, not only origin's head itself. PR Watch
pushes it with a lease on the head it read. While the conflict waits, the card says "Not ready · 1 left" and the Push
step stays unlit; the owner stays on the row. Why: on orders #207 ORD-034-orders rebased by hand, `prw fixes-staged`
refused the branch as diverged, and the card said "all agreed · ready to push" with Auto-push lit. The maintainer
pushed by hand. The maintainer picked "Your session, PR Watch pushes" and "Head and Push step stop lying". Built by
the item `own-session-conflict`.
