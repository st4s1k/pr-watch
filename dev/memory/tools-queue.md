---
name: tools-queue
description: The dev tools have their own queue (work.md in pr-watch-tools), built by the tools runner since 2026-10-07 (by helper agents before), merged item by item; the board shows it
metadata:
  type: project
---

Since 2026-10-07 the dev tools (runner, dev board, usage) have their own queue: dev/work.md,
same item format and order rule as WORK.md, shown on the board's Tools card and Tools in flight (state/tools-flight.json,
written by whoever builds). It was built by helper agents from this session on a worktree branch, never through PR Watch's queue. From
the item "A tools runner builds this queue by itself" on (2026-10-07, the maintainer: "I hoped it would be
automated", picked "tool runner"), the tools runner (tmux pr-watch-tools-runner) builds it; hand edits to work.md
only add or reorder items.

**Why:** the maintainer: "so it's like a queue, let's add a card for it and an in flight at the bottom", then "I thought
the queue would be the first thing to go, the visibility for me of what is happening": finished items must go live as
soon as they are checked, not when the whole batch ends.

**How to apply:** merge each finished, checked item into main right away (git writes a changed file as a new file, so
a running bash runner keeps its old copy; check the old runner's helper calls still work); board items go live by
themselves (since 2026-10-07 devboard is linked at skills/devboard, in the clone's .claude since 2026-10-20 (before: ~/.claude, every session), devboard@skills-dir, watched and
reloaded on change; the marketplace install was uninstalled: "automatically run /reload-plugins when updated"),
runner-script items at the next runner restart between items. Never commit to main while a scripted
fast-forward merge is pending. Related: [[clean-code-owner]], [[board-depends-one-way]], [[plugin-architecture]].
