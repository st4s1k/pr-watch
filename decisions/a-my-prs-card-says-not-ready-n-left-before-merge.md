---
name: a-my-prs-card-says-not-ready-n-left-before-merge
date: 2026-10-22
section: how-we-build
state: in force
---

# A My PRs card says "Not ready · N left before merge" and lists only what is not green (2026-10-22).

Closed,
the card is its title row and that one line. Opened, it is the title, the step bar (Built, Review, Fix, Push, Merge),
then the fold. Its rows are the points not green, one each. Who acts is in one right column (a session's name is its
menu; GitHub; a teammate; You). After them, one muted line naming the green points, then a fold of the optional checks
that failed. Each thing appears once. When no row is left: "Ready to merge · all clear", green, nothing to open. A
ticket with one PR is one card, no "PRs" column; a story with several subtask PRs stays grouped. A finding shows its
severity by its shape, the word in its tooltip. A handed change that rides with a finding shows only in that finding's
details. Under the fold: the Review row ("Review", the count "AC 8 of 10 met · 1 out of scope" as the dropdown that
opens the review, "What it did ›" at the right; "Settled · N" its last fold). After it, the bar (Auto-fix, Auto-push,
Chat, Review now, ⋯). The chat opens beside the card, never in it (round 12). The count names only met and out of
scope. A partly or missed criterion is already a row. Why: a colleague who saw the app for the first time said the
cards feel crowded. The maintainer saw a wide unused left gutter. They noted that the "Not ready" label followed by one thing it waits for wrongly suggests it will be ready after that one thing. They approved queuing it (`~/.pr-watch-dev/mockups/specs/card-redesign-accepted.png`) and liked `compare.png` 3 for the Review row (`specs/review-row-accepted-*.png`).
