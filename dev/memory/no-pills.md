---
name: no-pills
description: "The maintainer dislikes pill/chip rows in the pr-watch UI: use compact dropdowns, plain lists with ×, a select for sections on a phone"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 7a62e93f-ecd4-49db-8b50-81930dd27c30
  modified: 2026-09-30T21:21:38.242Z
---

Avoid rows of pill-shaped buttons or chips in pr-watch's UI (interval presets, section chips, member chips). Use a compact dropdown picker, a plain list with × at the right of each row, or a select on a phone.

**Why:** 2026-10-01 the maintainer: "I prefer A, don't want pills everywhere, getting annoying" (choosing a Settings sidebar over a chip row), after also asking to collapse the header's interval preset pills.

**How to apply:** in mockups and specs, pick non-pill controls by default; existing pill rows are replaced when their area is touched. Related: [[preview-before-visual-builds]].
