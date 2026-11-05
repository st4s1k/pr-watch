---
name: flag-max-effort
description: "When a request deserves /effort max, say so in one line at the top and wait for the maintainer to switch; never spend a medium answer first"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 8765c77a-4cce-43dc-ab6a-ea2ba801c010
  modified: 2026-10-28T23:55:38.734Z
---

The maintainer works at medium effort and switches to max by hand. When a request deserves max, start the reply with
one line, "Worth `/effort max`: <why>", and wait for them to switch before answering; do not spend a medium answer
and redo it.

Worth max: hard-to-reverse design choices (storage, the state machine's model, a language or platform move,
licensing); root-cause hunts across many files and logs (orders#167's lost push); plans with many moving parts and
dependencies (the Rust migration order); comparisons where facts must be checked first (frameworks, logging). Not
worth it: status checks, queueing an item, small fixes, quick facts.

**Why:** the maintainer, 2026-10-29: "I want you to tell me when a question or prompt warrants max usage, for complex
topics, I'm going back to medium now", after a night where max effort settled the Rust move, the state machine
model and the cross-platform plan.

**How to apply:** judge the request before working; flag only when the list above fits, in one line, no answer
after it.

**And the way back:** while on max, once the hard topic is settled (decided and recorded) and what follows is routine
(recording, queueing, status, small edits), end the reply with one line: "Back to `/effort medium`: <why>". The
maintainer, 2026-10-29: "also add to memory when to stop using max effort, I might forget".

**Words for the way back:** I cannot change my own effort. Only the maintainer can, by typing `/effort medium`. So the
line asks them to: "Back to `/effort medium`, if you type it: <why>". On 2026-11-05 I wrote a bare "Back to /effort
medium." The maintainer asked why I spoke as if I changed the effort myself, while the chat still ran at max.
