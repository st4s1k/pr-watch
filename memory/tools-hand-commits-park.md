---
name: tools-hand-commits-park
description: "A hand commit to pr-watch-tools' main while the tools runner builds makes its item park on a clash; queue tools changes, or rebase the parked branch by hand at once"
metadata:
  node_type: memory
  type: feedback
  originSessionId: c7cdd110-a014-4fda-b157-4295ea080e34
  modified: 2026-10-09T22:26:31.394Z
---

On 2026-10-10 two tools items parked ("it clashes with main: rebase it by hand"): the reviewer-stop fix clashed with
my hand gate fix in runner/ts/tests/buildloop.test.mjs, and the ⌘Click links with the hand-merged fix's version bump
in devboard/.claude-plugin/plugin.json. Both were rebased by hand in a scratch worktree (git worktree add -b
rebase-x <scratch> <branch>; git rebase main; resolve; link devboard/.claude-plugin/types in for the type check;
devboard/check.sh --no-update; git merge --ff-only), then moved from Waiting to Done in work.md.

**Why:** the tools runner builds on a branch cut when its item starts; any commit to main touching the same files
(tests, plugin.json's version) makes its merge refuse, and the item waits for the maintainer.

**How to apply:** since 2026-10-13 small tools changes are built by hand at once ([[build-small-tools-here]]); while a
tools build runs, wait for it to ship or put the change in work.md, rather than committing code to main; work.md-only commits are fine. If a hand fix cannot wait, check state/tools-flight.json's branch for overlap
first, and after any park, rebase it right away as above. Related: [[tools-queue]].
