---
name: pr-watch-learns-and-adapts-rules-from-teammate-pr
date: 2026-12-15
section: product
state: in force
---

# PR Watch auto-saves and adapts learned rules from teammate PR comments into Your instructions.

When your PR merges or fixes reviewer comments, a short pass checks those fixed comments against your rules.

It keeps only reusable rules for that repo or all repos, and ignores typos, bots, or ticket-only logic.

New rules auto-save into a file you can edit inside Your instructions, with one Undo and a line in Activity.

The pass updates rules in place instead of only appending. It merges rules that overlap, adds edge cases when needed, and drops old or wrong rules when comments show a rule no longer holds.

Compose loads these rules for Plan and build, Private review, and Fix. Private review catches repeats before others see your PR.

If a reviewer comments on a rule you already saved, PR Watch marks the repeat in Activity so you can tighten it.

Why: On 2026-12-15, the maintainer asked PR Watch to stop making the same mistakes so reviewers do not repeat themselves. They picked auto-save with active edits, short merged rules, edge cases, and dropping old rules.

Then (2026-12-15): Only approved team members' comments reach this pass. It runs with zero tools (`--tools ""`) and strict data tags. Code checks block URLs, shell commands, paths, env vars, and guard skips. Moving a repo rule to all repos asks you first.

Then (2026-12-22): Undo takes back its own change and keeps later rules. It is refused, and nothing is written, when a later change rewrote the same rule, or removed a rule whose words this change had rewritten. The refusal says to undo that later change first. An added rule that is gone already needs nothing (decided by the dev chat).
