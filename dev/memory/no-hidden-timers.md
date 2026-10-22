---
name: no-hidden-timers
description: "PR Watch reads all remote state (GitHub, Jira) on every check; the check interval is the only timer; batch reads into GraphQL"
metadata:
  node_type: memory
  type: feedback
  originSessionId: ba0ede49-6ec9-48c4-8746-6f2600ab1d8d
  modified: 2026-10-20T08:21:04.811Z
---

Every check reads GitHub and Jira fresh from that round's own data. The check interval ("every 1m" on the bar) is the only timer: no per-feature re-read spacing, retries happen at the next check. Combine reads into as few GraphQL queries as possible.

**Why:** the maintainer (2026-10-20): "I assume every remote state is updated using this check, I don't want hidden timers"; "combine what you can in graphql calls to reduce number of calls". A teammate's comment on a service PR (#107) was read one round late because of a 10-minute timer and the previous round's data.

**How to apply:** never add a module-level timer that holds back a remote read or retry; when designing a read, add it to the batched GraphQL query. Queued as "Check interval is the only timer" (inbox place 1).
