---
name: a-new-jira-comment-by-someone-else-turns-your-tickets
date: 2026-11-20
section: product
state: in force
---

# A new Jira comment by someone else turns your ticket's row amber, done ones too, until you answer, press its link or open its Chat.

The row gets a line of its own (it never replaces the session or PR line) that says "Ana commented", or "Ana asks you" when the comment mentions you. It links to the comment.
It shows on every ticket of yours, done ones too. It clears when you answer on Jira, press the link or open the
ticket's Chat. A newer comment brings it back. After `tickets.remind_hours` it reminds once, as any state you owe.

The check reads a ticket's comments only when Jira's `updated` of that ticket moved since the last check. The first
sight of a ticket keeps its print and turns nothing amber: no comment before it counts. PR Watch's own comments and
yours never count, by one rule shared with the private review's ticket print (`OwnComments`). The table is `comment`
(New, Seen): the check sends `comment` and `answer`, you send `see`.

Opening the ticket's Chat puts the comment in its thread as a message from Jira, and the chat says whether it needs an
action: a new ticket, or a fix PR (`prw ticket-start`), after a reopen (`prw ticket-reopen`) only on your yes. No check
starts a session or a reply for a comment.

Why: the maintainer, 2026-11-19 11:43: "new comment in jira -> ticket shows it -> start chat about it -> if action
neeeded -> action suggested", and on scope: "just allow me to ask for it in chat that's all". The 2026-11-10 picks: every
comment, row only, a press on the link clears it, an answer too.
