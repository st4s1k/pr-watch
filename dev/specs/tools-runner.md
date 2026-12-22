# The tools runner: work.md built by itself

On 2026-10-07, the maintainer asked to automate tools builds with a third lightweight runner (`tool runner`). On 2026-10-07 also: the board is loaded from its folder (CLAUDE_CODE_PLUGIN_DIRS) and
Claude Code reloads it by itself when its files change, so board items need no /reload-plugins.

## What you see

- The board's states line: "● tools runner: building" beside the runner, the bug runner and the watchdog
  (waiting for an item, "Waits for room" (the usage gate), stops after this item, restarts after this item; red "stopped"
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

Session `pr-watch-tools-runner` (`prw-dev run loop` with LANE `tools`, the program itself, started by `prw-dev run start`; run by Rust since
2026-11-11: `prw-dev run loop`, `board-window/src/loops/`; the check, the landing and the park are
`board-window/src/toolsland/`, in the same process), one item at a time:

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
   on its commands, `board-window/src/session/texts.rs`): build, test, `prw-dev run check --no-update` until it passes, then `cargo fmt --check`, `prw-dev run lints` and the fast guard tests the change touches, ONE commit whose message is
   the title and a paragraph (a part built: the runner sets its subject "<head>, part N: <what>" and "Part N of M." as the body's first line from the item's "Part N built" line, before the push, `toolsland/partsubject.rs`). It ends `READY <sha> <title>` or `PARKED <why>`. After it, the runner reviews an M, L or XL item itself and its finds go back to the build session (two rounds at most).
4. The runner's own check, never the session's word: the worktree clean, a commit there, rebased on main when main moved
   (a clash: one short session settles it, as the other lanes,
   `board-window/src/ship/rebase.rs`, then the check again; parked only when it fails), the worktree's own `prw-dev run check --no-update`, built by cargo first. Failed: one fix session in the same
   worktree, then the check again; still failing: parked.
5. `git merge --ff-only` into the tools' main (`board-window/src/ship/liveclone.rs`, which every lane asks at the top of a pass; git writes each changed file anew, so a running loop keeps its old
   copy). The live folder's own edits in the files it writes, or the folder off main: Merge is held, said on the
   board, tried every 2 min. Main moved meanwhile: back to 4. When main gained only work.md, specs/, notes/,
   mockups/ or runner/charter.md since the check passed, the rebase merges with no new check, "no new check" in
   queue.log (the pr-watch-dev session, 2026-10-08: one item was checked five times in 14 min, each time a queue or
   spec commit landed on main). A first check, a check after a fix, and any other file: checked again.
6. work.md: the item under Done with its commit and the commit's paragraph, one commit on main (never over an edit
   in progress there: it waits). The worktree and the branch go.
7. No restart after a merge. Each runner, the tests job, the watchdog, the errors loop and the health loop watch their
   own program file. A new build makes each one start again by itself. A runner does it after its item. The errors loop
   does it after its triage session. Their marks are `.restart-<session>`, and `restart-wait` runs in its own
   session. Session prompts under `runner/` are read at each session start. The item is Done as soon as the clone has it.
   Its note is "live in the clone".

Parked: the item moves under work.md's "Waiting for the maintainer" (made after the Queue when missing), committed on
main; what the session left uncommitted is committed on its branch, which stays for a look; the queue goes on.
A refused commit goes to a branch `stopped/tools-<time>`, and so does a commit no branch holds (made on a detached
HEAD). If that fails too, the folder stays: it is renamed to `tools-kept` beside the runner's own (`tools-kept-2` when
that is taken), and the log and the item's reason name it. An item parked while its session runs is saved the same way.
So is a build cut off by the usage limit, the login or the network, and the first try of a wrong plan. The log names
the branch that keeps their work, and the item's next build starts afresh on a new one. A branch with no commit goes.
A folder that is still there when the next item starts is kept the same way first. If it can be neither saved nor
renamed, the runner stops and leaves it.

The watchdog: a tools runner gone with no word of its own (a crash) is started again, at most 3 times in 12 h; one
that stopped with a reason ("stopping: …", "no progress on … twice", "stopping: the loop failed in prw-dev") gets a
doctor session, then starts again (2026-10-08, specs/watchdog.md); one stopped after its item is left as it is.
A runner ended from outside (TERM, HUP or INT) ends its session and every process below it, says "ended by SIGTERM from
outside: its build session <pid> ended too", and is started again like a crash, with no doctor. A session left by a runner
killed hard stays a process of the work folder with no parent: the watchdog's next look ends it, unless its program is
tmux, prw-dev or pr-watch-session (the program, never a word in its arguments: a session's prompt names prw-dev).

## What stays

- `prw-dev run stop` stops the three runners after their items; `stop-tools` the tools runner alone; `start` starts
  what does not run; `restart` restarts only what runs and was not stopped. The dev board's Stop (`stop-all now|after`,
  specs/stop-start.md) ends the tools runner with everything else; a merge and its Done line finish first.
- The tools runner's own groom session (board-window/src/cmds/groomrun.rs) runs after an add to work.md, over the tools' queue only, and may drop a tools item it proves shipped (`groom.py drop tools`); adds to the Queue or the Bugs never groom it.
- Building a tools item by hand still works: say its stages with `prw-dev run tools-flight … --by hand`.
- The runner never pushes: the tools have no remote.
