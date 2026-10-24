---
name: api-credit-runners
description: the runners build on the $200 Console API credit (dev/state/api-key.on) from 2026-10-24 until it is spent; it expires 2026-11-25
metadata:
  node_type: memory
  type: project
  originSessionId: 3e246f6f-43a0-4156-b36d-b6c69b9c43b6
  modified: 2026-10-24T15:54:56.775Z
---

On 2026-10-24 the maintainer picked "Now, until spent": `dev/state/api-key.on` was touched and the feature runner resumed.
The credit ($200, granted 2026-10-22, expires 2026-11-25 UTC) covers Claude Code on the key: a test `claude -p` call
worked that day ($0.002). The 2026-10-22 "API credit used up" in queue.log was false: the sessions got "Credit balance
is too low" because the credit was not granted yet. When it really runs out, the runners fall back to the subscription
by themselves (dev/README.md, "The API credit").

**Why:** the subscription week was at 98.3 % and the credit expires anyway; the subscription stays for the
maintainer's own sessions.

**How to apply:** leave the switch on until the fallback line appears; do not count credit builds against the weekly
usage numbers. Not the same as the spent cloud credits ([[cloud-credits-unusable]]).

2026-10-25 00:30: the Console showed $132.51 of $200.00 left: $67.49 in about 5.5 hours of four runners (~$12 an hour).
At that pace it runs out around Sunday 11:00, long before Nov 25; then the runners fall back to a subscription week near 99 %.
