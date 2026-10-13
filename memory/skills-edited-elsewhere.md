---
name: skills-edited-elsewhere
description: "Other Claude sessions edit pr-watch's installed skills; their edits must be brought into the repo, never lost at an update"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 7a62e93f-ecd4-49db-8b50-81930dd27c30
  modified: 2026-09-29T18:16:33.452Z
---

Claude sessions in the maintainer's other projects edit the installed skills (~/.claude/skills/pr-review, jira-ticket, simple-message, …), which are links into /Applications/PR Watch.app. Before building, compare the installed skills with the repo and look in <state_dir>/skill-edits/ (copies an update kept); bring every real edit into the repo's skills/<name>, made neutral (no personal or company names), keeping its "Why". The queue runner does this as step 0 of each session (dev/runner/prompt.md).

**Why:** on 2026-09-29 an update replaced edits to pr-review and simple-message (kept only as a copy), and a jira-ticket edit nearly went the same way; the maintainer: "other sessions can edit skills, pay attention to that in the process".

**How to apply:** check before each build and release; the lasting fix (skills as a writable copy, three-way merge at updates) is a queue item. Related: [[autonomous-queue-work]].
