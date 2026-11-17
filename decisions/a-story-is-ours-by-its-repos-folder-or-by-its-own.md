---
name: a-story-is-ours-by-its-repos-folder-or-by-its-own
date: 2026-11-03
section: product
state: in force
---

# A story is ours by its repo's folder or by its own Team, never by its epic's Team (2026-11-03).

`prw jira sync` files a story under its service folder when the service is on the team's list, which is the repo
folder names that `prw config services` prints. It does the same when the story's own Team is the team in
`jira_team`. Any other story goes under `_external/<service>/`. The epic's Team never decides, because an epic can
hold several teams. The story is the work root, which is the ticket itself for a story, bug or task, and the parent
of a subtask. The sync writes into the story folder that exists, under any service folder, and prefers one that
has a `WORK.md`. It never writes to Jira or to an epic. The old script and the first Rust port read the epic's
Team. For a service off the list, a story with no Team of its own now goes to `_external`, even when its epic reads
our team. Why: on 2026-11-03 the maintainer saw a story of their own team filed as external. They said the parent
ticket of the subtasks is what counts, because an epic can hold several teams. Item
`rust-jira-sync-files-by-the-story`.
