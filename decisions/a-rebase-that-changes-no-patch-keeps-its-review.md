---
name: a-rebase-that-changes-no-patch-keeps-its-review
date: 2026-10-03
section: product
state: in force
---

# A rebase that changes no patch keeps its review.

A push to a PR of yours with the patches unchanged (`git
range-diff`, no merge commit) moves the private review to the new head. The push may be Auto-rebase's own or a
rebase of yours by hand. Findings and marks are kept, lines move with main's changes, and the card says "carried
over". There is no event and no pass. Changed patches get a push as always (after Auto-rebase, its pass reads only
what changed). A PR built on another is compared from the base commit its review read, kept with the review. On
others' PRs, an author's rebase after a pass with nothing outstanding gets the short pass that checks only the
rebase.
Why. Right after Auto-rebase shipped, its pushes of two PRs started two full private reviews of identical code.
Every move of main would do it again, which is the token cost the maintainer keeps asking to cut. On 2026-10-03, a
session's rebase of a PR onto its base PR's new head did the same. The maintainer asked to automate everything that can be automated.
