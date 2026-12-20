---
name: split-waits-for-github-into-checks-running-waits
date: 2026-12-15
section: product
state: in force
---

# PR waiting states split by owner into checks running, waits for approval, and ready to merge (2026-12-15).

A PR waiting outside local PR Watch automation now uses three distinct states named by owner, instead of one `Waits for GitHub` box.

- `Checks running` (owner: GitHub) when required CI checks are still pending.
- `Waits for approval` (owner: teammates) when checks are clear and the PR waits on human reviewers.
- `Ready to merge` (owner: you) when approved and green while Auto-merge is off or held.

Stages shows the concrete wait reason (such as `5 asked since ...` or `2 checks running`) instead of repeating the state and owner names. Existing `waits_for_github` rows in `pr-watch.db` migrate cleanly on read or next check, and past move history stays readable.

Why: on 2026-12-15, the maintainer saw a PR waiting on 5 reviewers shown in Stages as `Waits for GitHub: Waits for GitHub · GitHub`. They asked why no state existed for that and picked Option B to split it by owner.
