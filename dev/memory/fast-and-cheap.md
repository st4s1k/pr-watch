---
name: fast-and-cheap
description: "PR Watch is not production code; take risks, move fast and forward, as cheap as possible; no trial runs or parity checks"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 537d8f00-a76e-40c0-bc9a-86c5ee164bc4
  modified: 2026-10-29T22:20:07.477Z
---

PR Watch (its Rust move above all) is built fast and cheap, taking risks: no trial runs beside the old version, no
parity or shadow checks, no waiting days for proof. What breaks after a switch is fixed forward.

**Why:** the maintainer, 2026-10-30, refusing a 3-working-day read-only run of prw beside the old app before the
switch: "no 3 day side by side run, this is not production code, we are taking risks and moving fast and forward as
cheap as possible".

**How to apply:** when planning, offer the cheapest path first and name the risk in one line; don't add trial
periods, side-by-side runs, safety gates or extra checks unless the maintainer asks. A test that a build needs to
prove its own change still counts (see [[least-code-same-features]]). Related: [[usage]], [[queuing]].
