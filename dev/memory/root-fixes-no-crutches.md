---
name: root-fixes-no-crutches
description: "Fixes must be root fixes, never crutches; allowed to take the boldest architectural route and ask whether the problem should exist at all"
metadata:
  type: feedback
---

A fix solves the root cause; never a crutch or a patch around bad state. Fixing a bug may take the boldest, most thorough architectural route to the right design, and may ask whether the problem should exist at all: remove the broken invariant at its source.
Why: 2026-12-10 the maintainer allowed deep root fixes over small patches, also when the right fix reshapes the design.
How: before queuing or building a bug fix ask why this state is even possible. Prefer removing the broken invariant or owner split over a guard, fallback or band-aid. Pairs w/ [[plan-by-owner]].
