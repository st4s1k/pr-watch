---
name: a-band-has-no-line-under-its-chevron
date: 2026-10-25
section: how-we-build
state: in force
---

# A band has no line under its chevron (2026-10-25).

Every band (Your turn, Author's turn, Quiet, Not reviewed,
My PRs' bands) opens with its content after the chevron's column but no line in it. A fold inside a card keeps its
line (the fold line decision of 2026-10-24 stands there). Why: the maintainer noted that chevrons in other repos views do not need lines, and applied this to every band.
Then (2026-10-25) an opened My PRs card's body (and the folds inside it, Not ready, Settled, optional checks) starts
at the title column. That is 32 px, after the 8 px pad, 18 px chevron and 6 px gap, not 14 px. It matches Review
bands' 42 px and My tickets' +26 px. Why: on `~/.pr-watch-dev/mockups/band-no-line/band-no-line.png`, the maintainer noticed the second-level chevron sat slightly left of the text content after removing top-level lines. They approved queuing a bug to align the opened card body and its folds with the title column at 32 px.
Then (2026-11-10) My tickets' groups (Open, Pending, Ready to Test, Closed) keep their line under the chevron and
the line between groups. An open group, though, has no line under it, so the two lines never meet in a T. Why: the maintainer found the T shape messy when expanded and dropped the separator under expanded items.
