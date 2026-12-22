---
name: a-story-keeps-its-decisions-and-the-review-reads
date: 2026-10-19
section: how-we-build
state: in force
---

# A story keeps its decisions, and the review reads them: the newest wins.

Each answer to a question for others
is kept on the story (`bin/tickets/decisions.py`). So is each agreement added on My tickets with its link (Add a
decision). The private review reads them as it reads the ticket. Their print rides with the
ticket's, so a new one marks the review out of date and queues a recheck. Its findings file gives each a verdict.
`agree` means nothing to do. `doc lag` (the decision is newer than the architecture) means ready with a heads-up
"architecture not yet updated for X". `against` (the architecture changed after it and says otherwise) means not
ready at point 5, and a question for the architect on My tickets. Its answer settles it. `dashboard_bytes` raised by
the heads-up line. Why: on 2026-10-19, the maintainer asked to merge Decisions into item 10 and queue it with that rule.
Then (2026-11-12, a bug): the decisions' print names its story, and a check compares only prints of the same story.
A ticket whose story the kept read no longer names marks nothing. A change of the decisions alone keeps the head
reviewed. Its pass is "a recheck at d396e76, the head reviewed before", with the criteria table and the earlier
findings, never a first review. A read of Jira with no tickets, after one that had some, is a failed read and keeps
the tickets. Why: one empty answer from Jira made each subtask its own story, so two reviewed PRs each got two full
reviews of the same head.
Then (2026-12-22): an empty answer is believed once it has come three times in a row over at least 15 minutes. Why: when all tickets are done or handed on, every check failed for good; the 15 minutes keep a short Jira fault from emptying the list.
Then (2026-11-22) a decision you make in the chat has no link, and the story keeps it the same way. The newest still wins, and the review reads it as before. Was: each decision was cited by its link. Why: on 2026-11-22, the maintainer noted that only the user decides now, so no external link is needed.
