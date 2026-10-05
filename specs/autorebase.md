# My PRs rebase themselves when main moves

**Split in two (the maintainer, 2026-10-02 18:40: "try to ship auto rebase my prs until I arrive, I want them
rebased").** This item (part 1) builds first, ahead of the queue: points 1, 2, 3, 4, 6, 7 and 8 below, and of point 9
only the global switch next to "My PRs" (config `auto_rebase.on`, default false; Settings → Reviews field; settings.log).
Point 8's local checks stay in part 1 (safety): when repos[].folder is set and that checkout is on the PR's branch with
commits not on GitHub or uncommitted changes, skip. Part 2 (its own queue item, "Auto-rebase: Rebase now, per-repo
switches, the panel row, the local branch") builds the rest: Rebase now (card, panel hover, all behind), the per-repo
switches, the panel's "Auto-rebase my PRs" row, point 5 (moving the local branch).

Asked by the maintainer in the billing session (2026-10-01), relayed in the channel `auto-rebase`
(~/Workspace/tickets/_channels/CHANNEL-billing-PR-WATCH-auto-rebase.md, message of 22:07): "need a job that will
monitor main changes, fetch periodically, and if main moved, rebase open PRs", "a long running job", then "I think it
should be a part of that app instead". Case: billing #62 and #65 fell 3 commits behind main; the required "Stale
main" check went red and blocked the merge; they were rebased and force-pushed by hand.

This changes a decision: DECISIONS.md "A My PRs card that needs work on the branch gives a line and a prompt, never a
change on GitHub" becomes: "... unless you press Rebase now, or Auto-rebase is on for that repo: then My PRs rebases and
pushes a PR of yours that fell behind main", with the quotes above. Also the My PRs rule "nothing of it goes to GitHub" gets the
same exception (the private review itself still posts nothing).

Build:
1. **Not only on a move:** switching Auto-rebase on, and every check while it is on, rebases each PR of mine that is
   behind main already (the maintainer's PRs were behind when he asked: "I want them rebased"); one try per (main head,
   PR head) pair as in point 7.
1. When a watched repo's main moves (the watcher already reads main's head each check), every open PR of mine whose
   base is main and that is behind main is rebased on main. Stacked PRs (base not main) are out of scope.
2. In a worktree of its own (as private reviews: `own_copy()` in pr-watch's own clone), never in the user's checkout.
3. Before the push, the repo's check command, a per-repo setting `auto_rebase.check` (empty: no check). The built-in
   team presets (presets/default-presets.json) may set it for their repos; no company strings elsewhere.
4. Push with `--force-with-lease=<branch>:<the head it read>`, so a push made meanwhile is never overwritten.
5. If the user's local branch (in repos[].folder, when set) sits at the old head and that checkout is clean on it,
   move it to the new head (`git update-ref` / `merge --ff-only` on that branch only); otherwise leave it alone.
   pr-watch writes nothing else into the user's repos.
6. Every push posts one PR comment: the new head, "rebased on main <sha> after #N merged", whether the patches are
   unchanged (`git range-diff`), and the check that ran with its result.
7. One try per (main head, PR head) pair; a failure is tried again only when either moves.
8. Skips, shown in red on the My PRs card with Copy as prompt (today's rebase prompt), and one record in Errors
   (warning): the rebase conflicts; the check fails (its last lines kept for the card's "details"); the branch has
   commits by someone else; the local branch has commits not on GitHub; the local checkout of that branch has
   uncommitted changes.
9. A switch you reach in one click, as Automatic review is (the maintainer: "it should be togglable"): a global
   "Auto-rebase" switch in the My PRs band's heading, next to "My PRs 6" (the maintainer, 2026-10-02: "yes, put it
   next to My PRs", after "all those toggles in one row is a bit confusing": not in the controls row), a toggle row "Auto-rebase my PRs" in
   the menu-bar panel's switch rows (after Notifications; the only addition to the accepted panel picture), and a
   per-repo switch in the Repos panel next to Auto review. Global off: nothing rebases; on: the repos whose switch is
   on. Config `auto_rebase.on` (global, default false) and per repo. Every flip shows at once and is logged in
   settings.log, as the other switches are.
   A **Rebase now** button for when the switch is off (the maintainer: "and a button to rebase if it is off"): on a
   My PRs card that is behind main (next to its red "Behind main" line and Copy as prompt), and as a hover action on
   that row in the menu-bar panel's my PRs list. It runs the same steps once (own worktree, the check, push with lease,
   the PR comment, the same skips), whatever the switches say; the card shows "Rebasing…" then the result.
   Each or all (the maintainer: "each or all"): besides each card's button, **Rebase all behind (3)** in the My PRs
   band's heading and in the panel's my PRs caption, shown while two or more of your PRs are behind main; it rebases
   them one after another, each with its own result on its card, and one summary line ("2 rebased, 1 skipped:
   conflicts in orders #147"). While
   Auto-rebase is on for that repo the button stays (for a PR it skipped, after you fixed the cause).
   Also: Settings → Repos & rules, per repo, "Auto-rebase my PRs when main moves" (off by default) and its check
   command; the switch's help says the costs first: every push reruns CI (billing: ~17 min) and, where branch
   protection dismisses approvals on push, drops them. The card says what it did ("rebased on main 1a2b3c4 at 22:15,
   patches unchanged, check passed") or why it skipped. Nothing sends the user to a terminal.
10. It runs inside the watcher's check (one rebase at a time, after the check's GitHub reads), never during a review
    pass of the same PR, and not while paused or shut down; the working hours pace it like other automatic work.
11. Tour stop and docs (docs/using/my-prs) say it.

Tests (fake gh, a local bare remote): main moves → a behind PR is rebased in a worktree, checked, pushed with lease,
commented; a conflict / failed check / foreign commit / unpushed local commit / dirty checkout each skip with their
reason and no push; a push made meanwhile makes the lease fail (no overwrite, a skip "pushed meanwhile"); the same
pair is not tried twice; the local clean branch at the old head moves; off by default.

**Part 2: Rebase now and Rebase all ask first** (the maintainer, 2026-10-03, agreeing: a force-push that can drop
approvals is destructive). A confirmation in the Shut down dialog's technical layout, no prose:
```
Rebase api #199 on main?
Pushes:    feature/x  4f1a2b3 → (new head)  with --force-with-lease
Main:      302518f (3 commits ahead of the branch)
Then:      CI reruns · approvals by lena, james are dismissed     (only the approvals that exist)
Check:     tests/run.sh before the push                            (the repo's auto_rebase.check, if set)
[Cancel] [Rebase]
```
Rebase all: one dialog listing each PR on its line (repo #n, branch, behind by n, approvals that drop), one Rebase
all. The automatic rebase (the switch on) never asks. The panel asks the same in its rows.
