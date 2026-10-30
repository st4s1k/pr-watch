# The tools runner: work.md built by itself

The maintainer, 2026-10-07: "I hoped it would be automated", then a third runner, "tool runner" (a third build at
once; tools builds are light). On 2026-10-07 also: the board is loaded from its folder (CLAUDE_CODE_PLUGIN_DIRS) and
Claude Code reloads it by itself when its files change, so board items need no /reload-plugins.

## What you see

- The board's states line: "● tools runner: building" beside the runner, the bug runner and the watchdog
  (waiting for an item, waits for room (the usage gate), stops after this item, restarts after this item; red "stopped"
  with its reason; amber "not running"; amber "paused by you" while you paused it, specs/devboard.md).
- A third session settings line, "tools runner": its own model and effort dropdowns and workflows button
  (state/sessions.json "tools"; `runner/settings.py tools`).
- Dev tools fold: its In flight says "work.md, built by the tools runner" (Build, Check, Merge, Live); the fold's line
  counts what it parked ("1 parked · 3 waiting"). After the board loads a newer version: one toast, "devboard
  updated to 1.6.0", and the fold's line says it until the read after the next.
- Sessions card: "tools build · pid …", "tools fix · pid …"; End says the item is parked, its branch kept.
- queue.log: its lines start "[tools] ": started, start, the build session (what it ran on and cost), check passed or
  failed, rebased on main, merged <sha>, parked, restart, stopped; a Queue line it cannot read as an item ("the tools'
  queue has a line it cannot read as an item …", then "holds no item it can read"), never "empty" while one is there.
- work.md: the item under Done with its commit and a paragraph; a parked one under "Waiting for the maintainer" with
  why, its branch and its own text.

## What happens by itself

tmux `pr-watch-tools-runner` (`runner/tools-runner.sh loop`, started by `run-queue.sh start`; since 2026-10-07 run by
node: `runner/ts/toolsloop.ts`, the check, merge and park in `runner/ts/toolsland.ts`), one item at a time:

1. Waits as the others do: its stop, Pause (the top line's, or its own; both in `state/holds.json`), the health check, the
   usage gate. work.md put in the queue rule's order
   (groom.py; the feature runner no longer does it); an item written as a bullet ("- **title** …") is numbered first
   (2026-10-08: six items written so waited six hours). An empty queue waits, never stops.
2. The first item of work.md's Queue on the tools' main (one whose bold title never closes is passed over), and the
   first line there it cannot read as an item, said once in queue.log. Done or parked, an item leaves the lines of
   another glued under it in the Queue. A fresh worktree of main at
   ../pr-watch-work/tools on branch tools/<slug>, the board's types copied in (git ignores them; tsc
   needs them).
3. One build session there (`runner/prompt-tools.md`, the lane's model, effort and workflows, a cut-off session
   resumed; like every runner session, nothing on the maintainer's screen: the rule after its prompt and the guard
   on its commands, `runner/ts/screen.ts`): build, test, `devboard/check.sh --no-update` until it passes, one review, ONE commit whose message is
   the title and a paragraph. It ends `READY <sha> <title>` or `PARKED <why>`.
4. The runner's own check, never the session's word: the worktree clean, a commit there, rebased on main when main moved
   (a clash: parked; a clash in the board's "version" line alone: main's version bumped as the item bumped its own, the
   rebase goes on, `runner/ts/versionclash.ts`), `devboard/check.sh --no-update`. Failed: one fix session in the same
   worktree, then the check again; still failing: parked.
5. `git merge --ff-only` into the tools' main (git writes each changed file anew, so a running loop keeps its old
   copy). The live folder's own edits in the files it writes, or the folder off main: Merge is held, said on the
   board, tried every 2 min. Main moved meanwhile: back to 4. When main gained only work.md, specs/, notes/,
   mockups/ or runner/charter.md since the check passed, the rebase merges with no new check, "no new check" in
   queue.log (the pr-watch-dev session, 2026-10-08: one item was checked five times in 14 min, each time a queue or
   spec commit landed on main). A first check, a check after a fix, and any other file: checked again.
6. work.md: the item under Done with its commit and the commit's paragraph, one commit on main (never over an edit
   in progress there: it waits). The worktree and the branch go.
7. Runner files merged (run-queue.sh, runner/, board/, usage/, hooks/, and devboard/hooks/reader/ and
   devboard/hooks/statefiles.ts, which the runner's TypeScript reads with): `run-queue.sh restart`; each runner that runs
   (the feature runner, the bug runner, this one) stops after its item and starts again on the new files (marks
   `.restart-<tmux session>`; restart-wait in its own tmux session, so the tools runner never waits on itself). One
   whose stop (in the holds) was there before the restart (`stop`, `stop-bugs`, `stop-tools`; this runner the same) gets no mark:
   it ends after its item and stays stopped, and a stop while the restart waits takes its mark away. The line names
   both: "restarts after its item: pr-watch-queue · stays stopped: pr-watch-bugs". The item stays Live until every
   marked runner restarted, then Done; none marked: Done at once (a runner started later runs the new files). Board-only items: Done at once, "the board reloads by
   itself".

In the cloud (2026-10-16, specs/cloud-builds.md): with the lane's cloud setting on, a cloud session builds the item on
cloud/<slug> instead of the build session here; its branch, taken into tools/<slug>, goes on to the same check.

Parked: the item moves under work.md's "Waiting for the maintainer" (made after the Queue when missing), committed on
main; what the session left uncommitted is committed on its branch, which stays for a look; the queue goes on.

The watchdog: a tools runner gone with no word of its own (a crash) is started again, at most 3 times in 12 h; one
that stopped with a reason ("stopping: …", "no progress on … twice", "stopping: the loop failed in node") gets a
doctor session, then starts again (2026-10-08, specs/watchdog.md); one stopped after its item is left as it is.

## What stays

- `run-queue.sh stop` stops the three runners after their items; `stop-tools` the tools runner alone; `start` starts
  what does not run; `restart` restarts only what runs and was not stopped. The dev board's Stop (`stop-all now|after`,
  specs/stop-start.md) ends the tools runner with everything else; a merge and its Done line finish first.
- The tools runner's own groom session (runner/ts/groom.ts) runs after an add to work.md, over the tools' queue only, and may drop a tools item it proves shipped (`groom.py drop tools`); adds to the Queue or the Bugs never groom it.
- Building a tools item by hand still works: say its stages with `runner/tools-flight.py … --by hand`.
- The runner never pushes: the tools have no remote.
