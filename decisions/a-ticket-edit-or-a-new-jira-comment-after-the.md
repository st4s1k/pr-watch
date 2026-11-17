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
(`ticketChanged`). The card says "Changed since its private review: API-4816 edited", the PR is not ready, and the
next check queues one recheck, with no wait for pushes. That recheck reads the ticket again first and makes the
criteria table again; its end drops the mark. Edited back: the mark goes. No Jira login: no marks. A review from
before keeps the ticket as it is then, with no mark. PR Watch's own sessions' comments (the status comment of your
account, and the ids `jira-comment.py` records in `~/.config/jira/own-comments`) are not a change. Code:
`bin/myprs/ticketchange.py`.
Why: the maintainer, 2026-10-19: "the question is when it is really ready, when there are no comments, no gaps, no
dependencies, nothing to discuss with architect, everything is green and it satisfies everything", and "by satisfies
everything I mean the latest status quo, architecture + ticket + slack + jira corrections".
