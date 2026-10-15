---
name: jira-comments-on-story
description: Jira comments about a subtask go on its parent story, never on the subtask; name the subtask in the first words
metadata:
  type: feedback
---

A Jira comment about a subtask is posted on its story, starting with the subtask's key ("API-4819 (the writer role): …").

**Why:** the maintainer, 2026-10-15: "comments should be posted in main ticket, not subtasks, nobody reads subtasks except devs" (a comment on API-4819 was moved to API-4664).

**How to apply:** any Jira comment Claude writes or posts for the maintainer. PR Watch's sessions get the same rule by the queued item "A Jira comment about a subtask goes on its story".
