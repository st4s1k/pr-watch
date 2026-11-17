---
name: a-pass-puts-back-the-approval-its-lock-took-away
date: 2026-10-12
section: product
state: in force
---

# A pass puts back the approval its lock took away; it never adds one.

Your approval at the head a pass read,
given before its lock, counts again once end-pass takes the lock off. GitHub counts only a reviewer's latest
approval, change request or dismissal. This holds for Comments only, for no verdict, and while the branch must be
updated first. A pass whose findings stand (`--verdict request`) puts nothing back. An approval of an older commit
stays gone. Every other place that takes a pass's lock off puts it back the same way. The places are Stop review and a
session that died. They also include the one more try of a lock end-pass left (not after `--verdict request`) and a
lock that landed after a lost answer.
Why: Errors record 974fdf82e2be (2026-10-12): a Comments-only pass dropped the approval that stood at its head,
and the person had to approve again. Then the review of that fix (2026-10-12) found that a Stop dropped it the same
way.
