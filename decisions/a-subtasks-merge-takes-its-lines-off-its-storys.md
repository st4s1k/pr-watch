---
name: a-subtasks-merge-takes-its-lines-off-its-storys
date: 2026-11-21
section: how-we-build
state: in force
---

# A subtask's merge takes its lines off its story's Waiting on and Not changed, by PR Watch's own code (2026-11-21).

When the last PR of a subtask merges, PR Watch itself (not a session) edits the story's one status comment. Each line
under Waiting on and under Not changed that names the subtask is removed. A section left with no line reads
"Nothing.". Every other line, row and node is sent back as it was. A failed Jira call is one line in Errors and is
tried again at the next check, as a Jira move is. `prw jira line` gets a way to delete a line, which the edit uses.
This adds to "After its PR merges, PR Watch's session on the ticket finishes the delivery": the session still writes
the PR's row and, for the story's last merge, the QA note; the lines that only name a merged subtask are no longer
its work.
Why: API-5767's two subtasks, API-5842 (orders #236) and API-5843 (orders #237), merged on 19 Nov. Its status comment
still said "Waiting on: API-5842 ... in progress" and "Not changed: API-5843 adds it" on 21 Nov. Only the PR table row
had been updated. `prw jira line` replaces one line and cannot delete one, so a session could not clear them. The
fix belongs to the app, which knows the merge, not to a session's memory. To the questions of this item, 2026-11-21:
"your picks on every question". Item a-subtask-s-merge-takes-itself (bugs).
