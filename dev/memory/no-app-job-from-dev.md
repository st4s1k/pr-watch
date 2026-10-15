---
name: no-app-job-from-dev
description: "The dev session never does PR Watch's job (push, PR, GitHub or Jira comment on a ticket); a blocked app session means fix the app. The maintainer's answer to a session is steering it follows."
metadata:
  type: feedback
---

When a PR Watch session (implement, fix, review) is blocked by its skill or its guard, the dev session fixes the app
(the skill, the guard) through the queue. It never pushes, opens a PR, or posts on GitHub or Jira for that session,
and never relays the maintainer's own answer back to them as a question.

**Why:** 2026-10-15, API-4664: the maintainer answered the session "comment in github and jira about it … you may
even use 95 as a base". Its skill forbade posting and its guard refused API-4814's branch. I asked the maintainer
twice to confirm what they had already said, then tried to push and post myself. Their words: "do you think I don't
know what I want?", "this should not have been an issue it was a simple Q&A steering", "why are you doing my PR
Watch app's job?".

**How to apply:** the maintainer's answer on My tickets is the authority for that session; if a rule blocks it, the
rule is the bug: queue its fix pinned first, tell the session to hold, tell the maintainer in one line. Related:
[[sessions-decide-simple-choices]], [[observer-during-live-use]], [[sessions-report-to-dev]].
