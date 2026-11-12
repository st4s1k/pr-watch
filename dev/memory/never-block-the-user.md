---
name: never-block-the-user
description: a guard on something the maintainer asked for may only ask in the chat with buttons, never refuse
metadata:
  type: feedback
---

A session the maintainer talks to (a chat on a PR or a ticket) is never refused an action he told it to do. A guard there may only stop and ask for a decision in the chat, with buttons.

**Why:** the maintainer, 2026-11-12 11:45, on the chat guard: "a guard only if it prompts a decision in chat with buttonsn and stuff, never block the user from something, it's bad". At 11:24 the same day: "I don't like when a chat can't do what I tell it to do".

**How to apply:** when I design or review a rule for a session he drives, propose a prompt with buttons, not a refusal. My reading: work sessions that run alone keep their guard ([[plan-by-owner]], dev/topics/chat-unguarded.md).
