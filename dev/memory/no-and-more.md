---
name: no-and-more
description: "The maintainer dislikes \"and N more\" cuts in lists (dashboard panel, GitHub lock comment): show every row, scroll or fold instead"
metadata:
  type: feedback
---

Lists of what a review did show every row: no "and N more", no "N … more".

**Why:** 2026-10-09, on the What it did panel: "I wanna be able to see all the steps if I need to, no more and N ...
more"; then on the GitHub lock comment: "plus there are those 'and more ...'" (bin/reviewactions.py action_rows()).

**How to apply:** in mockups and specs, list everything and let a fold or a scroll hold the length; a cut only where
a hard limit forces it (GitHub's comment size), and say so. Related: [[preview-before-visual-builds]],
[[card-structure]].

Recorded in DECISIONS.md (2026-10-22).
