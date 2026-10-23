---
name: haiku-trial
description: "Haiku's place (2026-10-24): the search helper of runner plans, runner builds and ticket planning; the bug-runner build trial (agreed 2026-10-15) is dropped"
metadata:
  node_type: memory
  type: project
  originSessionId: 05594dfd-33c3-4ce3-ac14-0dc36daa50a3
  modified: 2026-10-23T22:16:04.896Z
---

The maintainer, 2026-10-24: "Plan: Opus + Haiku (Search) / Execution: Sonnet"; "Drop it" to the one-week bug-runner build trial on Haiku (agreed 2026-10-15, never started); "Yes, builds too" to Haiku searching for Sonnet builds.

**Why:** measured 2026-10-24 on the week of 2026-10-19: Haiku sorting error records agreed 68 %, telling flakes from real failures 54 %, so no judging jobs. Search and reading is 17 % of the runner's cost (26 % of it led nowhere): a Haiku search helper saves about 1-3 % of a week; reviews 0.2-0.4 % (not done); ticket sessions 0.1-0.25 % (done anyway, one skill line).

**How to apply:** Haiku only finds a place ("where is X" in one repo; the maintainer, "Find a place only"): never every place (grep or find-usages) and never how services relate across repos (the session's own model). It returns file:line places, the Opus or Sonnet session opens them itself; its "found nothing" proves nothing; a plain name or string is grep, no agent. Never a Haiku build, review or sort. The model tree (dev/specs/model-effort-tree.md) holds the rows. Related: [[model-effort-tree]], [[dev-agents-sonnet]].
