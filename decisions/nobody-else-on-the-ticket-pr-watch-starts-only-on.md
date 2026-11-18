---
name: nobody-else-on-the-ticket-pr-watch-starts-only-on
date: 2026-10-09
section: product
state: in force
---

# Nobody else on the ticket: PR Watch starts only on a ticket nobody is on, and your claim stops its session.

Someone is on a ticket when your PR or a teammate's open PR names its key, or a Claude session of yours is on it.
So is a `WORK.md` of yours for it in the tickets folder, or a branch on origin with the key. A subtask's story
counts for its claim, session and `WORK.md`; a story's epic is no story. The row says the first of these ("You
claimed it", "Branch ABC-123-void on origin"); Start asks the same (`bin/tickets/who.py`, `api.taken`). The
branches are read at the first check after each Jira read, every watched repo's names by GraphQL.
`pr-watch-ctl.sh claim-ticket <KEY>` and `unclaim-ticket` are general commands, for the ticket board or any tool.
A claim is kept in `<state_dir>/tickets/claims.json` with who ran it; the first claim stays. On a claimed ticket,
the session's next `step` or `ask` keeps nothing and exits 3 with "Stop: …". The session stops there; its branch,
worktree and plan stay.
Why: a critic and a rival designer argued over the first draft of "Start on a ticket"
(~/.pr-watch-dev/mockups/specs/mytickets-design.png). They put a claim before any PR exists, so PR Watch never starts on a ticket someone
is on. The maintainer, 2026-10-09: "I'll leave it up to you to improve and brainstorm about it".
Then (2026-11-03, 22:52), on start-on-delivered-ticket, the Start button shows for To Do and for In Progress tickets.
It has the same three checks as Plan by itself, which are no PR of any state, no branch, no session. Quiz pick: "In
Progress too (Recommended)". (Part 3 of rust-parity-tickets-start.)
Then (2026-11-05, plan-on-open-pr): the same checks hold at every way into a start and at an unclaim. The ways are
Start, Resume, Plan and the subtask before it is over (ticket-states.md state 4). A ticket that leaves its sibling
wait with someone on it goes to Not yours. Why: API-4844 got a plan session though its hand-made PR #138 was open.
