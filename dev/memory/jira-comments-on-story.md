---
name: jira-comments-on-story
description: Jira comments about a subtask go on its parent story, never on the subtask; name the subtask in the first words
metadata:
  type: feedback
---

A Jira comment about a subtask is posted on its story, starting with the subtask's key ("API-4819 (the writer role): …").

**Why:** the maintainer, 2026-10-15: "comments should be posted in main ticket, not subtasks, nobody reads subtasks except devs" (a comment on API-4819 was moved to API-4664).

**How to apply:** any Jira comment Claude writes or posts for the maintainer. PR Watch's sessions get the same rule by the queued item "A Jira comment about a subtask goes on its story".

**Exception, a subtask another team owns (2026-10-16, API-4819):** a subtask with repo work and gitops work stays assigned to its infra owner; we build the repo part as a PR under its key, and the comment on what the PR covers and what is left in gitops goes on the subtask itself, because its owner reads the subtask. Set the assignee back if anything moves it. Confirmed by the maintainer ("yes"); PR Watch's sessions have it as the Text "a-subtask-with-gitops-work" in Your instructions.

Recorded in DECISIONS.md (2026-10-22).
