---
name: every-review-pass-ends-with-one-triage-note
date: 2026-11-10
section: product
state: in force
---

# Every review pass ends with one triage note

Every review pass ends with one triage note, the last thing on the PR. It says what is still open, or "Nothing
outstanding", and how each earlier comment ended.
Why: the maintainer: "there are no triage notes anymore, saying that nothing is outstanding" (a PR was approved while
it still showed comments, and nothing said why).
Then (2026-11-10 11:11): when the pass ends with a comment review, the triage text is that review's text, and no
separate note goes up. The last pass's triage review is hidden, so only the newest one shows. The review stays,
because only a review clears your "review requested" mark. Why: the maintainer saw "Reviewed: nothing blocking from
me." and then "Triage: head da26d17. Nothing outstanding." on one PR, and asked if triage alone was enough.
