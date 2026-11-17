---
name: merge-counts-only-a-persons-approval-of-the-prs
date: 2026-10-13
section: product
state: in force
---

# Merge counts only a person's approval of the PR's current commit.

GitHub's review decision must say approved.
A person (not PR Watch's own approval, core/reviewbody.py `is_own()`) must have approved the head, or an
earlier head whose patches the head keeps. That is, every push since only rebased it (git range-diff "=", as
Auto-rebase compares). Otherwise the PR waits with "waits for an approval of the new commit"; with no person's
approval at all, "waits for an approval". The compare runs in pr-watch's clone once per head, at the watcher's
check, only while GitHub says approved. One that fails is tried again at the next check, and the PR waits meanwhile
(`bin/automerge/approval.py`, its answers in `<state_dir>/automerge/rebased.json`).
Why. A critic's hole in the maintainer's fully automatic flow (2026-10-13). A teammate approves, and a later comment
makes the fixer push new code. In a repo that keeps approvals after a push, Merge merged code nobody saw. The
same with an approval PR Watch gave by itself on a teammate's side. The maintainer said "yes, queue everything".
