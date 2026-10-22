---
name: one-job-per-session
description: the dev chat only analyzes results and discusses them; every investigation, build, fix and mockup goes to a background agent
metadata:
  node_type: memory
  type: feedback
  originSessionId: c946741b-7ccd-403c-af5e-6955e3b84a5c
  modified: 2026-10-20T23:45:00.000Z
---

The pr-watch-dev chat does no work itself. Investigations, builds, fixes, mockups and one-offs all go to background
agents (Agent, worktree for code) or to the session that owns them, each with a self-contained prompt. The chat only
reads their results, analyzes them, and discusses them with the maintainer.

**Why:** the maintainer, 2026-10-15, after one session ran the overnight watch, a merge, a release copy and a ticket's
guard problem: "delegate, try not to have multiple responsibilities in one session". Again 2026-10-20, after I traced
an update hold and rendered a mockup in the chat: "delegate investigation to agents, don't use this chat to do work,
only to analyze results and discuss them with me", "also mockups".

**How to apply:** the moment a question needs reading code, logs or running anything beyond one quick status read,
launch an agent in the background and tell the maintainer in one line. A mockup is an agent's job too: brief it with
the values to show, then open and discuss its picture. A short status read for a watch cron stays here. See
[[sessions-report-to-dev]], [[one-offs-cleaned-up]], [[preview-before-visual-builds]].
