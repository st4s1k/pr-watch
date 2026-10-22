---
name: calm-cards
description: "cards must feel calm to a first-time viewer; each thing shown once, no label columns, one click opens one thing, never hand the user a puzzle PR Watch can solve"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 5274216c-05b4-4291-8da8-81c3cac2e2a7
  modified: 2026-10-21T22:22:02.206Z
---

On 2026-10-22 a colleague who saw PR Watch for the first time said the cards feel crowded. Over many rounds of mockups the maintainer settled these points:
- Each thing appears once. No repeats across a sentence, a checklist and folds.
- No label column eating width: part names are small headings over full-width content.
- A status line must not suggest that one item is all that's left. "Not ready · 3 left before merge" is the fold itself.
- Green points go into one grey line. Optional failures are grey.
- One click opens one thing.
- No link that repeats one already there (the key link opens Jira).
- Never make the user work out what PR Watch can do itself, e.g. Jira status paths ("why does it put it on me to figure out how statuses work").

**Why:** the colleague's "crowded"; the maintainer: "that's a lot of unused space", "it becomes confusing", "this column eats up a lot of horizontal space".

**How to apply:** check every new card or screen element against this before mocking it up. See [[card-structure]], [[look-direction]], [[no-pills]].

Recorded in DECISIONS.md (2026-10-22).
