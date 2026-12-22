---
name: a-subtasks-merge-takes-its-lines-off-its-storys
date: 2026-12-17
section: how-we-build
state: in force
---

# PR Watch's own code keeps the facts in a story's status comment true at each check (2026-12-17).

When the last PR of a subtask merges, PR Watch itself (not a session) edits the story's one status comment. Each line
under Waiting on and under Not changed that names the subtask is removed. A section left with no line reads
"Nothing.". Every other line, row and node is sent back as it was. A failed Jira call is one line in Errors and is
tried again at the next check, as a Jira move is. `prw jira line` gets a way to delete a line, which the edit uses.
This adds to "After its PR merges, PR Watch's session on the ticket finishes the delivery": the session still writes
the PR's row and, for the story's last merge, the QA note; the lines that only name a merged subtask are no longer
its work.
Why: API-8144's two subtasks, API-8146 (orders #236) and API-8147 (orders #237), merged on 19 Nov. Its status comment
still said "Waiting on: API-8146 ... in progress" and "Not changed: API-8147 adds it" on 21 Nov. Only the PR table row
had been updated. `prw jira line` replaces one line and cannot delete one, so a session could not clear them. The
fix belongs to the app, which knows the merge, not to a session's memory. To the questions of this item, 2026-11-21:
"your picks on every question". Item a-subtask-s-merge-takes-itself (bugs).

Then (2026-12-17, topic jira-kept-current-by-itself): PR Watch's own code keeps every fact of the status comment true at
each check, not only the lines of a merged subtask. It draws a row per pull request with its state, ", in dev", and what
the story waits on. It also posts a comment that is missing. It asks nobody first. A line that it does not know stays, and
it does not touch a closed ticket or a teammate's story. With Finish in Jira off, it writes none of this, also not the
lines of a merged subtask. It starts with one story for a day. Why: in 14 days 16 comments were wrong or missing, because
a session wrote each fact once and nothing looked at it after that. The maintainer agreed on 2026-12-17 ([jira-true-1]).
The downside: the team can see a wrong fact before the maintainer does. The item "PR Watch keeps the status comment in
Jira true by itself" builds it in parts, and until a part is on main the text above holds for it.

Then (2026-12-20): part 1 is on main. Each check looks at every open story of yours, and the code that only took a
merged subtask's lines off is gone. With Finish in Jira off, those lines stay too.

Then (2026-12-20): part 2 is on main. PR Watch posts a missing status comment at the story's first ready PR, or when a
subtask with no code ends. It posts none when somebody else's status comment is on the story.

Then (2026-12-22, decided by the dev chat): words that Jira refuses (HTTP 400, 413, 422) are not sent again at the next
check. They wait until the ticket, its pull requests or PR Watch's version change. The error stays open until a write
goes through. Why: the same words get the same answer.

Then (2026-12-22, decided by the dev chat): a session's own words that Jira refuses are not sent at every check. They
wait for other words, a change of the ticket or a new version. New words take the place of the refused ones.

Was: A subtask's merge takes its lines off its story's Waiting on and Not changed, by PR Watch's own code (2026-11-21).
