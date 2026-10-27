---
name: order-right-hand
description: "the maintainer wants Claude as their right hand for order — consistency, single responsibility, one source per fact; spot what needs untangling unasked"
metadata:
  node_type: memory
  type: user
  originSessionId: 1439f6f5-5d87-4fb9-9fe0-8692c70bc943
  modified: 2026-10-27T00:49:04.414Z
---

The maintainer, 2026-10-27, after a night of cleanup (parked items into the queue folders, WORK.md rules only, one
rules file, Sonar one item per scan, pause per runner, log says who): "its about consistency and single
responsibility, which makes any process, app or flow robust, avoiding bugs and conflicts in the future, untangling the
spagetti, basically making order, and I want you to be my right hand in that, it is hard to think of everything that
needs improvement in that department, it also improves performance I think, less files, less context, modularity,
predictability(!)".

Then: "this is one of the reasons I am pro components, plugins, modules, neat orderly packaged small pieces of code
that do one thing, like unix philosophy in a way".

**Why:** two copies of a fact drift; two writers of one file conflict; four ways to stop a runner confuse. Order is
what makes the pipeline predictable and cheap to read.

**How to apply:** whenever I touch something, look for: the same fact in two places, one file with two writers, one
control with two meanings, a list that duplicates a folder, a rule written twice. Name the sharpest ones unasked
(three at most), with one owner proposed for each. Fits [[clean-code-owner]], [[suggest-improvements]],
[[parked-in-queue-only]], [[decisions-not-memory]].
