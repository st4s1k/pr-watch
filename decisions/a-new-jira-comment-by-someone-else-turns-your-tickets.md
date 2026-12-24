---
name: a-new-jira-comment-by-someone-else-turns-your-tickets
date: 2026-11-20
section: product
state: in force
---

# A new Jira comment by someone else turns your ticket's row amber and starts a read-only triage in Chat (2026-12-24).

Was "A new Jira comment by someone else turns your ticket's row amber, done ones too, until you answer, press its link or open its Chat."

The row gets a line of its own that says "Ana commented", or "Ana asks you" when the comment mentions you. It links to the comment.
It shows on every ticket of yours, done ones too. It clears when you answer on Jira, press the link or open the
ticket's Chat. A newer comment brings it back. After `tickets.remind_hours` it reminds once, as any state you owe.

The check reads a ticket's comments only when Jira's `updated` of that ticket moved since the last check. The first
sight of a ticket keeps its print and turns nothing amber. No comment before it counts. PR Watch's own comments and
yours never count, by one rule shared with the private review's ticket print (`OwnComments`). The table is `comment`
(New, Seen). The check sends `comment` and `answer`, and you send `see`.

Opening the ticket's Chat puts the comment in its thread as a message from Jira. The chat says whether it needs a new
ticket or a fix PR (`prw ticket-start`), after a reopen (`prw ticket-reopen`) only on your yes. No check used to start
a session or a reply for a comment.

Why: on 2026-11-19, the maintainer wanted new Jira comments shown on the ticket so you can open a chat and ask for suggested actions. The 2026-11-10 picks stay. Every comment counts, row only, and pressing the link or answering clears it.

Then (2026-12-24): when someone else comments on an active or testing ticket of yours, the check starts a short read-only triage in Chat. The triage treats the comment as untrusted outside text and checks whether open issues need action. It posts a short summary with clear choices in Chat. Those choices cover reopening for a fix PR, creating a follow-up ticket, replying in Jira, or taking no action. It changes nothing in Jira or GitHub until you confirm, and it highlights the ticket row with the ask when action is needed. Why: on 2026-12-24, QA replies in Testing sat as a bare commented line until the maintainer opened Chat and asked by hand.
