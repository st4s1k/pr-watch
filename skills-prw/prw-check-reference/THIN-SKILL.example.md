---
name: check-reference
description: Answer from the reference repos in the pr-watch config (architecture, decision records, schemas, API contracts), at their latest main, fetched first.
when_to_use: '"check the architecture", "read the ADRs", "what does the decision record / event schema / API contract say", "which service owns X", "are the reference repos up to date".'
---

# check-reference (yours)

Your own small skill. PR Watch wrote it once and never reads, replaces or removes it.

Do these in order:

1. Invoke the `prw-check-reference` skill and follow it. It is PR Watch's; a release replaces it.
2. Apply the rules below. Where they differ from `prw-check-reference`, these win.

## Team rules

Add a rule here when your team has one the shipped skill lacks.
