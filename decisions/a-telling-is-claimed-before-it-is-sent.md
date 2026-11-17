---
name: a-telling-is-claimed-before-it-is-sent
date: 2026-11-06
section: how-we-build
state: in force
---

# A telling is claimed before it is sent (2026-11-06).

`tell::once` takes the note of what a session heard in one
write, then sends, and gives the note back if the send fails. Two checks at the same moment used to tell the session
twice whenever one ran slightly behind the other. The test `two_checks_at_the_same_moment_tell_the_session_once` only
passed by timing, until a step added before the telling shifted it.
