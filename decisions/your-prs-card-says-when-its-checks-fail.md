---
name: your-prs-card-says-when-its-checks-fail
date: 2026-10-06
section: product
state: in force
---

# Your PR's card says when its checks fail.

One line per failing check in the opened card's Checks part, *"test
failed · required · 19:42"* (its completedAt), the name opening its Details. It is red when GitHub requires the
check, amber when not. A required one that runs names itself (the rule "A required check that still runs names
itself on your PR's row"). The Stale main check keeps its own line. A required one makes the
card's edge and word red (the review's word stays, "Nothing found" too) and the card needs you. Only others make a
green or grey card amber. Since 2026-10-13 a required one nobody has is your move, the row amber, "Your move · 1
failing check" (the My PRs rule above). Red stays while a session has it. The panel's row says "test failed"
unless a state that needs you, or Reviewing, shows there. Nothing goes to GitHub. The check reads your PRs' checks
with the others', in the same query
(`bin/cards/minechecks.py`). It does so only when the PR's head, updatedAt or checks as the PR list shows them moved.
A check that ends or runs again moves neither of the first two, and the list carries no "required". Else the card
keeps the last check's. The page grows by about 3 KB for it (the line and its colours, its gallery states, the
tour's words). tests/architecture.json's dashboard_bytes raised.
Why: the maintainer (2026-10-06), on a My PRs card green "Nothing found" while its required test check was red:
"ci failed, nothing here"; "yes" to the line.
