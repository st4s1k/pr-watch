---
name: a-review-approves-only-when-it-would-let-the-head
date: 2026-11-25
section: product
state: in force
---

# A review approves only when it would let the head merge in good conscience

The review's last question asks whether a reviewer of this repo would, in good conscience, let this head merge now.
A yes names the one fact the merge is safe because of, with its source. A no names what must happen first and who
does it. It holds back the approval like any open ask.

In good conscience means with the review's own limits in view. Nothing outstanding is not yet a yes. Each question
the review could not settle, and each thing it did not check, is weighed by what its bad answer could break. A cheap
read settles it at once. A loud failure, or one a revert undoes, does not stop the merge, and the triage note names
the check after the deploy. A silent failure that lasts stops the approval until something shows it works. Lost
logs, wrong data and a migration are such failures. A no names its doubt and its source, and a doubt nobody can name
is not a no.

The bar is the repo's own. Its ticket, its ADRs, its sibling services and its earlier review threads set it. Style
never stops a merge. A no never blocks by itself (DECISIONS "The review advises; it does not rule").

The runners' review session asks the same question of each commit (`dev/runner/prompt-review.md`). Its no is a find,
so the fix session takes it up.

Why: on 2026-11-24 a pass approved a chart change with two questions not settled, and the PR merged 10 minutes later.
Both open questions asked whether the service's logs still arrived. On 2026-11-25 the maintainer asked the review to
judge the merge as a reviewer of the project would, in good conscience.
