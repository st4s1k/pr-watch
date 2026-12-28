## plan.md

PR Watch reads this file for the row and the card: keep the shape. The card reads only the lines "Repo:",
"Why this repo:", "Also in:", "Merges first:", "Also needs:", "Tests not run here:", "Not run by CI:", the steps under
"## Steps", each "- Agent: <what>" or "- You: <what>", and the criteria, each
"- [planned|test written|done] <criterion>" with "  Test:" on the line under it. Beyond those, any other line or
section is free, but no line outside the criteria starts with "- [planned]", "- [test written]" or "- [done]": the
card would read it as one. A status is one of the three: `planned`; `test written` means written and red on your
base, by the tests skill; `done` means it passes with the change. Each criterion names its test before its change.

```markdown
# ABC-123 · Cancel a pending order

Goal: a customer can cancel an order that has not shipped yet, and the money goes back.

Repo: api
Why this repo: the parent's other PRs are there
Base: main, nothing it needs is only in an open PR
Also in: web: the order page's Cancel button
Merges first: api
Also needs: a ticket for ops, which PR Watch does not watch: the cancel queue's size
Tests not run here: the database is not reachable
Not run by CI: OrderControllerIT, it needs Docker, which the CI lacks
## Steps

- Agent: add the cancel endpoint and its refund
- You: walk the cancel flow in staging, no session can reach it

## Acceptance

- [planned] Cancelling a pending order sets it to cancelled.
  Test: OrderCancelTest.cancelsAPendingOrder
- [test written] Cancelling a shipped order is refused with 409.
  Test: OrderControllerIT.refusesAShippedOrder
- [done] Two clicks on Cancel cancel the order once.
  Test: OrderLockTest.cancelsOnceUnderTwoClicks
  Cannot fail first: the race does not show on demand; 12 runs passed with the change
```

Leave out `Also in:`, `Merges first:`, `Also needs:`, `Tests not run here:`, `Not run by CI:` and `Cannot fail
first:` when they do not apply. A plan with no You step has only Agent lines under `## Steps`. A You step is only a check by hand after the merge, never a wait or restart reminder. A `## Posted` section comes last, only once you posted something your user's answer
asked for (rule 6): one line each, where and the text.
