---
name: a-story-built-as-itself-is-done-when-github-and
date: 2026-10-23
section: how-we-build
state: in force
---

# A story built as itself is done when GitHub and Jira say so, and its card reads that one state (2026-10-23).

Every subtask Done in Jira and its PR merged or closed (or none) makes the check move the story to `done`. It goes in
`states.json` with its PR numbers (`delivered`). Its session ends then. Its card's sentence, steps and count read that
state, never the newest subtask's `session.json` or the merge list. A ticket that left you or is Done in Jira is
looked at once for its PR (a read back), never told. Why: API-4664 stayed at "pr" with its 6 PRs merged, because one
subtask left and one closed with no PR; the maintainer's screenshot, 2026-10-23.
