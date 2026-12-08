---
name: my-tickets-your-jira-tickets-one-line-each-grouped
date: 2026-10-09
section: product
state: in force
---

# My tickets: your Jira tickets, one line each, grouped by where the work is.

A tab after My PRs
(`#my-tickets`), never in the menu-bar panel, across both columns of the page, because a ticket's line needs the room.
Jira's `assignee = currentUser() AND statusCategory != Done`, through `/rest/api/3/search/jql` with `nextPageToken`,
every ticket. Read at each check, in a process of its own the check never waits for, one read at a time. Two checks
within 30 s read once. A read still running after 2 min is taken over. It is also read at once when the tab opens with
a read older than one check. One read is kept in the state folder. The tab draws it. Field ids found by schema once a
day (sprint `gh-sprint`; points `jsw-story-points` or the number field named "Story Points"); a field not found hides
its column. A heading per active sprint, "Sprint 42 · ends Wed 14 Oct · 9"; a closed sprint does not count; then the
fold "Later · Sprint 43 and backlog · 3", closed. A row: key, title, status, points, priority, and your PR on it
("PR #194 · on My PRs", a link to its card) or your session on it. No login: "Connect Jira to see your tickets." with
a button to Settings › Jira. Jira down: the last read greyed, "Jira did not answer at 14:46", and an error in the
Errors panel. On a phone: key, title, what happens now. The read writes nothing to Jira. A plugin: `bin/tickets/`,
with Jira reached through `core/jira.py` (the host's `jira`). Its part `ui/mytickets/` is not in the page and loads
when the tab opens (`dashboard/pages.py` `LATER`, `GET /api/later`). The page grows about 4 KB (its tab, the loader
`ui/tickettab/`, the tour's stop): `dashboard_bytes` raised by that. Start and Build it add about 0.6 KB to the loader
(their press, the answer it draws) and the tour's words. dashboard_bytes is raised again by that. "1 pt" for one point
(the mockup said "1 pts").
Why: the maintainer, 2026-10-09: "wanna new view of jira tasks assigned to me, with details from jira like sprint
and stuff, not much, enough to fit in a line", then "I'll leave it up to you to improve and brainstorm about it"
(the design: ~/.pr-watch-dev/mockups/specs/mytickets-design.png, after a critic and a rival designer argued over the first draft).
Then (2026-10-12) every ticket of yours, Done ones too. The JQL drops `statusCategory != Done`, and each sprint
keeps its start and end. The fold Later goes. Top to bottom: each active sprint open, its Done tickets in a fold "Done
· 33" under its rows. "Started, no sprint · 2", open. Not done outside an active sprint. And Jira says in progress or
your PR, session, claim or WORK.md (or PR Watch's session) is on it. A closed fold per future sprint, the soonest
first, "Sprint 21 · starts Mon 19 Oct · 3". "Backlog · n". A closed fold per past sprint, the newest first, "Sprint 19
· ended Mon 28 Sept · 23", its Done tickets, each in its last sprint. "Done, no sprint · 9". A fold you opened stays
open while the page stays loaded. A Done row has no Start, no ⋯ menu and no line or card of PR Watch's session (its
work is over). Plan, Build and Start take only the tickets not done, as before. The count beside the title counts
those not done. Why: the maintainer, on the Later fold holding a ticket deployed on DEV and one their session was on:
"Later backlog includes a ticket Deployed on dev for example, the organization is not the best", and before: "I want
my tickets to include all tickets, for all sprints assigned to me, current sprint expanded, even backlog, or those
without a value in Sprint field". Then "yes" to Done tickets by past sprint and "yes" to started tickets never under
Later.
Then (2026-10-12) a story's subtasks sit under its row, titles indented, folded by the caret before its title. They
are open in an active sprint, folded elsewhere. The story goes where its row goes, and counts as started when any of
its rows of yours did. A story someone else has still holds your subtasks, its row grey with whose it is. Its other
subtasks follow yours, grey with whose, and PR Watch skips them (since 2026-10-15 every ticket's subtasks show). Since
then someone else's story starts nothing ("Start on a ticket", Then 2026-10-15). The read adds one search for this,
`key in (…) OR parent in (…)`, every page, over the stories of your open subtasks (`search.family()`, kept as the
read's `family`). It groups only, nothing acts on it. A Done subtask whose story was not read sits under a row made
from its parent field. The counts count your tickets. Why: the maintainer, 2026-10-12: "tickets must be grouped by
parent ticket in my tickets", then "Queue it" to this shape.
Then (2026-10-16) Jira is read at each check, not every 5 min, so a new ticket shows within a minute. Why: the
maintainer, 2026-10-13, on a new ticket assigned to them that took minutes to show: "just make it a part of check
job", then "make sure requests are async, to avoid long executions of check".
Then (2026-10-22) the subtasks sit in the story's card, not under its row. Every row has the caret first and opens its
card. The row's second line is the owner line, then the muted status line (on My tickets one click opens one card).
Then (2026-10-27): a sprint's tickets are grouped by Jira status, in the work's order. The order is Open, Reopened, In
Progress, Blocked, Pending, Ready to Test, Deployed on DEV, Testing and Verified on Dev. It goes on with Deployed on
Stage, Verified on Stage, Closed and Won't Do. An unknown status goes after its category's last. They are named as
Jira names them ("Closed", not "Done"). Groups up to Settings › Tickets "Open groups up to" (Pending) open, the rest
folded. No heading greyed. An empty group or section is not drawn. The maintainer: "group items in sprint by ticket
state, done is Closed", "only up to pending should be expanded", "also hide empty sections"; picked one picker over a
switch per status.
Then (2026-11-09): the order is the board's own column order (`columns::rank`), not the fixed list above. A status on
no column goes after the last column holding a status of its category. The maintainer: "order from Jira".
Then (2026-11-14 20:05): the My tickets tab shows a count in the shared amber badge, the number of rows that wait for you.
Those rows sit in a band of their own, "Waiting for you", above the first sprint. A row in the band leaves its
sprint, and the sprint's count drops by it. Why: the maintainer picked B for [app-ux-5], the band, over the waiting
rows leading their sprint (`dev/topics/app-ux-fixes.md`).
Then (2026-12-08). Every section of My tickets is a fold, drawn with the toolkit's fold header that PR reviews uses. The sections are Questions, each sprint, "Started, outside this sprint", "Older sprints" and "Done, no sprint". Questions, the active sprints and "Started, outside this sprint" start open. The ended sprints before the last one sit in the fold "Older sprints", above "Done, no sprint" (aaffa6e, 2026-12-07). A sprint's status groups sit inside its fold, as the sprints inside "Older sprints" do. That inner level is a new toolkit part, the group fold, one column in, with no fill and smaller words. A section has no line under its chevron, and a group keeps its line, by the two fold rules. No gap sits between sections, and the fold header's top line divides them. Why: on 2026-12-08 the maintainer did not like the dark headers and asked for folds. They found the space before a header and after its content uneven. They also saw no difference between a section and the sprints inside it, and said the UI kit may be incomplete (topic my-tickets-headers). The dev chat picked the fold header and the group fold from the mockup while the maintainer was away.
