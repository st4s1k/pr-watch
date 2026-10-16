# The runners build their items in a cloud session; this Mac checks, merges and releases them

The maintainer, 2026-10-16: "yes" to building in the cloud until the $250 included cloud credit expires (November 5):
the week's plan usage was at 91 % with 3 % a day left, and all runners sat paused overnight. A trial (the Sessions
card, d970cb73): one M build in a cloud session, 49 minutes, $6 of the credit, the plan's week unmoved. Its branch
started 18 commits behind main: two clashes, fixed by hand, then all five board checks passed on the Mac.

## What you see

- The SETTINGS card: the tools runner's build line has a button "cloud off" beside "workflows off"; a press turns it
  on (state/sessions.json, `"cloud": true` in the lane; `runner/settings.py tools --cloud` says on or off). Default
  off. The app's two runners have the setting in the file, no button yet: their loops do not read it (below, "Left").
- The tools In flight card, while a cloud session builds: its Build stage says "building in the cloud", and its meta
  line ends "cloud session", the session's page on ⌘Click (tools-flight.py `--link`).
- queue.log, one line each: "building in the cloud: <link> (its branch: cloud/<slug>)", "the cloud session pushed
  cloud/<slug> at <sha>"; or why it builds here: "no cloud session (<what claude said>): the item builds here", "the
  cloud session's branch cloud/<slug> did not come in 3 h: the item builds here", "could not take cloud/<slug> …".

## What happens by itself (the tools runner: runner/ts/cloud.ts, cloudworld.mjs, toolsloop.ts's fromCloud)

1. A fresh worktree on tools/<slug>, as always. Setting on: `claude --cloud "<task>"` in the clone (a session link in
   what it printed is a session started, whatever its exit status); the task is runner/prompt-tools.md and
   runner/prompt-cloud.md (its branch, push it once, never main, no PR, Linux, no commit trailer, a PARKED answer
   pushed as a commit titled "PARKED <why>"), then the item. Its branch: cloud/<slug>, or cloud/<slug>-2 … when origin
   has that one already.
2. Every 2 min, `git ls-remote <remote> cloud/<slug>`, for at most 3 h. <remote> is the github.com copy named
   `personal` when the clone has one (a cloud session cannot reach GitHub Enterprise, origin's fetch here), else origin.
   `claude --cloud` then starts in pr-watch-work/cloud, a clone of that copy brought to its main each time, because the
   cloud session takes its repo from the folder's origin.
3. The branch came: fetched into tools/<slug> in the worktree. Its top commit titled "PARKED …": the item parks with
   those words. Else the runner's own check, as a local build that ended READY: rebased on current main (a clash in the
   board's version line settled, any other clash parks), `devboard/check.sh --no-update` in full, one fix session here
   when it fails (still failing: parked), then the Done line, the push to main, live.
4. Landed or parked, or not taken, cloud/<slug> is deleted from origin while it is still at the commit taken (a later
   push keeps it); its commits are on tools/<slug>, kept when parked.
5. No session (claude --cloud failed or printed no link), no branch in 3 h, or git could not take it: the item builds
   here as before, its plan session first for M and larger.

## Left

- The app's queue runner and bug runner (run-queue.sh, runner/ts/buildloop.ts): the same, with cloud.ts's inCloud,
  the branch replayed onto the base the way a parked build is (rebase.ts, runner/rebase-resolve.sh), what the local
  build runs (the parse check), then ship.ts. Then the SETTINGS card's cloud button for them (settings.ts's
  CLOUD_LANES).
- The usage gate still holds a cloud build back, though it does not use the plan's week.
- STOP-tools waits for the cloud's branch as for a local build (stop after its item): up to 3 h.
- Not kept across a restart: a runner restarted while it waits starts a new cloud session (cloud/<slug>-2); the first
  one's branch stays on origin. A branch pushed after the 3 h stays on origin too.
- Not tried for real yet from the runner's tmux: `claude --cloud` with no terminal, and a cloud session pushing a branch
  named cloud/<slug> (cloud sessions are given a claude/<…> branch of their own). Try once by hand before turning it on.
