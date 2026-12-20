---
name: a-teammates-comment-that-comes-after-your-pr
date: 2026-10-29
section: how-we-build
state: in force
---

# A teammate's comment that comes after your PR merged, inside its ticket: the session asks you first, a new PR on the same ticket or a new ticket (2026-10-29).

Before your answer, the session that gets it (the PR's fix
session, or the story's once that one ended) changes nothing. It asks for no ticket and replies in no thread. It runs
`pr-watch-ctl.sh question <KEY>` on the ticket's card, naming the comments, with two choices. "New PR on <KEY>": a
branch of its own (`<the merged branch>-review`), one reply in each thread linking the new PR, and `step done`
waits for that PR's merge. "New ticket": `ticket-needed`, as above. A comment outside the ticket keeps the rule
above, `ticket-needed` with no question. Why: on 2026-10-29 on API-8122, orders #169 merged at 12:45Z before 8 comments from two teammates. Its fix session asked for a ticket and replied on GitHub that fixes belonged in a follow-up ticket. Because another PR on the same subtask (#172) stayed confusing on My tickets, the maintainer picked asking you first in a quiz.
