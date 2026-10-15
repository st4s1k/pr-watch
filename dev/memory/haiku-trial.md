---
name: haiku-trial
description: "Agreed 2026-10-15: once the plan/build split ships, the bug runner builds on Haiku high for one week; then compare against Sonnet"
metadata:
  type: project
---

The maintainer, 2026-10-15, after two Reddit comments ("Haiku 5.5 on MEDIUM outperforms Opus 4.6 on MAX", "Haiku is very good if you know what to do and how to review its quality"): "ok" to a one-week trial.

**Why:** with the split, Opus writes the plan and quality is checked by tests written first, the Opus review of M+ items and the tests job: the condition under which Haiku is said to work. Its risk is skipped rules and false positives, so never reviews or anything posting to real PRs.

**How to apply:** when the split ships ([[plan-build-split-check]], [[optimizations-first]]), set the bug runner's build to Haiku, effort high, in dev/state/sessions.json (plan stays Opus). Note the start date. After a week compare parks, tests-job failures of its items and cost per item (usage/buildcost.py) against the Sonnet builds; report in %, then keep Haiku and widen it, or go back to Sonnet. Tree: dev/specs/model-effort-tree.md.

Anthropic's pages, read 2026-10-15 (dev/specs/model-effort-tree.md has the quotes): at trial start also put its two paragraphs into the bug runner's build prompt for Haiku (keep working until done; run a real check before calling a change done), effort high (it "suits ... longer agent tasks, and strict instruction following"), never xhigh. Expect a quarter to a half of Sonnet's cost in long sessions (prompts past 100K tokens cost 5x), not a twentieth.
