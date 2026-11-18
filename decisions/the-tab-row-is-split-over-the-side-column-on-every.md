---
name: the-tab-row-is-split-over-the-side-column-on-every
date: 2026-10-24
section: how-we-build
state: in force
---

# The tab row is split over the side column on every tab, and My tickets gets a side column too (2026-10-24).

My PRs · My tickets over the cards. Logs, Check for updates, Activity, Sessions and Errors together at the side
column's left edge, their normal gap, never spread over its width. My tickets has its own side column, as wide as My
PRs'. It shows the opened ticket like Jira. It has the key `↗`, title, the attributes (status, priority, assignee,
type, sprint, points, parent), the description, then its comments, newest last. Labels and attachments stay out.
Opening a row (the fold's one toggle, chevron or title bar) shows it, a subtask too. (2026-10-25: a subtask, or a
ticket with nothing to open, is chosen by a click instead. My tickets: one click opens one card…, Then 2026-10-25)
Closing leaves the column. The chosen row has a 2 px blue line. (2026-10-25: a blue tint instead, 8 %, no line. My
tickets: one click opens one card…, Then 2026-10-25) Nothing opened shows the hint "Choose a ticket to see it here."
The New ticket chat takes the column; its × or End chat session returns the ticket. The card loses its Comments fold
and the row its status · points · priority line; the column sticks and fits the window like the side chat. Picture:
~/.pr-watch-dev/mockups/mytickets-side/mytickets-side.png. Why: the maintainer, "this layout looks weird", "can't decide without
visual example", "C but I have other plans for the side column on tickets, like showing the ticket and the comments
could move there, below the ticket with it's attributes, title, description, like in jira"
(~/.pr-watch-dev/mockups/tab-row/tab-row-options.png); "(a) Opening it", "A short hint", "Yes" (a subtask shows too).
