---
name: a-session-of-yours-that-cannot-be-reached-for-10
date: 2026-12-21
section: product
state: in force
---

# A session of yours that cannot be reached for 10 awake minutes counts as silent, so PR Watch's own session takes its PR over.

Dev chat pick while the maintainer was away, 2026-12-21.

When your Claude session holds a PR's branch, PR Watch tells it the open work through a messenger. If PR Watch cannot reach that session for 10 minutes of awake time, it treats the session as silent. PR Watch's own fix session then takes the PR, as it does when a session was told and did not answer. Nothing else changes: a claim on the PR or its ticket still keeps PR Watch's session out.

Why: before, a headless Claude run started at every check while the session could not be reached, and nothing moved. A PR held by an unreachable session stalled for good.

How: the wait counts awake minutes from the first failed try. The session is silent only when a later try also failed and no answer (read note) came since. A failure older than twice the retry wait, or twice the time between checks when that is longer, starts a new wait.

Downside: a session cut off for a while has its PR worked on by PR Watch's own session meanwhile. For example, the session runs on a Mac that sleeps while PR Watch's Mac stays awake.
