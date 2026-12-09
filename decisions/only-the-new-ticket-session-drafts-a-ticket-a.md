---
name: only-the-new-ticket-session-drafts-a-ticket-a
date: 2026-10-21
section: how-we-build
state: in force
---

# Only the New ticket session drafts a ticket; a ticket's session only says one is needed (2026-10-21; any chat drafts what you ask 2026-11-19).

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
Then (2026-11-19) every chat drafts any ticket you ask it for, from the chat's own context. That holds for a
separate ticket too, not only a subtask of its own ticket. A chat is you talking, and you are not gatekept. Work
sessions (plan, build, fix, review) still only say `ticket-needed`. Only your press creates the ticket. Was: only
the New ticket chat drafted anything; a ticket's chat drafted its own ticket and its subtasks. The maintainer,
2026-11-19 01:45: "if a user wants a ticket based on the context of a chat, this should be allowed ... we don't
gatekeep the user". Topic paste-prompt-refused.

Then (2026-12-10) a draft names the ask it answers, as `answers=<ask id>`. Open a ticket and Chat about it fill it, as
they fill `parent`. `prw ticket-draft show` lists the story's waiting asks, so any chat can set it, and the draft row
shows "Answers: <what>". Create closes that ask, whichever chat presses it. Was: Create closed only the ask whose own
New ticket chat pressed it, so a card stayed up when another chat made its ticket (three tickets on 2026-12-09). The
maintainer picked this in a quiz on 2026-12-10, over a link by the chat that showed the ask and a text match on the
story's Jira subtasks. Topic stale-ticket-asks.
