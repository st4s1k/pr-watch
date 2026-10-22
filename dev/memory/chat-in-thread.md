---
name: chat-in-thread
description: PR Watch chats - everything happens in the thread; the session draws messages only through a fixed per-chat tool list; no answer buttons
metadata:
  type: feedback
---

The maintainer, 2026-10-20, on the reusable chat (WORK.md queue 5 Part 0, used by queue 3's ticket card):
- "it all happens in the chat": no pinned bars, no "Answering" bars, no side slots or status outside the thread.
  A plan, a question, a change, "working" are messages in it.
- "a deterministic list of tools the session can use to display the message": say, ask, changed, working for
  every chat; a use adds its own (plan, ticket-needed, question-for, pr-ready, draft). Each chat lists them in code;
  the session never makes up a button. Action messages carry the app's own buttons (Open a ticket…, Build it).
- "picking from two choices is risky": no one-click answer buttons; questions are answered by typing.
- Big pasted text goes through Attach › Text… (an optional name you type), never into the message box. No Slack or other tool names: PR Watch has no Slack link ("coupling the app to this specific is bad UX, creates assumptions"); see [[tech-agnostic]].
- "chat could look better": messenger look accepted direction (dev/mockups/chat-part2), not plain rows.

**Why:** the maintainer wants to talk to the ticket like a person, and see only what the app can really do.
**How to apply:** any chat mockup or build follows these; check [[no-pills]] and [[card-structure]] too.
