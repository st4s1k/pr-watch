---
name: the-ticket-chat-moves-its-tickets-jira-status-and
date: 2026-12-17
section: how-we-build
state: in force
---

# The Ticket chat moves its ticket's Jira status when you ask, and then writes the changed words in its story's status comment by itself (2026-12-17).

On your ask, and never by itself, the Ticket chat runs `prw jira transition <KEY>` to move its ticket and
`prw jira line`, `row` or `qa` to edit the story's one status comment. It is the same rule and the same wording as
`prw ticket-reopen` and `prw ticket-start` (the chat's first message, `TICKET_TEXT`). The chat writes no other part of
Jira: a ticket's body is still only a draft that your press of Create it or Update writes. This does not widen "PR
Watch creates or edits a Jira ticket only on your press, after its preview (2026-10-21)". That rule covers a ticket's
body and fields, and says nothing of its status or of the status comment, which PR Watch's sessions already edit and
which a move already changes. A key outside the chat's card is not covered: a change on another card asks with
buttons, by "A chat has its own session" (Then 2026-11-12 12:46).
Why: on 2026-11-21 at 00:24 the maintainer asked the API-8144 Ticket chat "wanna update the ticket status and status
comment?". The chat answered it may not write to Jira and gave steps to do by hand. The dev chat then made the same
edits with `prw jira line` in seconds. The maintainer, 2026-11-12 11:45: "a guard only if it prompts a decision in chat
with buttons and stuff, never block the user from something, it's bad". To the questions of this item, 2026-11-21:
"your picks on every question". Item the-ticket-chat-moves-its (bugs).

Then (2026-12-17, topic jira-kept-current-by-itself): the chat writes the words that a move or an answer changes into the
story's status comment, in the same turn. It does not ask a second time, and it shows them in the
chat with a link. A move of the ticket still needs your ask. Why: on 2026-12-17 a draft of such words waited 11 minutes for
a press, and a comment can be edited later. The maintainer agreed on 2026-12-17 ([jira-true-2]). The downside: QA can read
a wrong step before the maintainer does. It is a part of the item "PR Watch keeps the status comment in Jira true by
itself".

Then (2026-12-20): part 3 of that item is on main. `ticket-workflow jira transition <KEY> <id> --words <file>` makes the move and
puts the changed words into the story's status comment in one call, and prints the link. A move that ends or hands
over the ticket without `--words` stands, and says what is still owed.

Was: The Ticket chat moves its ticket's Jira status and edits its story's status comment when you ask (2026-11-21).
