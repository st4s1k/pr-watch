---
name: the-first-private-review-goes-through-the-ticket
date: 2026-10-03
section: product
state: in force
---

# The first private review goes through the ticket criterion by criterion, critical first; style is never a finding.

It fetches the ticket and its parent (the jira-ticket skill's fetch, which takes one argument and only
prints). It writes the "Ticket vs PR" table into its findings file. The table has each acceptance criterion met,
partly, missed or out of scope, with where the code meets it and its test. The card folds it under the findings
("AC 6 of 7 met · 1
partly"). Each finding is critical or minor, the critical ones first ("2 findings · 1 critical"). Critical: a
criterion partly met or missed. Self-end refuses a table with one and no finding about its code. Wrong logic or flow,
data loss, races and security are critical too. So is a log line's format, or a metric's name, type and labels, that
differs from the ticket's (character for character). Minor: a description that misstates the code, the tests or the
merge risk. Style,
formatting, naming and wording are not findings at all. A recheck writes again only the criteria its change
touches. No ticket named: the card says "no ticket".
The criteria are only what the ticket (or, with none, its parent) lists as such, under any heading, never made up
from the description. The card names them as the ticket does ("AC 2 of 3 met" for acceptance criteria, "Definition
of done: 2 of 2 met" for another heading). It shows the ticket's numbers only when it has them (else bullets), each
row in the ticket's words. It ends the fold "From ABC-4590 · Acceptance criteria". None in either: "ABC-4673 has no
acceptance criteria · checked against the description". A recheck reads no ticket, so it keeps the heading and
the "none"; only a pass that read the ticket sets them. The page grows by 2.2 KB for it (the rows, the source line,
the line of none): dashboard_bytes raised by that alone. A criterion the ticket names by a word ("WARN log") keeps
its words whole. Every row shares one label column, as wide as the widest label up to about 9em, 16px for numbers.
The page grows by 1.4 KB for it (the shared column, its gallery states): dashboard_bytes raised by that alone.
Why: the maintainer: "convergence is preferable, but I would hope all the critical issues related to the ticket
would be caught in the first review run" (a criterion's gap on a PR of theirs came on the 4th pass). And
(2026-10-03) "only logic and flow stuff ... log format matches the ticket requested format, as well as metrics, but
other namings/wordings, not as critical". And (2026-10-10), on criteria the review had numbered or made up itself:
"then maybe those aren't ACs, to not confuse them with ACs from actual ticket".
Then (2026-10-22): no shared label column; part names are small headings over full-width content ("Cards are calm:
each thing shows once, no label column, one click opens one thing", below).
Then (2026-10-31): the Review button's count says "N of M met" on every card ("5 of 5 met"). It has no "AC" and no
list name (was "AC 2 of 3 met", or "Definition of done: 2 of 2 met" for another heading). The list's own name stays
inside the opened review, in its source line. It is built with the htmx cards after the switch, with its mockup then
(app item review-count-n-of-m, parked). The Python page's criteria.js stays as it is until the switch removes it.
Why: the maintainer, quiz "5 of 5 met". The same words on every card, never "AC" for a list the ticket never called
that.
Then (2026-12-08): the htmx move stopped, so the count no longer waits for it. `prw` writes "N of M met" for the web
card and the egui window.
