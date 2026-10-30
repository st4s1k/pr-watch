# The runners build their items in a cloud session; this Mac checks, merges and releases them

The maintainer, 2026-10-16: "yes" to building in the cloud until the $250 included cloud credit expires (November 5):
the week's plan usage was at 91 % with 3 % a day left, and all runners sat paused overnight. A trial (the Sessions
card, d970cb73): one M build in a cloud session, 49 minutes, $6 of the credit, the plan's week unmoved. Its branch
started 18 commits behind main: two clashes, fixed by hand, then all five board checks passed on the Mac.

## What you see

- The SETTINGS card: each runner (queue, bugs, tests, tools) has a "source" radio, subscription, API credit, cloud (or
  Antigravity since 2026-10-30, README "Antigravity": its own master switch, state/antigravity.on)
  (state/sessions.json, `"source"` in the lane; `run-queue.sh source <runner> cloud`), and the card's foot has the
  "cloud" master switch (state/cloud.on; `run-queue.sh cloud on|off`). A runner builds in the cloud only while its source
  is cloud and the master switch is on; `run-queue.sh settings <lane> --cloud` says on or off. Default off.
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
2. Every 2 min, `git ls-remote origin cloud/<slug>`, for at most 3 h. The cloud session takes its repo from the
   clone's origin, so origin must be one a cloud session can reach (github.com; GitHub Enterprise only on Team and
   Enterprise plans).
3. The branch came: fetched into tools/<slug> in the worktree. Its top commit titled "PARKED …": the item parks with
   those words. Else the runner's own check, as a local build that ended READY: rebased on current main (a clash in the
   board's version line settled, any other clash parks), `devboard/check.sh --no-update` in full, one fix session here
   when it fails (still failing: parked), then the Done line, the push to main, live.
4. Landed or parked, or not taken, cloud/<slug> is deleted from origin while it is still at the commit taken (a later
   push keeps it); its commits are on tools/<slug>, kept when parked.
5. No session (claude --cloud failed or printed no link), no branch in 3 h, or git could not take it: the item builds
   here as before, its plan session first for M and larger.

## The app's queue and bug runners (runner/ts/appcloud.ts, buildloop.ts)

With the lane's cloud setting on, after "start: <item>" the loop asks appCloud instead of planning and building here:

1. `claude --cloud` in the clone, as above; its task is runner/prompt.md and runner/prompt-cloud-app.md (this clone is
   the pr-watch repo, the Mac's live folder's paths are its dev/, branch cloud/<slug> from main's head, its item removed
   from WORK.md's Queue or Bugs list, test
   first and no full suite, push once, a PARKED answer pushed as a commit titled "PARKED <why>"), then the item.
2. The branch waited for (3 h), taken into the build folder, deleted from origin at once (its commits stay in
   ../pr-watch's objects).
3. Its top commit titled "PARKED …": the item parks with those words, as the tools'.
4. Else the commit is moved onto the item being shipped (rebase.ts, runner/rebase-resolve.sh) when there is one; it
   does not move: parked, "it does not rebase onto the item before it".
5. Then it ships as a READY from a local build does (shipReady in buildloop.ts): beside the next build (ship.ts).
6. No session, no branch in 3 h, or git could not take it: the item builds here as before, queue.log says why in one
   line, as the tools'.

The usage gate does not hold a cloud build, in either loop (it spends the cloud credit, not the week). A cloud build
that falls back to building here runs past a closed gate.

## Left

- A stop of the runner (in the holds) is not seen while the runner waits for the cloud's branch: up to 3 h.
- Not kept across a restart: a runner restarted while it waits starts a new cloud session (cloud/<slug>-2); the first
  one's branch stays on origin. A branch pushed after the 3 h stays on origin too.
- Not tried for real yet from the runner's tmux: `claude --cloud` with no terminal, and a cloud session pushing a branch
  named cloud/<slug> (cloud sessions are given a claude/<…> branch of their own). Try once by hand before turning it on.
