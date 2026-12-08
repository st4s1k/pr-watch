---
name: a-ticket-chat-hands-itself-over-and-starts-fresh
date: 2026-11-08
section: how-we-build
state: in force
---

# A ticket chat hands itself over and starts fresh with `/settle`, a separate thing from the dev chat's /settle (2026-11-08).

The ticket goes on; only the chat is cleared. The steps are the "Settle" section of `prw-ticket-workflow`. A ticket
session writes a `## Hand-over <session name>` section in the ticket's `WORK.md` and calls the tool
`mcp__ticket-settle__clear`. At the turn's end the chat clears, and a prompt that begins with Resume and the key
continues from that section. The team's `ticket-workflow` can change the section like any step.
The mod is `plugins/ticket-settle/`. It has one tool and keeps its flag in its own memory. It is linked into
`~/.claude/skills/ticket-settle-mod` like ticketboard. It also adds the command `/settle`, which runs the team's
`ticket-workflow` (else `prw-ticket-workflow`) on its Settle section. The command exists only in an interactive
session PR Watch did not start, whose folder has no `.claude/skills/settle`. So in the pr-watch clone the dev chat's
own `/settle` is the only one. A tmux run showed one `/settle` in a plain repo. It showed only the project one in a folder
with a project skill, the pr-watch clone included. A user-level skill named `settle` would have shown up beside the
project one, first and preselected, so there is none.
A session PR Watch started gets no tool, because `PR_WATCH_BACKGROUND` is set. The mod reads it with `$.env.get`. A
clear there would read as the session's end.
The maintainer's answers, carried by the dev chat on 2026-11-08 at 02:31. One, clear after finished work. Clear
during a long wait on someone other than the maintainer (a reviewer, CI, an architect). Never clear on a question to
the maintainer. Two, it ships with PR Watch. Three, one allow line for the tool in `~/.claude/settings.json` and
nothing else in settings. At 03:08 the dev chat carried one more answer. The text lives in `prw-ticket-workflow`, with
no skill of its own, and the mod answers `/settle`.
The rule, the maintainer, 2026-11-08 02:27: "settle for ticket-workflow is a separate thing, don't keep all eggs in
one basket". It shares no code, file or flag with `dev/skills/settle`, `dev/settle-mod` or `prw-dev settle`. Patterns
may be copied, files may not.
A tmux run with two sessions showed that the session name, the message socket and the ticketboard pick all hold
after a clear. A message sent to the old address still arrives.
Why: ticket sessions run long, and every reply rereads the whole chat. The dev chat's clear lives in `dev/` and does
not load where ticket sessions run (`dev/topics/ticket-settle.md`).
Then (2026-12-07). `/handover` stands beside `/settle`, and each name is checked on its own. A session with no ticket
writes a hand-over file in its own project folder under `~/.claude/projects/`, and the tool takes `file`. The rule
holds: nothing is shared with `dev/skills/settle`, `dev/skills/handover`, `dev/settle-mod` or `prw-dev settle`.
Then (2026-12-08). Every session the mod serves shows two buttons under the prompt, handover and settle, before the
usage line. A press runs `/handover` or `/settle`, as typing does. No command turns them on, and a job session has no
away switch. A hand-over with no ticket stays in the session's folder under `~/.claude/projects/`, never in a
`SETTLE_HANDOVER.md` in the working folder. Why: the maintainer wished on 2026-12-08 for the dev chat's band and
settle in every session, perhaps turned on by a command. Both commands are in every such session since 2026-12-07,
so the buttons need no switch. Away has no meaning in a job session yet, and a switch that does nothing breaks honest
state. A file in the working folder can go into a company repo by `git add -A`, and two sessions in one folder
write one file. Dev chat pick, maintainer away (topic settle-mod-everywhere).
