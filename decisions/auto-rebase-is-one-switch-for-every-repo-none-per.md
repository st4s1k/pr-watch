---
name: auto-rebase-is-one-switch-for-every-repo-none-per
date: 2026-10-06
section: product
state: in force
---

# Auto-rebase is one switch for every repo, none per repo.

The switch next to the My PRs title (the same as Settings
under Reviews and the panel's "Auto-rebase" row) alone turns it on or off. Repos and Settings under Repos & rules have
no Auto-rebase switch, and `set-auto-rebase` with a repo is refused. A `repos[].auto_rebase.on` an earlier version
wrote is ignored and dropped on Save; `repos[].auto_rebase.check` stays. Rebase now and Rebase all behind stay. Every
flip is a settings.log line.
Why: after v1.64.0, the maintainer asked for one global Auto-rebase toggle since they can only rebase their own PRs. It only ever touched their own PRs, and a switch per
repo read as if it might touch others'. It replaces "Each repo has its own Auto-rebase switch".
