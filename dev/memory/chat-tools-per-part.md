---
name: chat-tools-per-part
description: you talk to a part of the app; the app gives that chat's session tools to do what you ask; one reusable chat part, a spec per use
metadata:
  type: feedback
---

The maintainer, 2026-10-17, on the New ticket mockup: "there should always be a chat and the app should have tools
to affect the configurations for the given part of the app, that the session can use … I might ask the session to make
adjustments or provide new info". Also "too many controls … write-ticket … should be used to autofill values".

**Why:** fewer controls; the person talks, the session sets values through app tools (ctl words) and says
"Changed: a → b".

**How to apply:** designing any screen with a session: keep a chat on it, autofill from skills, expose the part's
settings as ctl words for that session, show changes live. Ticket opening is its own session, never a ticket's
session ([[ticket-work-to-its-session]]).

Later the same day: "chat will be a popular feature … configurable and reusable component … accept args … not
configurable by me, like a template design pattern". So: one chat part (dashboard/ui/chat/) does the common work;
each use passes a spec in code (skill, model, context, tools, slot view, buttons, first message). New ticket is the
first spec. Queued as part 0 of the New ticket item.
