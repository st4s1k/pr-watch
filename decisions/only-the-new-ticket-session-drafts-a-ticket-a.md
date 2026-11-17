---
name: only-the-new-ticket-session-drafts-a-ticket-a
date: 2026-10-21
section: how-we-build
state: in force
---

# Only the New ticket session drafts a ticket; a ticket's session only says one is needed (2026-10-21).

pr-implement
and pr-fix never draft, create or edit a Jira ticket. They run
`pr-watch-ctl.sh ticket-needed <KEY> --what "<line>" --why "<line>"` and go on. My tickets shows "A ticket is needed"
under the story's row. It has Open a ticket… (the chat drafts at once), Chat about it (it talks first) and Not
needed. The draft starts as a subtask of the story, assigned to you, so the story's one status comment covers it. A
change
in a repo PR Watch does not watch is such a ticket too; one in a watched repo is the plan's `Also in:` (below). The
new key reaches the
asking session in one line. The maintainer, 2026-10-17: "the session should never handle ticket opening, ticket
opening is for the ticket opening functionality in a separate session"; 2026-10-21: "all we need to do is to create
a ticket and assign it to me, from there in my tickets we can start its implementation". When the work goes into a
PR of the same
ticket instead, the story's session closes the ask with `ticket-needed-done <KEY> <id> --why "<line>"` (state
withdrawn). An ask of another story is refused (2026-10-29).
Then (2026-11-14) a Task under an epic is a lone ticket. Its draft is a subtask of the Task and never of the epic.
`ticket-needed` uses the one story rule of `crates/core/src/claimed.rs`. When the session that asked has ended, the
new key goes to the story's running session. A failed tell is tried again at each check and sent once. Was: the epic
became the story, and only the asking session was told. The old app did both (`bin/neededtell.py`). Item
port-chat-losses.
Confirmed: "dev chat, 2026-11-14 04:03, night mode, Recommended pick of [jira-assignee-name-2]".
