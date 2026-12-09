---
name: never-block-the-user
description: "A guard on something the maintainer asked for only asks in the chat with buttons, never refuses"
metadata:
  type: feedback
---

A session the maintainer talks to (chat on a PR/ticket) is never refused an action they told it to do; a guard there may only stop + ask for a decision in the chat, w/ buttons.
Why: 2026-11-12 11:45 on the chat guard: "a guard only if it prompts a decision in chat with buttonsn and stuff, never block the user from something, it's bad"; 11:24 same day: "I don't like when a chat can't do what I tell it to do".
How: designing/reviewing a rule for a session they drive → propose a prompt w/ buttons, not a refusal. My reading: work sessions running alone keep their guard ([[plan-by-owner]]).
