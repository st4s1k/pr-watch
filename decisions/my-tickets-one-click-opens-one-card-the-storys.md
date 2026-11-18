---
name: my-tickets-one-click-opens-one-card-the-storys
date: 2026-10-22
section: how-we-build
state: in force
---

# My tickets: one click opens one card, the story's, with its subtasks inside (2026-10-22).

A row is
the key link, the title, then two quiet lines. The owner line is "You: …" amber when it is yours, else "Nothing for
you now: …" ("Its move." and "Yours to answer." are gone). The muted status line is "<its own status> in Jira ·
points · priority", the story's own status, never a subtask's. The owner line is written once, `card.SAY` by
`situation.py`'s name (`card.line()`). The row (`own.py`), the card and My PRs' story groups read it. `own.WORDS`
keeps only the kind, the hover, the link and the button. A click on any row but its key opens its card. The card is
one rounded surface whose top is the row (the well's background, 12 px at the corners). The parts sit under small
muted headings, with no label column. The parts are Subtasks · N (one line each, a click opens its detail on one
small surface). Then come Flow (Fully automatic and its ?, one line) and Comments. No subtask rows in the list. The
chevrons of the row, the card and a subtask line keep their place when a fold opens. Part 2 built 2026-10-23 adds
Comments · N, a spoiler. It holds everyone's comments as a thread drawn from Jira's format, newest last. Each subtask
has its own. Part 3 built 2026-10-23 has no Open in Jira on the card (the key opens Jira). A move Jira has no
path for is the row's owner line, "You: Jira has no way from Pending to Ready to Test.", what Jira offers in its
hover. Every text of the tab passes 4.5:1 in every theme. Why: the maintainer, 2026-10-22: "it's confusing that my
tickets title opens a panel and list of
subtasks", "this column eats up a lot of horizontal space", "I hate this connection between title and content: the
content is rounded, the title is a rectangle", "do we need this whole section?", "why does it put it on me to figure
out how statuses work", then "yes" (~/.pr-watch-dev/mockups/specs/ticket-redesign-accepted.png).
Then (2026-10-24) Comments leave the card and the status line leaves the row. Both are in the side column (The tab
row is split…). Comments · N open at its end, the opened ticket's own, newest last.
Then (2026-10-25) nothing opens that has nothing in it. Subtasks never open. A click on a subtask picks it for the
side column (a blue tint on its row, 8 %, no side line). Its row is two lines (the key with its link arrow, title,
status; then its session's sentence, else its owner words). A Jira move asked of you shows as Move · Not now right
after the ask on that line. The gap between them is 14 px. "My PRs"
and "Stages" sit beside the key at the side column's top. A ticket row opens its card only when the card holds
something (subtasks, or PR Watch's session working it before handover). Otherwise it has no chevron (its column
kept, so keys line up) and a click picks it. One hover look, the 5 % wash, one 8 px gap. Why: the maintainer,
"API-4815
is hovered, this is strange", "hard to distinguish expanded and hovered", "do we need expandable subtasks? what could
be their content?", "and if a ticket has no subtasks, does it need to be expandable?", picked "No expand" on
~/.pr-watch-dev/mockups/subtask-rows/noexpand-springnight.png, then "buttons should be next to the ask with a space between",
"I don't like the selected line on the side, how about a tint", "stronger tint" (noexpand2-springnight.png at 6 %).
Then (2026-10-26) a My tickets row's buttons go below all its text, like a dialog's [OK] [Cancel]. The title, the
state
line and the meta line ("Implementing · idle") start at the row's left edge (the key column is gone). The bottom line
holds the key link at its left and the buttons right-aligned, Stages · My PRs › · Start. Start is the green primary
(the "New ticket" button's style). A row shows only the buttons it has. ⋯ stays at the title's right end. An opened
row's bottom line comes after its subtasks. Each subtask's key is at its own bottom left. The rule for any row is that
the main button sits at the right edge, with the less important ones further in. Buttons go below the text. Why: the
maintainer, "start should be green and also on the
second line like other buttons", "the order is Stages My PRs > Start", "those closest to the edge are easier to access
quickly, those deeper like Stages, are less important", "can we move the buttons even lower? below all the text,
those are
controls, reminds me of a dialog with buttons [OK] [CANCEL]", "I like b.png B2", "first column consumes a lot of
space,
what if we put it on the same row as the buttons but left most?", then "C, key on the buttons row"
(~/.pr-watch-dev/mockups/mytickets-start-button/c.png). Finding a ticket by its key is slower. There is no column of keys to scan.
Then (2026-11-12 14:31, design-system): the look of a button follows its weight on every screen. Start stays the
green box. The lesser buttons of a My tickets row, Stages and My PRs, become plain blue words, after their picture.
Their place and order stay. The rule is "The app's look has one page of rules".
