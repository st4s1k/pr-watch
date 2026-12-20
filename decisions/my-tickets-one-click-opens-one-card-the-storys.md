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
hover. Every text of the tab passes 4.5:1 in every theme. Why: on 2026-10-22, the maintainer found My tickets' title opening a panel and subtask list confusing. They disliked the wide horizontal column and mismatched square title over rounded content. They questioned needing the section and manual status mapping, and approved `~/.pr-watch-dev/mockups/specs/ticket-redesign-accepted.png`.
Then (2026-10-24) Comments leave the card and the status line leaves the row. Both are in the side column (The tab
row is split…). Comments · N open at its end, the opened ticket's own, newest last.
Then (2026-10-25) nothing opens that has nothing in it. Subtasks never open. A click on a subtask picks it for the
side column (a blue tint on its row, 8 %, no side line). Its row is two lines (the key with its link arrow, title,
status; then its session's sentence, else its owner words). A Jira move asked of you shows as Move · Not now right
after the ask on that line. The gap between them is 14 px. "My PRs"
and "Stages" sit beside the key at the side column's top. A ticket row opens its card only when the card holds
something (subtasks, or PR Watch's session working it before handover). Otherwise it has no chevron (its column
kept, so keys line up) and a click picks it. One hover look, the 5 % wash, one 8 px gap. Why: the maintainer found hovering API-8095 strange when expanded and hovered states looked alike. They questioned expanding subtasks or childless tickets, and chose the no-expand option on
~/.pr-watch-dev/mockups/subtask-rows/noexpand-springnight.png. They asked to space buttons beside the ask and preferred a stronger tint over a side line (noexpand2-springnight.png at 6 %).
Then (2026-10-26) a My tickets row's buttons go below all its text, like a dialog's [OK] [Cancel]. The title, the
state
line and the meta line ("Implementing · idle") start at the row's left edge (the key column is gone). The bottom line
holds the key link at its left and the buttons right-aligned, Stages · My PRs › · Start. Start is the green primary
(the "New ticket" button's style). A row shows only the buttons it has. ⋯ stays at the title's right end. An opened
row's bottom line comes after its subtasks. Each subtask's key is at its own bottom left. The rule for any row is that
the main button sits at the right edge, with the less important ones further in. Buttons go below the text. Why: the
maintainer asked to color Start green on the second line in order Stages, My PRs, then Start. Quick actions sit closest to the edge. They moved buttons below all text like a dialog, picked b.png B2, and put the key at the bottom left. They chose C (~/.pr-watch-dev/mockups/mytickets-start-button/c.png). Finding a ticket by its key is slower. There is no column of keys to scan.
Then (2026-11-12 14:31, design-system): the look of a button follows its weight on every screen. Start stays the
green box. The lesser buttons of a My tickets row, Stages and My PRs, become plain blue words, after their picture.
Their place and order stay. The rule is "The app's look has one page of rules".
