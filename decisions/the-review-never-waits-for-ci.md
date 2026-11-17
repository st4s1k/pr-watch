---
name: the-review-never-waits-for-ci
date: 2026-09-28
section: product
state: in force
---

# The review never waits for CI.

It posts its verdict as soon as the review is done; it waits only for what it runs
itself (its own workflow, an architecture check). A check already red when it posts is read. Red for the PR's own code
is a finding. Red for infra is one line in the approval. The repo's Stale main check red is one line in the triage
note. `approval_skip_checks` no longer changes anything. Only the approval waits, for the branch's update, never for
CI. While the PR conflicts with main or its Stale main check is red, end-pass posts the review and the triage note
("Approval after the branch is updated (…)"). It posts no approval and no change request. The pass after the update
checks only the rebase and the resolution when `git range-diff` finds the PR's own patches unchanged. Why: the
maintainer: "don't wait for CI ... you don't own the CI, don't wait on it"; a pass sat for many minutes on a queued
security scan. A required check that goes red blocks the merge by itself. The approval: "the bot approved changes even
with conflicts which is stupid, cause after rebase the approval will be dismissed".
