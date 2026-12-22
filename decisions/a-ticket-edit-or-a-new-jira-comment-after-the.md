---
name: a-ticket-edit-or-a-new-jira-comment-after-the
date: 2026-10-19
section: product
state: in force
---

# A ticket edit or a new Jira comment after the private review makes the review out of date.

The review keeps a
print of its ticket and the ticket's story, with their text, their comments' count and last edits. My tickets' Jira
read at each check compares it (`bin/selfticket.py`, one search for every key). A change marks the review
(`ticketChanged`). The card says "Changed since its private review: API-8096 edited", the PR is not ready, and the
next check queues one recheck, with no wait for pushes. That recheck reads the ticket again first and makes the
criteria table again; its end drops the mark. Edited back: the mark goes. No Jira login: no marks. A review from
before keeps the ticket as it is then, with no mark. PR Watch's own sessions' comments (the status comment of your
account, and the ids `jira-comment.py` records in `~/.config/jira/own-comments`) are not a change. Code:
`bin/myprs/ticketchange.py`.
Why: on 2026-10-19, the maintainer explained that ready means no open comments, no gaps, no dependencies, and no architect questions. Everything must be green and match the latest architecture, ticket, Slack, and Jira rules.
Then (2026-12-22): the recheck keeps the head it read, also for an edit, so at the same head it checks the criteria and the findings and not the whole PR. Why: the code gave a full review of a PR whose code had not changed.
