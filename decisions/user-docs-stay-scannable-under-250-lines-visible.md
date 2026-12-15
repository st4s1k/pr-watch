---
name: user-docs-stay-scannable-under-250-lines-visible
date: 2026-12-15
section: how-we-build
state: in force
---

# User docs stay scannable, under 250 lines visible, with tables instead of bullet walls and no pixel or internal trivia.

User docs in `docs/using/`, `docs/reviews/`, `docs/configuration/`, and `docs/install/` target under 250 visible lines per page.

Put a short intro and screenshots first. Use tables for states, marks, and controls, and write short sections for each flow.

Move deep edge cases into `<details>` folds instead of long bullet lists. Leave out pixel widths, animation trivia, retry counters, and internal flags.

When a build changes a feature, update its table row or fold in place instead of appending another bullet. Keep cross-page anchors working, or update every caller in the same commit.

Why: On 2026-12-15, `docs/using/my-prs/README.md` had grown to 899 lines from append-only bullets. The maintainer said "reading this is exhausting, can we improve docs?" and chose Option A.
