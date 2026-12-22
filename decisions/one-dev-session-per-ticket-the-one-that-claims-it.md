---
name: one-dev-session-per-ticket-the-one-that-claims-it
date: 2026-10-07
section: product
state: in force
---

# One dev session per ticket, the one that claims it; PR Watch's own pick only proposes.

It works per ticket and
repo. A story with PRs in several repos has one session per repo (bin/devsession/tiekey.py). The PR's ticket is the
story of the key it names (its review's, else its branch's or title's). A subtask's story comes from the tickets
folder (the folder its export is filed in). Else it comes from the jira-ticket skill's jira-root.sh in a process of
its own, kept per key (bin/tickets/ticketroot.py). With no Jira login, it is the key itself. A PR with no key is its
own ticket. A session claims it with `pr-watch-ctl.sh claim <repo> <pr>` (`unclaim` lets it go). The session is the
one that runs the command. It is found by its process, never by folder, branch or name.
That means the nearest ancestor with `~/.claude/sessions/<pid>.json`, then the newest file of that session id
(core/caller.py). A claim ties the ticket to it for all its PRs in that repo (bin/ticketsession.py). So does your
pick on the card (the session's name's menu, Give #N to it). A PR of the story in another repo keeps its own
session. Until then PR Watch picks the first of your sessions that works on the ticket. That is a session on the
PR's branch, on a branch of the ticket, or with its key in its name. One in a clone of the PR's repo goes before the
others. PR Watch tells it, but only proposes. The card says "API-12 · picked by PR Watch", and a claim beats it. A
pick never replaces a claim. Neither does a session's claim while a session Auto-fix started has the ticket ("it is
taken": "Auto-push needs no dev session"). A session that let the PR go or said "not mine" for it is never picked
for it again. A session named for the ticket goes first among them when PR Watch picks. That means its story's key,
the PR's key, or the story's label. The label is the name after the key in its ticket folder's WORK.md title
(bin/tickets/ticketlabels.py). One named for another story is never picked, once the PR's story is known. Another
story's name is its label, or a key the tickets folder or Jira's kept answers place there. A pick of one made before
goes at the next send. So does a pick of a session outside the PR's repo, once one in a clone of it is on the
ticket. A key nothing knows ("API-12") or an epic's names no story.
The first message to a session about a PR says, under its first line, why the PR is its own (bin/devintro.py):
"#199 is ABC-121, part of ABC-120 (UPL-752), the story you are on in api: you were given it on its card". Other texts
are "you claimed it" and "PR Watch picked you as the first session on it". For a PR with no key it says "names no
ticket, so it is a story of its own". When its checkout is not on the PR's branch, one more line: "Your checkout is
on <its branch>: fix this PR in a worktree of <the PR's branch> and leave your checkout as it is" (a folder of
another repo: "Your folder is not a checkout of <repo>: …"). A later message to a session a message reached says
neither. The hook, for a session with no messaging, says them again with each new review's findings. PR Watch's own
session gets neither. Its first line names its worktree.
Auto-fix names the session it starts with the label. The card's row: "API-12 is on it" (claimed by it, or given on
a card, and its last message reached it: "Claimed #199 at 14:52" in its hover). One that did not reach it says
"API-12 · claimed #199 at 14:52 · not delivered". "API-12 · picked by PR Watch" shows while PR Watch only proposes.
The session's last request is in its name's hover. The session's name is its own menu, on every line ("API-12 ▾ is on
it", "Auto-fix: started ABC-123 ▾'s session", "a session ▾" while nobody is told: "2 findings wait for a session
▾"). The menu has "Switch to:" and all your running sessions, never one PR Watch started or a headless run. The
order is the ticket's others first, then the repo's, then the rest, the most recent first. With none, it says "No
other Claude session of yours runs". Stop telling or Tell again comes last. Open terminal stays a link beside it.
Another one on the ticket gets "API-7 is on this ticket too: it gets nothing". When it ends, PR Watch says so once
(actions.log). Every card of the ticket then asks which is next, telling nobody meanwhile. With the PR's Auto-fix
on, PR Watch's own session takes it 10 min later ("Auto-push needs no dev session"). One that comes back is the
ticket's again. Stop telling and Auto-fix stay per PR.
Why: on 2026-10-07, two round session buttons on a card switched findings in one click. The maintainer found that error-prone and asked for one dev session per ticket. They also asked to detect the ticket from the subtask in the PR title without token usage. Then (2026-10-08), on #90 and #89, they saw red and yellow with nobody fixing them. They asked for a robust protocol between sessions and approved `mockups/session-protocol` (4 states). #90's findings
had gone to a session that said in its own window it was not its PR, and PR Watch kept showing them told.
All your sessions in the select. A PR was tied to a session that said it was not its PR. The one doing it was
on no branch of the ticket, so the card had no way to pick it. On 2026-10-08, the maintainer noticed no way to tell another session and approved adding a selector on every line listing all running sessions. The page grows by about
0.8 KB for it, and dashboard_bytes is raised. On 2026-10-10, the maintainer asked to rename the session dropdown. They approved using the session's name as the dropdown instead of Tell another session… and Stop telling.
Named for another story: a PR's findings went to the session named with another story's label, the first on
its branch. On 2026-10-07, the maintainer pointed out the session had its own label and approved the fix.
Why the PR is its own. A session of the maintainer's on a story had its checkout on another subtask's branch with
work in it. It was told a PR of that story by its number and branch alone, and said "not mine". On 2026-10-12, the maintainer pointed out it belonged to the story's label and approved queuing these two lines.
Then (2026-10-12) the session's name shows the dropdowns' drawn ⌄ after it, never a ▾. Every menu has the
same one (mockups/carets, column A).
Per repo: a session on a story claimed its PR in one repo. PR Watch moved the story's PRs in two other repos to
it too. It and the session of one of those repos then passed each other's messages back and forth. On 2026-10-13, the maintainer agreed with having one session per repo. What was kept per story before moves to
the repo its record names, once.
Then (2026-10-22) the name's menu lists only sessions you started, in a clone of the PR's repo, the ticket's first.
It never lists one PR Watch started (a ticket's, a fix's, a review's, a chat's), never one in another repo or folder
(the dev chat). With none, there is no menu. The name is plain text, and Stop telling, Tell again and Start a new fix
session sit in the card's ⋯ menu. A pick asks first, naming what moves: "Send #120's 6 open comments to <name>
instead of <current>?", with Send and Cancel. Why: on #120 the menu of "API-8110 · Fixing #120" listed four ticket
sessions PR Watch started, the dev chat, #107's fix session and another repo's session. One pick moved the PR
at once.
The maintainer questioned the value of the dropdown given the risk of switching to the wrong session, and approved restricting it.
Then (2026-11-09 12:54) the Not ready row under a My PRs card has no session list and no "Give #N to it". It shows
only when something is open. While your own session holds the ticket, it is one line, "ORD-728-orders holds it",
with no button. Otherwise it offers only "Start a fix session". Why: on orders#186 the list offered
API-8118-orders-build, another ticket's build session, while ORD-728-orders held the ticket and nothing was open.
The maintainer did not understand what the dropdown did, asked for one line with no buttons, and dropped it (topic
give-to-session).

Then (2026-12-22): the words "not delivered" went with the messenger. PR Watch sends a message it could not type again
at the next check, and the action log has the reason. "Start a new fix session" left the card too. A session that ended
no longer holds the PR. PR Watch starts one by itself, or the card offers "Start a fix session".
