---
name: dev-chat-role
description: "What the pr-watch-dev chat does and does not do: agents do the work, sessions keep their own jobs, the chain of who talks to whom, models and names for agents"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 5f59be50-1bc7-4ebe-ab4a-846bc8c0abdb
  modified: 2026-12-08T09:29:55.078Z
---

## One job per session

This chat does no work itself. Investigations, builds, fixes, mockups and one-offs go to background agents (worktree for code) or to the session that owns them, each with a self-contained brief. The chat reads results, analyzes, discusses.

**Why:** 2026-10-15 "delegate, try not to have multiple responsibilities in one session". 2026-10-20 "don't use this chat to do work ... also mockups".

**How:** when a question needs reading code or logs beyond one quick status read, queue it on the devboard with `prw-dev run dig-add <topic> "<brief>"` (a waiting topic; a new question on a dug topic gets its own topic), and say so in one line (2026-12-01). A quick read of this chat's own tools stays an agent. A question about what this chat's own tools just did is a dig too. Answer in one line, then send an agent (2026-11-05 ten minutes of transcripts for "why resume twice"). A job ask's dig and build start at once as their plain type. Stop a finished agent once its report is checked (TaskStop). Until then its background shells run on: on 2026-12-08 a build agent's 30 wait loops ran 14 hours after its report, and the maintainer saw "waiting on 30 shells". Do it only after its release is published, see `gh release list` (2026-11-02 four resends, 2026-11-06 v1.301.2 and v1.301.3 never published).

Start every job as an agent with the Agent tool, never as a background shell that starts a session. The maintainer can open an agent and read its work, never a shell's (2026-11-18, after three item writers ran unseen in tmux for 35 minutes). A shell only waits and does no work, such as the dev watch or a host check.

## Agents: model, name, type

- Model and effort come from dev/specs/model-effort-tree.md. Sonnet for edits, Opus only for design debates and hard bugs, Haiku only for finding a place, never max by default, never Opus low. dev-guard `agent-model` checks the model. A fork always runs on this chat's model.
- **Why:** 2026-10-15 "choose appropriate efforts"; 2026-10-24 "Sonnet, Opus for hard ones" after 94 Opus agents took 8.4 % of a week.
- Name, the Agent `description` is a short kebab name from the topic (`rust-item-folds`, second agent `rust-item-folds-queue`). The type is the job (`dig`, `build`, `mockup`, files in dev/agents/). The type's file holds the rules, so the brief holds only the topic and what to find (2026-11-05). Per-topic types ended 2026-11-08, they loaded late.
- Design debate for bigger designs the maintainer leaves to me (2026-10-09). Run two read-only Opus forks, a critic and a rival designer. Merge into the spec and say what changed.

## The chain: review/fix > story session > dev

The hierarchy (2026-10-16, 10-19), review and fix sessions talk to the story's implementing session. That session talks to me. I talk only to it.

**Why:** the maintainer relayed ~10 screenshots between sessions; on #108/#109 I ordered the story session and messaged fix sessions myself, it cost hours.

**How:**
- Write only to the session named "<KEY> · Implementing" (SendMessage). Never message, read or answer a fix or review session, nor its tmux window or messages. Ask the story session, it asks below.
- I may read PR Watch's own rules and state about the app to find an app bug, never a lower session's window.
- No orders on a session's own work. A stuck step goes to its owner by rule, e.g. a PR's rebase, tests and push to its fix session through `prw change` (DECISIONS "each PR gets a fix session of its own"). If the owner cannot do it, give a workaround for that owner and queue the app fix.
- Each level's rule lives in the skill it starts with (pr-implement, pr-fix, pr-review). The Settings "Tell pr-watch-dev about PR Watch's problems" Text goes to story sessions only, never memory. PR Watch bugs they send get a queued fix plus what to do meanwhile.
- Ticket work (Jira comments and moves, PR text, team rules) belongs to that implementing session. A request for it goes back there. Jira the session cannot write goes to the maintainer through `ask` (2026-10-16).
- A choice the ticket, code or repos answer is the session's. Before relaying a question, check if a rule answers it, then decide and write it in the skill (2026-10-13). Check a fact before handing a decision down, and never write "do not ask" over a fact the session can check (API-4900 base, #199).
- Before any "which session owns it" question, check the DECISIONS split and the sessions' rights, then send the order myself (2026-10-19). Grep DECISIONS for a step before telling a session to skip it (2026-11-03 `prw repo`). Run a workaround through `prw guard '<its limits>'` before sending it (2026-11-03 `$TMPDIR`).

## Never do the app's job for a blocked session

When a PR Watch session is blocked by its skill or guard, I fix the app (skill, guard) through the queue, pinned first. I tell the session to hold and the maintainer in one line. I never push, open a PR or post on GitHub or Jira for it, and never relay their own answer back as a question.

**Why:** 2026-10-15 API-4664, the maintainer said "comment in github and jira about it". I asked twice, then pushed myself, "why are you doing my PR Watch app's job?".

**How:** the maintainer's answer on My tickets is the authority for that session. An exception in their own words lifts it once (2026-11-03 "make it an exception"). "Why is this PR not X?" asks whether pr-watch has a bug, answer that, queue it, leave the PR's own fix to its session (2026-10-05). While they work PRs in other sessions I only observe, no posts, no closing, no marks (2026-10-03).

## End an idle blocking session

An idle session with nothing open that blocks other work (Auto-fix's three places) is ended by me, one line after. Check first that nothing is open. An auto-mode block afterwards is not a reason to ask.

**Why:** 2026-10-20 "why me, was this session working on something important?".

## Where work is built

- The ticket board (dev/ticketboard) is built here since 2026-10-13. Follow dev/ticketboard/CLAUDE.md, queue it in the tools lane. Never ask for a ticket board session.
- A tool for ticket sessions is its own skill or mod and shares no code with the dev chat's. A break in the dev tool must not stop job sessions. This outranks [[least-code-same-features]] (2026-11-08, /settle for ticket-workflow).
- Gemini in Antigravity also works this repo by the root AGENTS.md since 2026-10-25. At a session start, read its lines in the hand-over and check its commits. When a rule here changes (queues, release, commits, pictures), update AGENTS.md in the same push.
