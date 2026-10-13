---
name: board-depends-one-way
description: PR Watch never depends on the dev board or pr-watch-tools; the board uses PR Watch's public command pr-watch-ctl.sh; PR Watch's commands are general, never named for the board
metadata:
  type: feedback
---

The dev board and the tools depend on PR Watch, never the other way. The board talks to PR Watch through its public
command, pr-watch-ctl.sh (errors --json, errors-ack since v1.89.0); such commands are general (for a terminal and
scripts) and PR Watch's code, docs and commands never name the board.

**Why:** 2026-10-06, the maintainer: "I hope we don't need to hard couple PR Watch and devboard", then "you can access
the code, it's important that PR Watch doesn't depend on devboard, devboard is for development only", then "so
pr-watch-ctl.sh then? for the error ack", "yes": a general command beats importing the app's internals, which a
refactor could break silently.

**How to apply:** a board feature that needs PR Watch data or actions: call pr-watch-ctl.sh; when it lacks what is
needed, queue a general command in PR Watch (worded for any script, not the board); never import its modules. Check with
`git grep -i devboard` in pr-watch (only WORK.md may name it). Related: [[devboard-scope]].
