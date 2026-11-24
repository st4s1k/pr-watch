---
name: progress
description: Report how the pr-watch queue runner is doing, in a few plain lines, what was released, what is being shipped and built, how the tests job does, what waits in its list, whether the runner runs, and usage against the calendar, and say why when it stopped. Use when the maintainer asks "how's the progress?", "what's the status", "is the runner running", "what shipped", or types /progress, even if they don't name the runner.
when_to_use: 'how is the progress, progress, status of the queue, what shipped, what was released, is the runner running, is it stuck, why did it stop'
disable-model-invocation: true
allowed-tools: Bash(dev/board-window/target/release/prw-dev run progress) Bash(dev/board-window/target/release/prw-dev run progress *) Bash(tail -n 12 ~/.pr-watch-dev/state/queue.log)
metadata:
  skill-docs-version: "6"
---

Write the report by the `writing-std` skill, then run `prw writing check` on the new text and fix what it flags.

1. Run `dev/board-window/target/release/prw-dev run progress`. It prints the releases since the
   last call (with time), what is being shipped (its parse check, push and release), the tests job (the release it tests, its expected
   end, passed or failed and the bug items it queued), what is being built (minutes in, its latest
   note), what waits in its list, whether the runner runs, and usage ("94 % of the week, 12 % ahead of the calendar"). It
   remembers the time of this call; `--peek` reads without moving it (use it when you only check something).
2. If it says the runner is NOT running, or a line shows a failure, run
   `tail -n 12 ~/.pr-watch-dev/state/queue.log` and say why it stopped in one line (which item,
   which test, first error line).
3. Answer in the maintainer's style: short plain lines, no build-up. Releases one line each with their version and
   the feature in a few words, never the whole changelog text. Then being shipped, being built, the tests job, next, usage. A
   stopped runner goes first, with what you will do about it.

## Gotchas

- Its release lines are the full commit subjects: cut each to the feature's title.
- "Built, next to ship" means the build is done and waits for the item before it to ship, not that it failed.
- A failed tests job run is not a stop: each real failure is an S · bug item in the queue ("<test> fails on vX.Y.Z").
- Usage is the whole Claude account (every session on this Mac); builds pause at 5 % ahead of the calendar, never from 95 % of the week (gate.json).
- Paths are this Mac's (`~/Workspace/pr-watch/dev/`); the skill lives in this repo's `.claude/skills/`, which git
  ignores, so it is not shipped with pr-watch.
