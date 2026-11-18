---
name: a-band-has-no-line-under-its-chevron
date: 2026-10-25
section: how-we-build
state: in force
---

# A band has no line under its chevron (2026-10-25).

Every band (Your turn, Author's turn, Quiet, Not reviewed,
My PRs' bands) opens with its content after the chevron's column but no line in it. A fold inside a card keeps its
line (the fold line decision of 2026-10-24 stands there). Why: the maintainer, "I think chevrons in other repos view
don't need lines", then "Every band".
Then (2026-10-25) an opened My PRs card's body (and the folds inside it, Not ready, Settled, optional checks) starts
at the title column. That is 32 px, after the 8 px pad, 18 px chevron and 6 px gap, not 14 px. It matches Review
bands' 42 px and My tickets' +26 px. Why: the maintainer, on ~/.pr-watch-dev/mockups/band-no-line/band-no-line.png, "now that we
removed the line for the top level chevron, I noticed that the second level chevron isn't aligned to the left of the
text content, it is slightly to the left, is that so in the real app?", then "Queue a bug to align My PRs' opened
card body (and its folds) with the title column (32px)".
Then (2026-11-10) My tickets' groups (Open, Pending, Ready to Test, Closed) keep their line under the chevron and
the line between groups. An open group, though, has no line under it, so the two lines never meet in a T. Why: the
maintainer, "doesn't look ok when expanded the T shape, I don't need a separator under when I have expanded an item".
