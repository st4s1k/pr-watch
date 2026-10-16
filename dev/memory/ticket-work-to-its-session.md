---
name: ticket-work-to-its-session
description: "everything about a ticket PR Watch's session works on (Jira, comments, PRs, questions) goes to that session, never done here"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 749b331c-948b-49d6-97a8-d164d9fe24a9
  modified: 2026-10-16T09:26:59.373Z
---

Ticket work belongs to PR Watch's implementation session for that ticket, not to pr-watch-dev. That covers Jira
comments and moves, PR text, questions for the maintainer and team rules. pr-watch-dev builds and fixes PR Watch only.
A request for ticket work that reaches here goes back to that session. The session sends here only what PR Watch should fix or automate: findings about the
flow, bugs, steps that should run by themselves. Jira it can't write goes to the maintainer through `ask`, not here.

**Why:** the maintainer, 2026-10-16, after pr-watch-dev posted API-4664's Jira comments, closed API-4820 and moved
four subtasks to Pending by hand: "everything related to PR watch work delegate to the implemenation session from now
on", then "it just notifies you about new findings, bugs, issues with the automatic flow, things that can and
should be automated". Earlier the same day they told that session their questions must come to them directly in its dialog.

**How to apply:** delegate with SendMessage to the session named "<KEY> · Implementing". Related:
[[one-job-per-session]], [[no-app-job-from-dev]], [[sessions-report-to-dev]].
