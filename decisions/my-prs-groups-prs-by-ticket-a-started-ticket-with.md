---
name: my-prs-groups-prs-by-ticket-a-started-ticket-with
date: 2026-10-16
section: how-we-build
state: in force
---

# My PRs groups PRs by ticket; a started ticket with no PR yet lives on My tickets, which keeps the switches (2026-10-16).

My PRs shows one group per ticket, in the cards' order (what needs you first). A group has a title
line, "[ABC-12] Cancel an order", the Jira link "ABC-12 ↗", and the count of its PRs at the right. Then come its state
sentence and whose move it is. A story groups its subtasks' PRs, each subtask a muted line; PRs that name no ticket
are the last group, "No
ticket". A ticket whose PR Watch session runs has its group from Start on, before any PR ("No PR yet"). The server
gives the groups (`GET /api/tickets/groups?keys=…`, `bin/tickets/groups.py`). This is the tab's kept read, never a
Jira call of its own. A PR's ticket is the first key of its branch, else its title (`ticket` on the card,
`dashboard/mine.py`). The part (`ui/ticketgroups/`) sits in My tickets' lazy bundle and is fetched when there is a
group to show. So the page's always-loaded code grew only by the loader (`dashboard_bytes` raised). The maintainer,
2026-10-16: "My PRs
should be grouped by ticket, and if a ticket is in progress, the controls that we have now in My Tickets should be in
My PRs page, at the ticket level, leave the toggles in my tickets, but all the stuff that comes after automatic flow
is enabled should be done in one page, instead of jumping around from my PRs (to enable auto fix) and my tickets";
"don't ask me, just queue it, make it good and user friendly UX/UI-wise"; 2026-10-20: "picking from two choices is
risky, I want to be able to chat with the ticket card". Built in four parts: the groups, the ticket's chat, the card,
My tickets' switches. Then part 2 (2026-10-21): the ticket's chat borrows its PR Watch session (`Spec.borrow`), never
starts or closes it. An answer typed there goes as the card's answer. `dashboard_bytes` rose by the tour's
new stop and one line in My tickets' tab code; the chat's own code loads with My tickets.
Part 4 (2026-10-21): a running ticket's My tickets row keeps its words, has no button and says **On My PRs ›**
(`#my-prs/ticket/<KEY>`, which lights its group). Its short card keeps Fully automatic, the Jira comments and Open in
Jira. Resume and Start stay on My tickets.
Was: My PRs groups PRs by ticket; a ticket in progress is a card there; My tickets keeps the switches (2026-10-16).
Then (2026-10-22) My tickets' short card has Subtasks (a story), Flow and Jira comments. "On My PRs ›" heads it (a
ticket without subtasks) or sits in the Subtasks head line. My PRs' group says the same owner line, "You: …" or
"Nothing for you now: …" (on My tickets, one click opens one card). Then (2026-10-23) no Open in Jira on My tickets'
card.
Then (2026-10-23) a ticket with one PR is that PR's card (`ui/minecard/`). It has its title, the key's link, Built
first on its step bar and the ticket's chat as a heading. Open terminal and Stop are in its ⋯ menu. It has no "PRs"
row and no Open in Jira (a story keeps its subtasks' cards, full width). Stop asks first.
Then (2026-10-23) a ticket with no PR yet keeps its full card, open by default, and folds like a PR card. It has a
chevron on its title row. Folded, it shows its title row and its state sentence. The maintainer: "allow folding but
default unfolded".
Then (2026-10-23) a ticket's own card (no PR yet, or a story's card) has a soft wash in its theme's own colours. It is
one token per theme (`--surface-ticket`, from that theme's tokens only). It is strongest at the top-left, and a third
of that at the right edge. Every text on it is 4.5:1 or more. A PR card keeps the plain surface. The maintainer: "a
special tint for
stories that are not pure prs", "no teal", "theme dependent colors", then "yes" to ~/.pr-watch-dev/mockups/ticket-wash/.
Then (2026-10-26) a started ticket with no PR yet lives on My tickets, not My PRs. Its row opens (a caret) to the step
bar and the plan under its text. The bottom line has the key at the left and Stop · Open terminal · Chat at the
right. Chat is at the edge (the main one). Stop is furthest in, red, and it asks first. The row's "working" line goes
while it is open (each thing once). My PRs shows the ticket from its first PR on. Until then its row has no "My PRs"
button and My PRs has no card for it (no "My tickets ›" jump). The chat opens in the side column beside the open row.
Why: the maintainer, 2026-10-26: "I think this doesn't belong in my prs after all", yes to "My tickets until its
first PR", "will I be able to chat with it and ask about how the process is going?", then "B, inside the row" (A was
the top of the side column). That column hides on a phone, and the chat would cover it. Mockup
`~/.pr-watch-dev/mockups/preprs-ticket-card/b.png`, `narrow.png`.
Then (2026-10-27) the Ticket chat has its own session, no borrow (`Spec.borrow` goes). It still never starts or
closes the ticket's session, and what you type while its question is open goes as the card's answer ("A chat has its
own session; it reads its card's sessions and messages them only through PR Watch", 2026-10-27).
Then (2026-11-15 01:25, story-header, the dev chat, the maintainer away): a story's cards are as wide as a plain
card now. My tickets' `.tgroup` heading rule leaked 18 px of side padding into My PRs' group section, a bug. Later
every group with a title line (a story, a ticket with several PRs, "No ticket") is the shared fold piece, the 2x2
grid: chevron, title, line under the chevron, content. Its cards start after the line and end at a plain card's
right edge. It is open at first and `prw` keeps its fold in `memory`. It is built once `prw` draws the groups (part
9 of the My PRs htmx item), never first in the page, and only after a mockup gets a yes. Why: the maintainer,
2026-11-14 23:43, "their widths differ visually, which is not clear why right away, how about adding a chevron to
the story header, with a vertical line, the 2x2 concept we discussed for devboard?".
Then (2026-12-03, UX sweep part 6 and padded look): a ticket with one PR and no subtasks has a story head on My PRs
too, with its PR under it. "No ticket" keeps its flat rows with no head. Both My PRs and My tickets share one rounded
tree (`ticketbranch::Branch`), 28 px banded story heads (`story_band`), 2 px top and bottom row padding, and 1 px hair
lines between stories with no gap above them. Why: the maintainer, 2026-12-03 (evening), "padded - yes".
