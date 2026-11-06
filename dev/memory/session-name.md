---
name: session-name
description: this dev chat is always named pr-watch-dev; nothing renames it, not a topic, not a hook
metadata:
  type: feedback
---

This chat is pr-watch-dev, always. Nothing renames it: no topic, no hook, no /rename by me.

**Why:** on 2026-11-06 at 11:36 a topic hook renamed the chat "away" after the maintainer typed "away mode". They
renamed it back and said "never rename this session, you're pr-watch-dev".

**How to apply:** a topic is named in my replies and its file, never as the chat's title. A hook or tool that sets
`sessionTitle` for this chat is a bug: remove it. Related: [[settle-reminder]].
