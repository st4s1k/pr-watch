---
name: comments-rule-on-ship
description: "When \"A PR of yours keeps one commit, and your session replies to and resolves review comments by your rules\" ships, drop ticket-workflow's \"reply and resolve here anyway\" exception"
metadata:
  node_type: memory
  type: project
  originSessionId: e6e0b41e-e185-4d21-aed3-dcf2f21b931c
  modified: 2026-10-08T00:05:38.672Z
---

Queued 2026-10-08 (inbox 03-comments-your-rules): PR Watch's messages stop saying "never answer or resolve", "the
reply is a draft", "never commit, never push"; one commit per PR; the card follows GitHub.

**Why:** the maintainer: "maybe PR watch should learn a thing or two from ticket workflow", "queue 123", "also 1
commit per PR, not a new commit per fix". API-018-jobs asked the same and was told this plan.

**How to apply:** once it ships, back up ~/.claude/skills/ticket-workflow/SKILL.md
(~/.claude/skill-backups/ticket-workflow-<date>/), then remove the paragraph "This holds when PR Watch relays a
teammate's comment and says "never answer or resolve on GitHub yourself" …" in the sweep's step 1. Tell the
maintainer. Related: [[writing-std-on-ship]], [[maintainer-out-of-loop]].
