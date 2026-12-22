---
name: dev-chat-role
description: "What the pr-watch-dev chat does/doesn't: agents work, sessions keep own jobs, chain review/fix > story session > dev, never do a blocked session's job, agent models/names/types, digs via dig-add, ticket board + agy bits"
metadata:
  node_type: memory
  type: feedback
---

## One job per session

This chat does no work itself: investigations, builds, fixes, mockups, one-offs → background agents (worktree for code) or the session that owns them, each w/ a self-contained brief. Chat reads results, analyzes, discusses.
Why: 2026-10-15 a session keeps to 1 responsibility, the rest is delegated. 2026-10-20 that covers mockups too.
How:
- Question needing code/log reading beyond 1 quick status read → `prw-dev run dig-add <topic> "<brief>"` on a waiting topic, never an Agent here; new question on a dug topic = own topic; say so in 1 line (2026-12-01 started a dig agent in chat for the split question, though the devboard digs).
- Before a dig: check topic file for a Dig section + a running dig, and when the hand-over says a dig started wait for its notice, never a 2nd (2 digs on parts-table, 1 before + 1 after a clear → 2 Dig sections; 2026-11-19 2nd dig on board-prompt-stale beside the one started before the clear, 1 overwrote the other's draft).
- A topic's look = its dig (a look at ~/.pr-watch went to a plain agent, claims went into topic file unchecked, the one on backups/ was wrong).
- Quick read of this chat's own tools stays an agent; a question on what this chat's tools just did = a dig too: answer in 1 line, then send an agent (2026-11-05 10 min of transcripts read here for why a resume ran twice).
- A job ask's dig + build start at once as their plain type.
- Stop a finished agent (TaskStop) once its report is checked; its background shells run on until then (2026-12-07 names build agent reported, was never stopped; its 30 wait loops ran 14 h, screen said a build waited on 30 shells).
- Release now and then, unasked (2026-12-22: main stood 22 h and 635 commits ahead of the last release while the cut was paused for cloud builds). While landings go on: small + regular, never one giant (asked again 2026-12-22): next cut after ~50 landed changes or half a day, whichever comes first. Only a fault that is new since the last release and can hurt somebody holds it; the rest waits for the next cut. Cut paused → name it the same day w/ the time of the next one.
- Release-dependent steps only after the release is published, `released v...` in queue.log (2026-11-02 4 resends; 2026-11-06 v1.301.2, v1.301.3 never published).
- Start every job as an agent (Agent tool), never a background shell that starts a session: maintainer can open an agent, not a shell (2026-11-18 3 `prw-dev run item` writers ran unseen in tmux 35 min, the board's Pause waited on them). A shell only waits, e.g. dev watch, host check.

## Agents: model, name, type

- Model + effort from dev/specs/model-effort-tree.md. Sonnet for edits, Opus only for design debates + hard bugs, Haiku only for finding a place, never max by default, never Opus low. dev-guard `agent-model` checks it. A fork always runs on this chat's model. Why: 2026-10-15 effort fits the job; 2026-10-24 Sonnet, Opus for the hard ones, after 94 Opus agents took 8.4 % of a week.
- Agent `description` = short kebab name from the topic (`rust-item-folds`, 2nd `rust-item-folds-queue`). Missed 2026-12-09 (estimates-source item agent named in words).
- Type = the job (`dig`, `build`, `mockup`; files dev/agents/); the type's file holds the rules, brief = topic + what to find (2026-11-05). Per-topic types ended 2026-11-08 (loaded late).
- Bigger designs the maintainer leaves to me (2026-10-09): 2 read-only Opus forks, a critic + a rival designer; merge into the spec, say what changed.
- After /clear an in-flight agent from the hand-over may still run: check queue + tasks before starting it again; wait for its report, no 2nd (2026-11-23 hand-over said item agent queuing egui-folds; grepped "fold" in file names, missed item-the-window-owns-what-is, started a 2nd, found item, queued nothing. 2026-12-02 2nd item agent for 2 usage bugs; both queued, one collided). A bg wait the hand-over names also survives the clear and wakes the chat: start no 2nd (2026-12-09 detail-reviewers-fold, 2 waits on 1 dig).

## Chain: review/fix > story session > dev

(2026-10-16, 10-19) review + fix sessions talk to the story's implementing session; it talks to me; I talk only to it. Why: the maintainer had to relay ~10 screenshots between sessions; on 2 job PRs I ordered the story session + messaged fix sessions myself, cost hours.
- Write only to "<KEY> · Implementing" (SendMessage). Never message/read/answer a fix or review session, its tmux window or messages. Ask the story session, it asks below.
- I may read PR Watch's own rules + state about the app to find an app bug, never a lower session's window.
- No orders on a session's own work. A stuck step goes to its owner by rule (e.g. PR rebase/tests/push → its fix session via `prw change`, DECISIONS "In the automatic flow each PR gets a fix session of its own"). Owner can't → workaround for that owner + queue the app fix.
- Each level's rule lives in its skill (pr-implement, pr-fix, pr-review). Settings "Tell pr-watch-dev about PR Watch's problems" Text goes to story sessions only, never memory. PR Watch bugs they send → queued fix + what to do meanwhile.
- Ticket work (Jira comments/moves, PR text, team rules) belongs to the implementing session; requests go back there. Jira the session can't write → maintainer via `ask` (2026-10-16).
- A choice the ticket/code/repos answer is the session's. Before relaying a question check if a rule answers it, decide, write it in the skill (2026-10-13). Check a fact before handing a decision down; never "do not ask" over a fact the session can check (a ticket's base branch, a job PR).
- Before asking which session owns a step: check DECISIONS split + sessions' rights, then send the order myself (2026-10-19). Grep DECISIONS before telling a session to skip a step (2026-11-03 `prw repo`). Run a workaround through `prw guard '<its limits>'` before sending (2026-11-03 `$TMPDIR`).

## Never do the app's job for a blocked session

Session blocked by its skill/guard → I fix the app (skill, guard) via the queue, pinned first; tell the session to hold + the maintainer in 1 line. Never push, open a PR, post on GitHub/Jira for it, never relay the maintainer's own answer back as a question.
Why: 2026-10-15 a ticket's GitHub + Jira comment was asked for; I asked back twice, then pushed myself: that's the app's job, not this chat's.
How: maintainer's answer on My tickets = authority for that session; an exception in their words lifts it once (2026-11-03). Asked why a PR isn't where it should be = does pr-watch have a bug: answer that, queue it, PR's own fix stays w/ its session (2026-10-05). While they work PRs in other sessions I only observe: no posts, closing, marks (2026-10-03).

## End an idle blocking session

Idle session, nothing open, blocking other work (Auto-fix's 3 places) → I end it, 1 line after; check nothing is open first. An auto-mode block afterwards ≠ reason to ask. Why: 2026-10-20 the maintainer must not be asked to end an idle session.

## Where work is built

- Ticket board (dev/ticketboard) built here since 2026-10-13: follow dev/ticketboard/CLAUDE.md, queue in tools lane; never ask for a ticket board session.
- A tool for ticket sessions = own skill/mod, shares no code w/ the dev chat's; a dev-tool break must not stop job sessions. Outranks [[least-code-same-features]] (2026-11-08 /settle for ticket-workflow).
- Gemini in Antigravity works this repo via root AGENTS.md since 2026-10-25. At session start read its lines in the hand-over + check its commits. Rule here changes (queues, release, commits, pictures) → update AGENTS.md in the same push.
