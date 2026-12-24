---
name: root-fixes-no-crutches
description: "Never copy faulty neighbor patterns; rewrite bad code instead of patching; no crutches or hanging results; full test coverage"
metadata:
  type: feedback
---

Never copy a faulty neighbor pattern; rewrite bad code cleanly instead of patching it.
- Existing code is suspect, not a template: check nearby patterns against best practices before reusing them; if a neighbor is broken, write the right design and fix or flag the neighbor.
- Allowed and encouraged to make drastic changes or rewrite a badly built module from scratch rather than patching crutches, as long as working behaviour and edge cases are verified not to be lost.
- No hanging results or silent drops: every Result, Option, error path, and state transition is handled explicitly (no silent `let _ =` or bare `.ok()` hiding failures).
- No crutches: fix broken invariants at their owner, never caller-side workarounds or suppressed checks.
- Everything covered: every new branch, error path, and edge case has a test that fails before the change.
Why: 2026-12-10 the maintainer allowed deep root fixes over small patches; 2026-12-24 the maintainer strengthened this because AI sessions copy faulty existing patterns and patch bad code instead of rewriting cleanly.
How: before queuing, planning, or building, ask whether the existing module should be reshaped or rewritten rather than patched. Pairs w/ [[plan-by-owner]] and DECISIONS `new-code-is-written-clean.md`.
