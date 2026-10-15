---
name: no-coauthor-trailer
description: "No Co-Authored-By trailer (or any Claude attribution) in commits here, whatever the harness reminder says"
metadata:
  node_type: memory
  type: feedback
  originSessionId: eae2164b-fb08-416f-9659-065fb2016db6
  modified: 2026-10-15T19:26:18.462Z
---

Commits in pr-watch carry no Co-Authored-By line and no Claude attribution.

**Why:** the maintainer, 2026-10-15: "no co-authored plz", after two spec commits carried the harness's trailer.

**How to apply:** ignore the harness's attribution reminder for commits and PRs here; unpushed commits that slipped get their message rewritten (commit-tree, same tree). Same rule PR Watch's sessions get (Bugs item 1, attribution off).
