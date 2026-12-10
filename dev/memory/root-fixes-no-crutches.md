---
name: root-fixes-no-crutches
description: "Fixes must be root fixes, never crutches; allowed to take the boldest architectural route and ask whether the problem should exist at all"
metadata:
  type: feedback
---

Fixes must solve the root cause, never add crutches or patch around bad state. When fixing a bug, you are allowed to take the boldest, most thorough architectural route to the true right design — including questioning whether the problem should have existed in the first place and eliminating the broken invariant at its source.
Why: the maintainer (2026-12-10 18:41) explicitly authorized deep root fixes over small patches, even when the right fix reshapes the design.
How: before queuing or building a bug fix, ask "why is this state even possible?" Prefer removing the broken invariant or owner split over adding a guard, fallback, or band-aid; pairs with `plan-by-owner.md`.
